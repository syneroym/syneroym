//! Responses and withdrawals beside an evidence record.

use serde_json::json;
use syneroym_roym_core::{
    deal::transition::CommitmentState,
    record::{Envelope, RecordDraft},
    reputation::records::WithdrawalLabel,
    testing::deal::{DealFixture, ResponseOptions, record_id_of},
    transaction::DealRole,
};

use super::{
    super::rows::{KEYS, ROWS, TEXTS},
    support::{Exchange, by_writer, report},
};

fn response(deal: &DealFixture, supersedes: Option<String>) -> String {
    let options = ResponseOptions { supersedes, ..ResponseOptions::default() };
    deal.response(DealRole::Counterparty, options)
}

/// A response that answers with a later report of the writer.
fn with_report(deal: &DealFixture, seq: u32, supersedes: Option<String>) -> String {
    let records = vec![deal.snapshot(seq, &deal.all(CommitmentState::Fulfilled))];
    let options = ResponseOptions { records, supersedes, ..ResponseOptions::default() };
    deal.response(DealRole::Counterparty, options)
}

/// A response whose signer names itself as the author of the record.
fn naming_itself(deal: &DealFixture) -> String {
    let envelope = Envelope::from_json(&response(deal, None)).unwrap();
    let mut payload = envelope.payload;
    payload["author_did"] = json!(deal.counterparty.did);
    deal.counterparty.sign_draft(RecordDraft {
        version: envelope.version,
        record_type: envelope.record_type,
        subject: envelope.subject,
        payload,
        expires_at_secs: None,
        supersedes: None,
    })
}

#[tokio::test]
async fn a_response_is_stored_beside_the_record_and_replaced() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    let evidence = by_writer(&deal, 1);
    exchange.publish(&evidence).await.unwrap();

    let first = with_report(&deal, 2, None);
    let receipt = exchange.respond(&first).await.unwrap();
    assert_eq!(exchange.respond(&first).await.unwrap(), receipt);

    assert_eq!(exchange.respond(&response(&deal, None)).await.unwrap_err(), "not-latest");
    let older = with_report(&deal, 1, Some(record_id_of(&first)));
    assert_eq!(exchange.respond(&older).await.unwrap_err(), "older-record");

    let second = with_report(&deal, 3, Some(record_id_of(&first)));
    exchange.respond(&second).await.unwrap();

    let row = exchange.rows().await[&record_id_of(&evidence)].clone();
    assert_eq!(row.response_record_id, Some(record_id_of(&second)));
    assert_eq!(row.response_for_record_id, Some(record_id_of(&evidence)));
    assert_eq!(row.response_snapshot_seq, Some(3));
    assert_eq!(exchange.respond(&first).await.unwrap_err(), "superseded");
    assert_eq!(exchange.count(TEXTS).await, 2, "the record and the current response");
}

#[tokio::test]
async fn a_response_stays_with_a_replaced_record_and_is_allowed_after_a_withdrawal() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    let first = by_writer(&deal, 1);
    exchange.publish(&first).await.unwrap();
    let answer = response(&deal, None);
    exchange.respond(&answer).await.unwrap();

    let mut options = report(&deal, 2, CommitmentState::Claimed);
    options.supersedes = Some(record_id_of(&first));
    let second = deal.evidence(DealRole::QuoteAuthor, options);
    exchange.publish(&second).await.unwrap();
    let withdrawal = deal.withdrawal(DealRole::QuoteAuthor, WithdrawalLabel::Forgiven);
    exchange.withdraw(&withdrawal).await.unwrap();

    let row = exchange.rows().await[&record_id_of(&second)].clone();
    assert_eq!(row.response_record_id, Some(record_id_of(&answer)));
    assert_eq!(row.response_for_record_id, Some(record_id_of(&first)), "an earlier version");
    let later = response(&deal, Some(record_id_of(&answer)));
    exchange.respond(&later).await.expect("allowed after a withdrawal");
}

#[tokio::test]
async fn a_response_may_drop_a_report_that_the_record_shows() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    let first = by_writer(&deal, 4);
    exchange.publish(&first).await.unwrap();
    let answer = with_report(&deal, 5, None);
    exchange.respond(&answer).await.unwrap();

    let without = response(&deal, Some(record_id_of(&answer)));
    assert_eq!(exchange.respond(&without).await.unwrap_err(), "older-record");

    let mut options = report(&deal, 5, CommitmentState::Fulfilled);
    options.supersedes = Some(record_id_of(&first));
    exchange.publish(&deal.evidence(DealRole::QuoteAuthor, options)).await.unwrap();

    let repeated = with_report(&deal, 5, Some(record_id_of(&answer)));
    assert_eq!(exchange.respond(&repeated).await.unwrap_err(), "older-record");
    exchange.respond(&without).await.expect("the record shows the report");
}

#[tokio::test]
async fn a_response_needs_its_record_and_its_subject() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;

    assert_eq!(exchange.respond(&response(&deal, None)).await.unwrap_err(), "no-such-record");

    exchange.publish(&by_writer(&deal, 1)).await.unwrap();
    let by_publisher = deal.response(DealRole::QuoteAuthor, ResponseOptions::default());
    assert_eq!(exchange.respond(&by_publisher).await.unwrap_err(), "no-such-record");
    let about_itself = naming_itself(&deal);
    assert_eq!(exchange.respond(&about_itself).await.unwrap_err(), "not-the-subject");
    let other = exchange.deal().await;
    assert_eq!(exchange.respond(&response(&other, None)).await.unwrap_err(), "no-such-record");
}

#[tokio::test]
async fn a_withdrawal_is_stored_once() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    let evidence = by_writer(&deal, 1);
    let forgiven = deal.withdrawal(DealRole::QuoteAuthor, WithdrawalLabel::Forgiven);
    assert_eq!(exchange.withdraw(&forgiven).await.unwrap_err(), "no-such-record");
    exchange.publish(&evidence).await.unwrap();

    let receipt = exchange.withdraw(&forgiven).await.unwrap();
    let again = deal.withdrawal(DealRole::QuoteAuthor, WithdrawalLabel::SettledOtherwise);
    assert_eq!(exchange.withdraw(&again).await.unwrap(), receipt, "the first receipt");

    let row = exchange.rows().await[&record_id_of(&evidence)].clone();
    assert_eq!(row.withdrawn, 1);
    assert_eq!(row.withdrawal_record_id, Some(record_id_of(&forgiven)));
    assert_eq!(row.withdrawal_for_record_id, Some(record_id_of(&evidence)));
    assert_eq!(exchange.count(KEYS).await, 2);
    assert_eq!(exchange.count(ROWS).await, 1);
}

#[tokio::test]
async fn only_the_publisher_withdraws() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    exchange.publish(&by_writer(&deal, 1)).await.unwrap();
    let by_subject = deal.withdrawal(DealRole::Counterparty, WithdrawalLabel::Forgiven);

    assert_eq!(exchange.withdraw(&by_subject).await.unwrap_err(), "no-such-record");
}
