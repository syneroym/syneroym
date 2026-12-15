//! `evidence.verify`: the host check plus the record-level rules.

use syneroym_app_host::types::{
    deposit_proofs::{CheckedDeposit, KeyStatus},
    revocations::{AnchorRevocations, RevocationReason, RevokedKey},
};
use syneroym_roym_core::{
    clock,
    eep::evidence::EvidenceRow,
    intent::IntentKind,
    method::obligation::{DemandGetInput, DemandSendInput, EvidenceVerifyInput},
};

use crate::app::{
    demand::{self, tests as demand_tests},
    evidence,
    store::{HELD, OutRow, get_row, out_key},
    tests::error_code,
};

#[tokio::test]
async fn evidence_verify_accepts_a_stored_demand_and_refuses_other_rows() {
    let (alice, bob, _card_v1, eep_id) = demand_tests::setup_held_eep().await;
    let offering = demand_tests::sign_intent(&alice, IntentKind::Offer, "tea", None, None);
    let sent = demand::send(
        &bob.host,
        DemandSendInput {
            eep_id,
            version: 1,
            intent_envelope: offering,
            variant_id: None,
            note: None,
            conversation_address: "did:key:roym-conv-bob".to_string(),
        },
    )
    .await
    .unwrap();
    let out: OutRow = get_row(&bob.host, HELD, &out_key(&sent.record_id)).await.unwrap().unwrap();
    let view =
        demand::get(&bob.host, DemandGetInput { record_id: sent.record_id.clone() }).await.unwrap();
    let stored_at = clock::now_secs();
    let checked = CheckedDeposit {
        destination: alice.address(),
        sender: bob.master_did.clone(),
        mailbox: "did:key:roym-mailbox-a".to_string(),
        stored_at_secs: stored_at,
        sent_at_secs: stored_at.saturating_sub(1),
        request: out.request,
        sender_key_status: KeyStatus::Good,
        final_receipt: None,
    };
    bob.host.set_deposit_proof_check(move |_, interface| {
        assert_eq!(interface, "syneroym-roym:obligation/api@0.1.0");
        Ok(checked.clone())
    });

    let input = EvidenceVerifyInput {
        row: EvidenceRow::Demand,
        record: view.demand_envelope.clone(),
        proof: "proof-text".to_string(),
        binding: view.version_envelope.clone(),
    };
    let answer = evidence::verify(&bob.host, input.clone()).await.unwrap();
    assert_eq!(answer.stored_at_secs, stored_at);
    assert_eq!(answer.mailbox, "did:key:roym-mailbox-a");
    assert_eq!(answer.sender_key, "good");
    assert_eq!(answer.record_revocation, "unknown");

    // The same records under another row are not the method the demand used.
    let wrong_row = EvidenceVerifyInput { row: EvidenceRow::HoldingsRequest, ..input.clone() };
    let err = evidence::verify(&bob.host, wrong_row).await.unwrap_err();
    assert_eq!(error_code(&err), "record-mismatch");

    // A host refusal is answered with its own code.
    bob.host.set_deposit_proof_check(|_, _| Err("proof-invalid".to_string()));
    let err = evidence::verify(&bob.host, input).await.unwrap_err();
    assert_eq!(error_code(&err), "proof-invalid");
}

#[tokio::test]
async fn evidence_verify_refuses_a_record_older_than_a_day() {
    let (alice, bob, _card_v1, eep_id) = demand_tests::setup_held_eep().await;
    let offering = demand_tests::sign_intent(&alice, IntentKind::Offer, "tea", None, None);
    let sent = demand::send(
        &bob.host,
        DemandSendInput {
            eep_id,
            version: 1,
            intent_envelope: offering,
            variant_id: None,
            note: None,
            conversation_address: "did:key:roym-conv-bob".to_string(),
        },
    )
    .await
    .unwrap();
    let out: OutRow = get_row(&bob.host, HELD, &out_key(&sent.record_id)).await.unwrap().unwrap();
    let view = demand::get(&bob.host, DemandGetInput { record_id: sent.record_id }).await.unwrap();
    let checked = CheckedDeposit {
        destination: alice.address(),
        sender: bob.master_did.clone(),
        mailbox: "did:key:roym-mailbox-a".to_string(),
        stored_at_secs: clock::now_secs() + 2 * 24 * 60 * 60,
        sent_at_secs: clock::now_secs(),
        request: out.request,
        sender_key_status: KeyStatus::Good,
        final_receipt: None,
    };
    bob.host.set_deposit_proof_check(move |_, _| Ok(checked.clone()));
    let err = evidence::verify(
        &bob.host,
        EvidenceVerifyInput {
            row: EvidenceRow::Demand,
            record: view.demand_envelope,
            proof: "proof-text".to_string(),
            binding: view.version_envelope,
        },
    )
    .await
    .unwrap_err();
    assert_eq!(error_code(&err), "record-too-old");
}

#[test]
fn an_evidence_row_round_trips_on_the_wire() {
    for row in [
        EvidenceRow::Demand,
        EvidenceRow::SplitRequest,
        EvidenceRow::HoldingsRequest,
        EvidenceRow::Acknowledgement,
        EvidenceRow::Decline,
    ] {
        let text = serde_json::to_string(&row).unwrap();
        assert_eq!(serde_json::from_str::<EvidenceRow>(&text).unwrap(), row);
    }
}

#[tokio::test]
async fn evidence_verify_accepts_a_compromised_sender_only_before_the_effective_time() {
    let (alice, bob, _card_v1, eep_id) = demand_tests::setup_held_eep().await;
    let offering = demand_tests::sign_intent(&alice, IntentKind::Offer, "tea", None, None);
    let sent = demand::send(
        &bob.host,
        DemandSendInput {
            eep_id,
            version: 1,
            intent_envelope: offering,
            variant_id: None,
            note: None,
            conversation_address: "did:key:roym-conv-bob".to_string(),
        },
    )
    .await
    .unwrap();
    let out: OutRow = get_row(&bob.host, HELD, &out_key(&sent.record_id)).await.unwrap().unwrap();
    let view = demand::get(&bob.host, DemandGetInput { record_id: sent.record_id }).await.unwrap();
    let stored_at = clock::now_secs();
    let checked = CheckedDeposit {
        destination: alice.address(),
        sender: bob.master_did.clone(),
        mailbox: "did:key:roym-mailbox-a".to_string(),
        stored_at_secs: stored_at,
        sent_at_secs: stored_at.saturating_sub(1),
        request: out.request,
        sender_key_status: KeyStatus::Good,
        final_receipt: None,
    };
    bob.host.set_deposit_proof_check(move |_, _| Ok(checked.clone()));
    let empty = AnchorRevocations { entries: vec![], signed_at_secs: stored_at };
    bob.host.set_anchor(&alice.master_did, Ok(empty));

    let compromised = |effective_from_secs: u64| AnchorRevocations {
        entries: vec![RevokedKey {
            key: bob.service_did.clone(),
            revoked_at_secs: effective_from_secs,
            effective_from_secs,
            reason: RevocationReason::Compromised,
        }],
        signed_at_secs: stored_at,
    };
    let input = EvidenceVerifyInput {
        row: EvidenceRow::Demand,
        record: view.demand_envelope,
        proof: "proof-text".to_string(),
        binding: view.version_envelope,
    };

    bob.host.set_anchor(&bob.master_did, Ok(compromised(stored_at + 60)));
    let ok = evidence::verify(&bob.host, input.clone()).await.unwrap();
    assert_eq!(ok.record_revocation, "saved-by-countersign");

    bob.host.set_anchor(&bob.master_did, Ok(compromised(stored_at)));
    let err = evidence::verify(&bob.host, input).await.unwrap_err();
    assert_eq!(error_code(&err), "signed-with-compromised-key");
}
