//! The time each party has to write, checked at its exact ends.

use syneroym_app_host::AppDataLayer;
use syneroym_roym_core::{
    clock,
    deal::transition::CommitmentState,
    reputation::{
        records::deal_key,
        windows::{OPINION_CAP_SECS, OPINION_WRITE_SECS},
    },
    testing::deal::{DealFixture, EvidenceOptions},
    transaction::DealRole,
};

use super::{DAY, opinion, with_end};
use crate::app::evidence::{
    rows::DEAL_TIMES,
    tests::support::{Exchange, report},
    times::TimesRow,
};

const AUTHOR: DealRole = DealRole::QuoteAuthor;
const OTHER: DealRole = DealRole::Counterparty;

async fn see_earlier(exchange: &Exchange, deal: &DealFixture, by: u64) {
    let seen_at = times_of(exchange, deal).await.seen_at_secs - by;
    let key = deal_key(&deal.agreement, &deal.author.did, &deal.counterparty.did);
    let patch = serde_json::json!({ "seen_at_secs": seen_at }).to_string().into_bytes();
    AppDataLayer::patch(&exchange.host, DEAL_TIMES.to_string(), key, patch).await.unwrap();
}

async fn times_of(exchange: &Exchange, deal: &DealFixture) -> TimesRow {
    let key = deal_key(&deal.agreement, &deal.author.did, &deal.counterparty.did);
    exchange.stored::<TimesRow>(DEAL_TIMES).await.remove(&key).expect("the times of the deal")
}

fn cap(times: &TimesRow) -> u64 {
    times.seen_at_secs.min(times.formed_at_secs) + OPINION_CAP_SECS
}

#[tokio::test]
async fn a_deal_that_arrives_after_years_has_no_time_left_to_write() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    let later = clock::now_secs() + 400 * DAY;

    let refused = exchange.write_opinion_at(&opinion(&deal, AUTHOR, None), later).await;

    assert_eq!(refused.unwrap_err(), "window-closed");
}

#[tokio::test]
async fn the_longest_time_to_write_ends_at_the_cap() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    exchange.write_opinion(&opinion(&deal, OTHER, Some(1))).await.unwrap();
    // Seen a day ago, so the cap falls inside the life of the exchange's
    // certificate, and the write one second before it can be signed.
    see_earlier(&exchange, &deal, DAY).await;
    let end = cap(&times_of(&exchange, &deal).await);
    let mine = opinion(&deal, AUTHOR, Some(1));

    let refused = exchange.write_opinion_at(&mine, end).await;
    assert_eq!(refused.unwrap_err(), "window-closed");

    exchange.write_opinion_at(&mine, end - 1).await.expect("one second before the end");
}

#[tokio::test]
async fn a_first_opinion_long_after_the_end_of_the_work_needs_the_other_side() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    let signed_at = clock::now_secs();
    let late = with_end(&deal, AUTHOR, Some(2));
    let after = signed_at + OPINION_WRITE_SECS + DAY;

    let refused = exchange.write_opinion_at(&late, after).await;
    assert_eq!(refused.unwrap_err(), "window-closed", "nobody else wrote");

    exchange.write_opinion(&opinion(&deal, OTHER, None)).await.unwrap();
    exchange.write_opinion_at(&late, after).await.expect("the other party wrote");
}

#[tokio::test]
async fn the_time_to_write_ends_fourteen_days_after_the_report_that_work_ended() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    let states = deal.all(CommitmentState::Fulfilled);
    let options = EvidenceOptions {
        records: vec![deal.snapshot(2, &states)],
        ..report(&deal, 2, CommitmentState::Fulfilled)
    };
    exchange.publish(&deal.evidence(AUTHOR, options)).await.unwrap();
    let times = times_of(&exchange, &deal).await;
    let end = times.quote_author_final_at_secs.expect("a final report") + OPINION_WRITE_SECS;
    let mine = opinion(&deal, AUTHOR, Some(1));

    assert_eq!(exchange.write_opinion_at(&mine, end).await.unwrap_err(), "window-closed");
    exchange.write_opinion_at(&mine, end - 1).await.expect("one second before the end");
}
