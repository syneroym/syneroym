//! An endorsement signed by a key later marked compromised still verifies
//! when a stored request, mailbox time or issuer version names it.

use syneroym_app_host::types::{
    deposit_proofs::{CheckedDeposit, KeyStatus},
    revocations::{AnchorRevocations, RevocationReason, RevokedKey},
};
use syneroym_roym_core::testing::TestHost;

use super::*;
use crate::app::{
    drive, records,
    store::{self, OutRow, TakeRow, get_row},
};

fn set_compromised(host: &TestHost, person: &Person, now: u64, effective: u64) {
    host.set_anchor(
        &person.master_did,
        Ok(AnchorRevocations {
            entries: vec![RevokedKey {
                key: person.service_did.clone(),
                revoked_at_secs: effective,
                effective_from_secs: effective,
                reason: RevocationReason::Compromised,
            }],
            signed_at_secs: now,
        }),
    );
}

fn trust_anchors_for_bob(
    host: &TestHost,
    alice: &Person,
    bob: &Person,
    issuer: &Person,
    now: u64,
    effective: u64,
) {
    set_compromised(host, alice, now, effective);
    set_good_anchor(host, &bob.master_did, now);
    set_good_anchor(host, &issuer.master_did, now);
}

#[tokio::test]
async fn an_endorsement_saved_by_a_request_a_mailbox_or_a_version_counts_after_key_compromise() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    let bob = person();
    trust_all(&[&issuer, &alice, &bob], now);
    let v1 = issue_to_alice(&issuer, &alice, now).await;
    let t = terms(&v1, 20_000);
    let endorsement = lock_and_endorse(&alice, &bob, &v1, t, "rec_deal", "c1", now).await;
    let refs = [alice.master_did.as_str(), bob.master_did.as_str(), issuer.master_did.as_str()];

    // No stored countersign: a compromised key fails.
    let effective = now + 30 * DAY;
    trust_anchors_for_bob(&bob.host, &alice, &bob, &issuer, now, effective);
    let none = records::verify_with_revocations(&bob.host, &endorsement, now, &refs).await;
    assert!(none.is_err(), "no countersign must fail");

    // B's request saved the endorsement.
    let (req_id, params) = take_and_request(&bob, &endorsement, &v1, "rec_deal", "c1", now).await;
    let by_request = records::verify_with_revocations(&bob.host, &endorsement, now, &refs).await;
    assert!(by_request.is_ok(), "B's request is a countersign");

    // The mailbox time alone saves it when the request cannot be read.
    let take_key =
        store::take_key(&Envelope::from_json(&endorsement).unwrap().record_id().unwrap());
    let mut take_row: TakeRow = get_row(&bob.host, HELD, &take_key).await.unwrap().unwrap();
    take_row.request_envelope = "not-a-request".to_string();
    take_row.first_deposit = Some("proof".to_string());
    store::put_row(&bob.host, HELD, &take_key, &take_row).await.unwrap();
    let out: OutRow =
        get_row(&bob.host, HELD, &store::out_key(&format!("{req_id}:1"))).await.unwrap().unwrap();
    let checked = CheckedDeposit {
        destination: issuer.address(),
        sender: bob.master_did.clone(),
        mailbox: "did:key:roym-mailbox-i".to_string(),
        stored_at_secs: now + 1,
        sent_at_secs: now,
        request: out.request,
        sender_key_status: KeyStatus::Good,
        final_receipt: None,
    };
    bob.host.set_deposit_proof_check(move |_, _| Ok(checked.clone()));
    let by_mailbox = records::verify_with_revocations(&bob.host, &endorsement, now, &refs).await;
    assert!(by_mailbox.is_ok(), "the mailbox time is a countersign");

    // A's own request is not a countersign.
    let later = now + 7 * DAY + 2;
    trust_anchors_for_bob(&alice.host, &alice, &bob, &issuer, later, effective);
    alice.host.set_now(later);
    let _ = drive::drive_at(&alice.host, later).await.unwrap();
    assert!(
        alice.host.stored_rows(HELD).iter().any(|(id, _)| id.starts_with("ask:")),
        "A signed its own request"
    );
    let by_a = records::verify_with_revocations(&alice.host, &endorsement, later, &refs).await;
    assert!(by_a.is_err(), "A's own request is not a countersign");

    // I's version is a countersign once it names the endorsement.
    trust_anchors_for_bob(&issuer.host, &alice, &bob, &issuer, now, effective);
    let before = records::verify_with_revocations(&issuer.host, &endorsement, now, &refs).await;
    assert!(before.is_err(), "no version yet");
    issuer.host.set_now(now);
    let resp = invoke_verified(&issuer.host, "obligation.reissue", params).await;
    assert!(resp.error.is_none(), "reissue: {resp:?}");
    drive_issuer(&issuer, now).await;
    let by_version = records::verify_with_revocations(&issuer.host, &endorsement, now, &refs).await;
    assert!(by_version.is_ok(), "I's version is a countersign");
}
