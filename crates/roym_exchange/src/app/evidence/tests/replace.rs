//! Sending again, replacing, and finishing a write that a crash cut short.

use syneroym_roym_core::{
    deal::transition::CommitmentState,
    reputation::records::WithdrawalLabel,
    testing::deal::{DealFixture, EvidenceOptions, record_id_of},
    transaction::DealRole,
};

use super::{
    super::rows::{EvidenceRow, KEYS, KeyRow, REPLACED, ROWS, TEXTS},
    support::{Exchange, by_writer, report},
};

fn replacing(deal: &DealFixture, seq: u32, previous: &str) -> String {
    let mut options = report(deal, seq, CommitmentState::Claimed);
    options.supersedes = Some(record_id_of(previous));
    deal.evidence(DealRole::QuoteAuthor, options)
}

#[tokio::test]
async fn the_same_envelope_gets_the_same_receipt_and_changes_nothing() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    let envelope = by_writer(&deal, 1);

    let first = exchange.publish(&envelope).await.unwrap();
    let again = exchange.publish(&envelope).await.unwrap();

    assert_eq!(first, again);
    assert_eq!(exchange.count(ROWS).await, 1);
    assert_eq!(exchange.count(TEXTS).await, 1);
}

/// Every field of the row, also the ones that go back to empty.
#[tokio::test]
async fn a_replacement_rewrites_the_whole_row_and_keeps_what_others_wrote() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    let mut options = report(&deal, 1, CommitmentState::Claimed);
    options.not_received = vec!["c2".to_string()];
    let first = deal.evidence(DealRole::QuoteAuthor, options);
    exchange.publish(&first).await.unwrap();
    let before = exchange.rows().await[&record_id_of(&first)].clone();
    assert_eq!((before.with_not_received, before.snapshot_seq), (1, Some(1)));

    let second = replacing(&deal, 2, &first);
    exchange.publish(&second).await.unwrap();

    let after = exchange.rows().await[&record_id_of(&second)].clone();
    let expected = EvidenceRow {
        record_id: record_id_of(&second),
        received_at_secs: after.received_at_secs,
        snapshot_seq: Some(2),
        not_received: Vec::new(),
        with_not_received: 0,
        not_received_changed_at_secs: Some(after.received_at_secs),
        ..before.clone()
    };
    assert_eq!(after, expected);
    assert_eq!(after.first_received_at_secs, before.first_received_at_secs);
    assert_eq!(exchange.count(ROWS).await, 1, "a replacement does not move the record");
    assert_eq!(exchange.count(TEXTS).await, 1, "the old text is gone");
}

#[tokio::test]
async fn what_a_replacement_may_not_do() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    let first = by_writer(&deal, 3);
    exchange.publish(&first).await.unwrap();

    let unnamed = by_writer(&deal, 4);
    assert_eq!(exchange.publish(&unnamed).await.unwrap_err(), "not-latest");

    let older = replacing(&deal, 2, &first);
    assert_eq!(exchange.publish(&older).await.unwrap_err(), "older-record");

    let second = replacing(&deal, 5, &first);
    exchange.publish(&second).await.unwrap();
    assert_eq!(exchange.publish(&first).await.unwrap_err(), "superseded");

    let withdrawal = deal.withdrawal(DealRole::QuoteAuthor, WithdrawalLabel::Forgiven);
    exchange.withdraw(&withdrawal).await.unwrap();
    let third = replacing(&deal, 6, &second);
    assert_eq!(exchange.publish(&third).await.unwrap_err(), "withdrawn");
}

#[tokio::test]
async fn a_replacement_without_the_report_is_older() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    let options = EvidenceOptions {
        records: vec![deal.snapshot_by(&deal.author, 1, &deal.all(CommitmentState::Claimed))],
        ..EvidenceOptions::default()
    };
    let first = deal.evidence(DealRole::Counterparty, options);
    exchange.publish(&first).await.unwrap();

    let without =
        EvidenceOptions { supersedes: Some(record_id_of(&first)), ..EvidenceOptions::default() };
    let second = deal.evidence(DealRole::Counterparty, without);

    assert_eq!(exchange.publish(&second).await.unwrap_err(), "older-record");
}

/// Crashes on the write number `skip` to `collection`, then sends again.
async fn crash_then_resend(
    exchange: &Exchange,
    envelope: &str,
    collection: &str,
    skip: usize,
) -> String {
    exchange.host.crash_on_write_skip(collection, "*", skip);
    exchange.publish(envelope).await.expect_err("the crash");
    assert!(exchange.host.was_crashed_write_hit(), "{collection} was not written");
    exchange.host.restart();
    exchange.publish(envelope).await.expect("the next try repairs the key")
}

async fn check_one_record(exchange: &Exchange, envelope: &str) {
    let record_id = record_id_of(envelope);
    let rows = exchange.rows().await;
    assert_eq!(rows.len(), 1);
    assert!(rows.contains_key(&record_id), "the row holds the new record");
    let keys = exchange.stored::<KeyRow>(KEYS).await;
    assert_eq!(keys.len(), 1);
    assert_eq!(keys.values().next().unwrap().record_id, record_id);
}

#[tokio::test]
async fn a_crash_after_each_write_of_a_first_record_is_repaired() {
    for collection in [TEXTS, KEYS, ROWS] {
        let exchange = Exchange::new();
        let deal = exchange.deal().await;
        let envelope = by_writer(&deal, 1);

        crash_then_resend(&exchange, &envelope, collection, 0).await;

        check_one_record(&exchange, &envelope).await;
        assert_eq!(exchange.count(TEXTS).await, 1, "{collection}");
    }
}

#[tokio::test]
async fn a_crash_after_each_write_of_a_replacement_is_repaired() {
    // The text, the replaced id, the list row, the key row, the old text.
    let writes = [(TEXTS, 0), (REPLACED, 0), (ROWS, 0), (KEYS, 0), (TEXTS, 1)];
    for (collection, skip) in writes {
        let exchange = Exchange::new();
        let deal = exchange.deal().await;
        let mut options = report(&deal, 1, CommitmentState::Claimed);
        options.not_received = vec!["c2".to_string()];
        let first = deal.evidence(DealRole::QuoteAuthor, options);
        exchange.publish(&first).await.unwrap();
        let second = replacing(&deal, 2, &first);

        crash_then_resend(&exchange, &second, collection, skip).await;

        check_one_record(&exchange, &second).await;
        // A crash at the delete leaves a text that no key row names, so no
        // read shows it. Retention removes it with the record.
        let texts = if (collection, skip) == (TEXTS, 1) { 2 } else { 1 };
        assert_eq!(exchange.count(TEXTS).await, texts, "{collection}");
        let row = exchange.rows().await[&record_id_of(&second)].clone();
        assert_eq!((row.snapshot_seq, row.with_not_received), (Some(2), 0), "{collection}");
        assert!(row.not_received.is_empty(), "{collection}");
        assert!(row.not_received_changed_at_secs.is_some(), "{collection}");
        assert_eq!(exchange.publish(&first).await.unwrap_err(), "superseded");
    }
}
