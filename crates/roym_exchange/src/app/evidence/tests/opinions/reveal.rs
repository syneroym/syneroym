//! When the two opinions of a deal become public.

use syneroym_roym_core::{
    deal::{CommitmentKind, transition::CommitmentState},
    reputation::{
        records::deal_key,
        windows::{OPINION_RESOLUTION_SECS, OPINION_WRITE_SECS},
    },
    testing::deal::{DealFixture, Party, record_id_of},
    transaction::DealRole,
};

use super::{opinion, with_end};
use crate::app::evidence::{
    rows::DEAL_TIMES,
    tests::support::{EXCHANGE, Exchange, report},
    times::TimesRow,
};

const AUTHOR: DealRole = DealRole::QuoteAuthor;
const OTHER: DealRole = DealRole::Counterparty;

async fn times_of(exchange: &Exchange, deal: &DealFixture) -> TimesRow {
    let key = deal_key(&deal.agreement, &deal.author.did, &deal.counterparty.did);
    exchange.stored::<TimesRow>(DEAL_TIMES).await.remove(&key).expect("the times of the deal")
}

async fn publish_at(exchange: &Exchange, envelope: &str) -> Option<u64> {
    exchange.opinions().await[&record_id_of(envelope)].publish_at_secs
}

#[tokio::test]
async fn two_opinions_open_together_a_week_after_the_reveal() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    let mine = with_end(&deal, AUTHOR, Some(2));
    let theirs = with_end(&deal, OTHER, Some(1));

    exchange.write_opinion(&mine).await.unwrap();
    exchange.write_opinion(&theirs).await.unwrap();

    let times = times_of(&exchange, &deal).await;
    let rows = exchange.opinions().await;
    let reveal = rows.values().map(|row| row.first_received_at_secs).max().unwrap();
    let final_at = times.quote_author_final_at_secs.expect("a final report");
    let expected = Some(reveal.max(final_at) + OPINION_RESOLUTION_SECS);
    assert_eq!(publish_at(&exchange, &mine).await, expected);
    assert_eq!(publish_at(&exchange, &theirs).await, expected);
}

#[tokio::test]
async fn one_opinion_opens_when_the_time_of_the_other_party_ends() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    let mine = opinion(&deal, AUTHOR, Some(2));
    exchange.write_opinion(&mine).await.unwrap();
    let long = publish_at(&exchange, &mine).await.expect("a latest date");

    let report = report(&deal, 2, CommitmentState::Fulfilled);
    exchange.publish(&deal.evidence(OTHER, report)).await.unwrap();

    let times = times_of(&exchange, &deal).await;
    let other_final = times.counterparty_final_at_secs.expect("their final report");
    let expected = other_final + OPINION_WRITE_SECS + OPINION_RESOLUTION_SECS;
    assert_eq!(publish_at(&exchange, &mine).await, Some(expected));
    assert!(expected < long, "the report moved the date earlier");
}

#[tokio::test]
async fn keys_that_name_the_same_agreement_open_no_seal() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    let mine = with_end(&deal, AUTHOR, Some(2));
    exchange.write_opinion(&mine).await.unwrap();
    let before = publish_at(&exchange, &mine).await;

    let owed = [(AUTHOR, CommitmentKind::Fulfilment), (OTHER, CommitmentKind::Fulfilment)];
    let mut forged = DealFixture::between(Party::new(), Party::new(), EXCHANGE, &owed, 1);
    forged.agreement = deal.agreement.clone();
    let forged = exchange.listed(forged).await;
    exchange.write_opinion(&with_end(&forged, AUTHOR, Some(0))).await.unwrap();
    exchange.write_opinion(&with_end(&forged, OTHER, Some(0))).await.unwrap();

    assert_eq!(publish_at(&exchange, &mine).await, before);
    assert_eq!(exchange.count(DEAL_TIMES).await, 2);
}
