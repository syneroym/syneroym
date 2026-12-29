//! A write that stops after any of its store calls is finished by sending it
//! again.

use syneroym_roym_core::{
    testing::deal::{DealFixture, record_id_of},
    transaction::DealRole,
};

use super::{opinion, replacing, with_end};
use crate::app::evidence::{
    rows::{DEAL_TIMES, KEYS, OPINIONS, REPLACED, TEXTS},
    tests::support::Exchange,
};

const AUTHOR: DealRole = DealRole::QuoteAuthor;
const OTHER: DealRole = DealRole::Counterparty;

async fn crash_then_resend(exchange: &Exchange, envelope: &str, collection: &str, skip: usize) {
    exchange.host.crash_on_write_skip(collection, "*", skip);
    exchange.write_opinion(envelope).await.expect_err("the crash");
    assert!(exchange.host.was_crashed_write_hit(), "{collection} {skip} was not written");
    exchange.host.restart();
    exchange.write_opinion(envelope).await.expect("the next try finishes the write");
}

/// The row, without the times that two runs cannot share.
async fn stored(exchange: &Exchange, envelope: &str) -> (Option<u8>, Option<String>, bool) {
    let rows = exchange.opinions().await;
    let row = &rows[&record_id_of(envelope)];
    (row.rating, row.first_record_id.clone(), row.publish_at_secs.is_some())
}

#[tokio::test]
async fn a_first_opinion_survives_a_stop_after_any_write() {
    // The times, the noted write, the text, the key, the list row, the date.
    let writes =
        [(DEAL_TIMES, 0), (DEAL_TIMES, 1), (TEXTS, 0), (KEYS, 0), (OPINIONS, 0), (OPINIONS, 1)];
    for (collection, skip) in writes {
        let exchange = Exchange::new();
        let deal = exchange.deal().await;
        let envelope = opinion(&deal, AUTHOR, Some(1));

        crash_then_resend(&exchange, &envelope, collection, skip).await;

        assert_eq!(stored(&exchange, &envelope).await, (Some(1), None, true), "{collection}");
        assert_eq!(exchange.count(TEXTS).await, 1, "{collection}");
        assert_eq!(exchange.count(DEAL_TIMES).await, 1, "{collection}");
    }
}

/// A deal where both wrote, and the first version of the writer's opinion.
async fn revealed() -> (Exchange, DealFixture, String) {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    let first = with_end(&deal, AUTHOR, Some(1));
    exchange.write_opinion(&first).await.unwrap();
    exchange.write_opinion(&with_end(&deal, OTHER, Some(2))).await.unwrap();
    (exchange, deal, first)
}

#[tokio::test]
async fn a_revision_keeps_the_first_version_after_a_stop_after_any_write() {
    // The text, the replaced id, the list row, the key row.
    for collection in [TEXTS, REPLACED, OPINIONS, KEYS] {
        let (exchange, deal, first) = revealed().await;
        let second = replacing(&deal, AUTHOR, Some(2), &first);

        crash_then_resend(&exchange, &second, collection, 0).await;

        let rows = exchange.opinions().await;
        let row = &rows[&record_id_of(&second)];
        let kept = row.first_record_id.as_deref();
        assert_eq!((row.rating, kept), (Some(2), Some(record_id_of(&first).as_str())));
        assert_eq!(exchange.count(TEXTS).await, 3, "{collection}: the first text stays");
    }
}
