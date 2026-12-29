//! What the node keeps about a record it sent: the receipt, the states and the
//! signed text.

use serde_json::Value;
use syneroym_roym_core::{
    backup::{ImportInput, SECTION_OUTCOMES},
    method::{NoParams, exchange::reputation::SendState},
    record::Envelope,
    reputation::records::Target,
    testing::deal::record_id_of,
    transaction::DealRole,
};

use super::{DONE, Rig};
use crate::app::{
    AGREEMENTS, OUTCOMES, backup, delete_row, get_row,
    outcome_ops::state::{self, OutcomeKind, OutcomeRow, OutcomeState, row_id},
    put_row,
};

async fn rig() -> Rig {
    Rig::new(DealRole::Counterparty, &[(DealRole::QuoteAuthor, DONE)]).await
}

async fn row(rig: &Rig, kind: OutcomeKind) -> OutcomeRow {
    let id = row_id(&rig.deal.agreement, kind);
    get_row(&rig.fix.host, OUTCOMES, &id).await.unwrap().expect("a row")
}

async fn drive(rig: &Rig) {
    let mut warnings = Vec::new();
    state::sync(&rig.fix.host, &mut warnings).await;
    assert_eq!(warnings, Vec::<String>::new());
}

fn supersedes(envelope: &str) -> Option<String> {
    Envelope::from_json(envelope).unwrap().supersedes
}

#[tokio::test]
async fn the_drive_takes_the_receipt_and_the_text_goes() {
    let rig = rig().await;
    let first = rig.publish(&[]).await.unwrap();
    assert!(row(&rig, OutcomeKind::Evidence).await.envelope.is_some());

    rig.answer_about(&first.record_id, |send| {
        send.state = SendState::Accepted;
        send.receipt = Some("a receipt".to_string());
        send.issuer_did = Some("did:key:zExchangeOwner".to_string());
    });
    drive(&rig).await;

    let held = row(&rig, OutcomeKind::Evidence).await;
    assert_eq!(held.state, OutcomeState::Accepted);
    assert_eq!(held.receipt.as_deref(), Some("a receipt"));
    assert_eq!(held.envelope, None);

    // The next record replaces the accepted one. A new signature time makes a
    // new record.
    rig.fix.host.set_now(rig.fix.host.now() + 1);
    let second = rig.publish(&[]).await.unwrap();
    assert_ne!(second.record_id, first.record_id);
    assert_eq!(supersedes(&rig.last_sent()), Some(first.record_id));
}

#[tokio::test]
async fn a_record_that_is_not_the_latest_names_the_stored_one_next_time() {
    let rig = rig().await;
    let first = rig.publish(&[]).await.unwrap();
    let stored = record_id_of(&rig.deal.quote);
    let at_exchange = stored.clone();
    rig.answer_about(&first.record_id, |send| {
        send.state = SendState::Stopped;
        send.code = Some("not-latest".to_string());
        send.stored_record_id = Some(at_exchange);
    });
    drive(&rig).await;
    let held = row(&rig, OutcomeKind::Evidence).await;
    assert_eq!(held.state, OutcomeState::Stopped);
    assert_eq!(held.code.as_deref(), Some("not-latest"));

    rig.fix.host.set_now(rig.fix.host.now() + 1);
    rig.publish(&[]).await.unwrap();

    assert_eq!(supersedes(&rig.last_sent()), Some(stored));
}

#[tokio::test]
async fn a_record_the_service_did_not_take_is_queued_by_the_drive() {
    let rig = rig().await;
    *rig.exchange_down.lock().unwrap() = true;
    let out = rig.publish(&[]).await.unwrap();
    assert_eq!(out.state, OutcomeState::NotQueued);
    assert_eq!(rig.publish(&[]).await.unwrap_err(), "outcome-in-progress");

    *rig.exchange_down.lock().unwrap() = false;
    drive(&rig).await;

    assert_eq!(row(&rig, OutcomeKind::Evidence).await.state, OutcomeState::Waiting);
    assert_eq!(rig.sent.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn a_withdrawal_waits_until_the_exchange_has_the_evidence_record() {
    let rig = rig().await;
    *rig.exchange_down.lock().unwrap() = true;
    let evidence = rig.publish(&[]).await.unwrap();
    assert_eq!(evidence.state, OutcomeState::NotQueued);
    assert_eq!(rig.withdraw(Target::Evidence).await.unwrap_err(), "outcome-in-progress");

    *rig.exchange_down.lock().unwrap() = false;
    drive(&rig).await;
    assert_eq!(row(&rig, OutcomeKind::Evidence).await.state, OutcomeState::Waiting);
    assert_eq!(rig.withdraw(Target::Evidence).await.unwrap_err(), "outcome-in-progress");
    assert_eq!(rig.sent.lock().unwrap().len(), 1, "only the evidence record was handed on");

    rig.answer_about(&evidence.record_id, |send| send.state = SendState::Accepted);
    drive(&rig).await;
    let withdrawal = rig.withdraw(Target::Evidence).await.unwrap();
    assert_eq!(rig.sent.lock().unwrap().len(), 2);
    assert_eq!(record_id_of(&rig.last_sent()), withdrawal.record_id);
}

#[tokio::test]
async fn a_send_that_the_service_lost_is_queued_again_or_stopped_without_a_text() {
    let rig = rig().await;
    let out = rig.withdraw(Target::Evidence).await.unwrap();
    rig.sends.lock().unwrap().clear();

    drive(&rig).await;
    assert_eq!(rig.sent.lock().unwrap().len(), 2);
    assert_eq!(row(&rig, OutcomeKind::Withdrawal).await.record_id, out.record_id);

    // A restored row has no text.
    let mut held = row(&rig, OutcomeKind::Withdrawal).await;
    held.envelope = None;
    put_row(&rig.fix.host, OUTCOMES, &row_id(&held.agreement, held.kind), &held).await.unwrap();
    rig.sends.lock().unwrap().clear();
    drive(&rig).await;

    let held = row(&rig, OutcomeKind::Withdrawal).await;
    assert_eq!(held.state, OutcomeState::Stopped);
    assert_eq!(held.code.as_deref(), Some("send-lost"));
}

#[tokio::test]
async fn an_export_holds_no_signed_text_and_an_import_stops_what_waited() {
    let rig = rig().await;
    rig.publish(&[]).await.unwrap();
    // An agreement is restored only with its quote's disclosures, which this
    // fixture does not keep.
    delete_row(&rig.fix.host, AGREEMENTS, &rig.deal.agreement).await.unwrap();
    let bundle = backup::export(&rig.fix.host, NoParams {}).await.unwrap();
    let rows = &bundle.sections[SECTION_OUTCOMES];
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["payload"]["envelope"], Value::Null);
    let size = serde_json::to_vec(rows).unwrap().len();
    assert!(size < 1_000, "{size}");

    backup::import(&rig.fix.host, ImportInput { bundle }).await.unwrap();

    let held = row(&rig, OutcomeKind::Evidence).await;
    assert_eq!(held.state, OutcomeState::Stopped);
    assert_eq!(held.code.as_deref(), Some("send-lost"));
}

#[tokio::test]
async fn many_kept_records_export_small_and_the_waiting_ones_stop() {
    let rig = rig().await;
    rig.publish(&[]).await.unwrap();
    let kept = row(&rig, OutcomeKind::Evidence).await;
    delete_row(&rig.fix.host, AGREEMENTS, &rig.deal.agreement).await.unwrap();
    // Half still wait and hold a large signed text. Half have their receipt.
    for n in 0..100 {
        let waiting = n % 2 == 0;
        let mut next = kept.clone();
        next.agreement = format!("agreement-{n}");
        next.state = if waiting { OutcomeState::Waiting } else { OutcomeState::Accepted };
        next.envelope = waiting.then(|| "x".repeat(60 * 1024));
        next.receipt = (!waiting).then(|| "r".repeat(1_024));
        let id = row_id(&next.agreement, next.kind);
        put_row(&rig.fix.host, OUTCOMES, &id, &next).await.unwrap();
    }

    let bundle = backup::export(&rig.fix.host, NoParams {}).await.unwrap();
    let rows = &bundle.sections[SECTION_OUTCOMES];
    assert_eq!(rows.len(), 101);
    assert!(rows.iter().all(|row| row["payload"]["envelope"] == Value::Null));
    let size = serde_json::to_vec(rows).unwrap().len();
    assert!(size < 300 * 1024, "{size}");

    backup::import(&rig.fix.host, ImportInput { bundle }).await.unwrap();
    let id = row_id("agreement-0", OutcomeKind::Evidence);
    let held: OutcomeRow = get_row(&rig.fix.host, OUTCOMES, &id).await.unwrap().unwrap();
    assert_eq!(held.code.as_deref(), Some("send-lost"));
}

#[tokio::test]
async fn an_import_keeps_what_needs_no_signed_text() {
    let rig = rig().await;
    rig.publish(&[]).await.unwrap();
    let sent = row(&rig, OutcomeKind::Evidence).await;
    delete_row(&rig.fix.host, AGREEMENTS, &rig.deal.agreement).await.unwrap();
    let states = [
        ("kept", OutcomeKind::Opinion, OutcomeState::Kept),
        ("watched", OutcomeKind::FinalProof, OutcomeState::Watching),
        ("on-its-way", OutcomeKind::FinalProof, OutcomeState::Waiting),
    ];
    for (agreement, kind, state) in states {
        let mut next = sent.clone();
        (next.agreement, next.kind, next.state) = (agreement.to_string(), kind, state);
        put_row(&rig.fix.host, OUTCOMES, &row_id(agreement, kind), &next).await.unwrap();
    }
    let bundle = backup::export(&rig.fix.host, NoParams {}).await.unwrap();

    backup::import(&rig.fix.host, ImportInput { bundle }).await.unwrap();

    let held = |agreement: &'static str, kind| {
        let host = &rig.fix.host;
        async move {
            let id = row_id(agreement, kind);
            get_row::<OutcomeRow, _>(host, OUTCOMES, &id).await.unwrap().expect("a row")
        }
    };
    let kept = held("kept", OutcomeKind::Opinion).await;
    assert_eq!((kept.state, kept.envelope), (OutcomeState::Kept, None));
    for agreement in ["watched", "on-its-way"] {
        let proof = held(agreement, OutcomeKind::FinalProof).await;
        assert_eq!(proof.state, OutcomeState::Watching, "{agreement}");
        assert_eq!(proof.code, None, "{agreement}");
    }
}
