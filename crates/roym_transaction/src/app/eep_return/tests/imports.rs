//! The `eep-resolved:` and `eep-claimed` rows at import.

use super::*;
use crate::app::ledger;

#[test]
fn an_eep_resolved_row_imports_and_a_bad_one_is_refused() {
    let now = clock::now_secs();
    let author = Identity::generate().unwrap();
    let author_did = substrate::derive_did_key(&author.public_key());
    let row = agreement_row(
        &author_did,
        "did:key:zHolder",
        vec![return_commitment(DealRole::QuoteAuthor, "eep_1")],
        vec![progress("r1", CommitmentState::Closed, None)],
        now,
    );
    let mut agreements = HashMap::new();
    agreements.insert("rec_agreement_1".to_string(), row);

    let good = LedgerRow {
        kind: LedgerKind::EepReturn,
        agreement: "rec_agreement_1".to_string(),
        state: Some("closed".to_string()),
        quote_id: None,
        commitment_id: Some("r1".to_string()),
        reason: None,
        half: None,
        created_at_secs: now,
    };
    let id = eep_return::eep_resolved_id("rec_agreement_1", "r1");
    assert!(
        backup::eep::validate_eep_return_entry(
            &id,
            "rec_agreement_1:r1",
            serde_json::to_value(&good).unwrap(),
            &agreements
        )
        .is_ok()
    );

    let mut bad = good.clone();
    bad.state = Some("sent".to_string());
    assert!(
        backup::eep::validate_eep_return_entry(
            &id,
            "rec_agreement_1:r1",
            serde_json::to_value(&bad).unwrap(),
            &agreements
        )
        .is_err()
    );

    let mut wrong_kind = good;
    wrong_kind.kind = LedgerKind::EepIssue;
    assert!(
        backup::eep::validate_eep_return_entry(
            &id,
            "rec_agreement_1:r1",
            serde_json::to_value(&wrong_kind).unwrap(),
            &agreements
        )
        .is_err()
    );
}

#[test]
fn a_failure_row_imports_only_from_the_holds_owner_with_the_right_reason() {
    let now = clock::now_secs();
    let author = Identity::generate().unwrap();
    let author_did = substrate::derive_did_key(&author.public_key());
    let receiver = Identity::generate().unwrap();
    let receiver_did = substrate::derive_did_key(&receiver.public_key());
    let terms = terms(vec![return_commitment(DealRole::QuoteAuthor, "eep_1")], now);
    let (payload, _) = conceal_quote(
        PlainQuote {
            quote_id: "quo_1".to_string(),
            conversation: "conv_1".to_string(),
            sequence: 1,
            answers: Answers::Enquiry { record_id: "rec_enq_1".to_string() },
            counterparty_did: receiver_did.clone(),
            terms,
        },
        1,
    );
    let quotes = HashMap::from([(
        "rec_agreement_1".to_string(),
        backup::ImportedQuote { quote_author_did: author_did.clone(), payload },
    )]);

    let good = failure_row(&receiver, &receiver_did, FailureReason::EepClaimed, now);
    let id = ledger::failure_id("rec_agreement_1", "r1");
    assert!(
        validate_failure_entry(
            &id,
            "rec_agreement_1:r1",
            serde_json::to_value(&good).unwrap(),
            &quotes,
            now
        )
        .is_ok()
    );

    let wrong_signer = failure_row(&author, &author_did, FailureReason::EepClaimed, now);
    assert!(
        validate_failure_entry(
            &id,
            "rec_agreement_1:r1",
            serde_json::to_value(&wrong_signer).unwrap(),
            &quotes,
            now
        )
        .is_err()
    );

    let wrong_reason = failure_row(&receiver, &receiver_did, FailureReason::ReservationLost, now);
    assert!(
        validate_failure_entry(
            &id,
            "rec_agreement_1:r1",
            serde_json::to_value(&wrong_reason).unwrap(),
            &quotes,
            now
        )
        .is_err()
    );
}

fn failure_row(signer: &Identity, signer_did: &str, reason: FailureReason, now: u64) -> FailureRow {
    let payload = CommitmentFailurePayload {
        agreement: "rec_agreement_1".to_string(),
        conversation: "conv_1".to_string(),
        commitment_id: "r1".to_string(),
        reason,
    };
    let draft = RecordDraft {
        version: COMMITMENT_FAILURE_VERSION,
        record_type: RECORD_COMMITMENT_FAILURE.to_string(),
        subject: "rec_agreement_1".to_string(),
        payload: json!(payload),
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut env, bytes) = Envelope::unsigned(draft, signer_did.to_string(), None, now).unwrap();
    env.attach_signature(z32::encode(&signer.sign(&bytes).to_bytes())).unwrap();
    let envelope = env.to_json().unwrap();
    let record_id = env.record_id().unwrap();
    FailureRow {
        kind: LedgerKind::Failure,
        agreement: "rec_agreement_1".to_string(),
        commitment_id: "r1".to_string(),
        conversation: "conv_1".to_string(),
        record_id,
        envelope,
        created_at_secs: now,
        message_id: None,
    }
}
