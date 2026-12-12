//! Filing a return card moves the writer and receives on the holder.

use syneroym_roym_core::progress::MAX_DEFER_SECS;

use super::*;
use crate::app::sync;

#[tokio::test]
async fn filing_a_return_card_moves_the_writer_and_receives() {
    let f = fixture();
    let now = f.host.now();
    let issuer = Identity::generate().unwrap();
    let issuer_did = substrate::derive_did_key(&issuer.public_key());
    // The counterparty issued the EEP and holds the claim; this node is the
    // writer and the holder.
    let row = agreement_row(
        &f.master_did,
        &issuer_did,
        vec![
            return_commitment(DealRole::QuoteAuthor, "eep_1"),
            service_commitment(DealRole::Counterparty),
        ],
        vec![
            progress("r1", CommitmentState::Promised, None),
            progress("g1", CommitmentState::Fulfilled, None),
        ],
        now,
    );
    store_agreement(&f.host, &row, &f.master, now).await;
    let receive_calls = install_receive(&f.host);
    let envelope = return_envelope(
        &issuer,
        &issuer_did,
        &f.master_did,
        "rec_agreement_1",
        "r1",
        ReturnOutcome::Close,
        now,
    );

    let result = file_card(&f.host, &envelope, "incoming", &f.master_did, now).await;
    assert!(result.filed && !result.refused, "{result:?}");
    assert_eq!(*receive_calls.lock().unwrap(), 1);
    assert_eq!(r1_state(&f.host).await, CommitmentState::Closed);
}

#[tokio::test]
async fn an_issuer_filing_its_own_card_does_not_receive_and_a_giver_signed_card_is_refused() {
    let f = fixture();
    let now = f.host.now();
    let holder = Identity::generate().unwrap();
    let holder_did = substrate::derive_did_key(&holder.public_key());
    // This node is the writer and the issuer; the counterparty is the holder.
    let row = agreement_row(
        &f.master_did,
        &holder_did,
        vec![
            return_commitment(DealRole::Counterparty, "eep_1"),
            service_commitment(DealRole::QuoteAuthor),
        ],
        vec![
            progress("r1", CommitmentState::Promised, None),
            progress("g1", CommitmentState::Fulfilled, None),
        ],
        now,
    );
    store_agreement(&f.host, &row, &f.master, now).await;
    let receive_calls = install_receive(&f.host);
    let own = return_envelope(
        &f.master,
        &f.master_did,
        &holder_did,
        "rec_agreement_1",
        "r1",
        ReturnOutcome::Close,
        now,
    );

    let result = file_card(&f.host, &own, "outgoing", &f.master_did, now).await;
    assert!(result.filed, "{result:?}");
    assert_eq!(*receive_calls.lock().unwrap(), 0, "the issuer does not receive its own card");

    // A reinstatement signed by the giver (the holder) is not the issuer's
    // version and is refused.
    let bad = return_envelope(
        &holder,
        &holder_did,
        &holder_did,
        "rec_agreement_1",
        "r1",
        ReturnOutcome::Reinstate,
        now,
    );
    let result = file_card(&f.host, &bad, "incoming", &f.master_did, now).await;
    assert!(result.refused, "{result:?}");
}

#[tokio::test]
async fn a_return_card_for_an_unknown_agreement_is_deferred_then_refused() {
    let f = fixture();
    let now = f.host.now();
    let issuer = Identity::generate().unwrap();
    let issuer_did = substrate::derive_did_key(&issuer.public_key());
    let envelope = return_envelope(
        &issuer,
        &issuer_did,
        &f.master_did,
        "rec_unknown",
        "r1",
        ReturnOutcome::Close,
        now,
    );

    let first = file_card(&f.host, &envelope, "incoming", &f.master_did, now).await;
    assert!(first.deferred, "{first:?}");

    let later = now + MAX_DEFER_SECS + 1;
    let second = file_card(&f.host, &envelope, "incoming", &f.master_did, later).await;
    assert!(second.refused, "{second:?}");
}

async fn file_card(
    host: &TestHost,
    envelope: &str,
    direction: &str,
    owner: &str,
    now: u64,
) -> sync::FileCardResult {
    let body = card::card_body(RECORD_EEP, 1, envelope, &[]).expect("card body");
    let msg = json!({
        "id": format!("msg_{now}"),
        "body": body,
        "sender_timestamp_ms": (now * 1000) as i64,
        "direction": direction,
    });
    sync::file_incoming_card(host, &msg, "conv_1", now, owner).await.expect("file")
}
