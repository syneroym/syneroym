//! Answers to an opinion and taking one back.

use syneroym_roym_core::{
    clock,
    method::exchange::opinions::OpinionStateOutput,
    reputation::records::WithdrawalLabel,
    testing::deal::{DealFixture, ResponseOptions, record_id_of},
    transaction::DealRole,
};

use super::{opinion, replacing, with_end};
use crate::app::evidence::{
    rows::{DEAL_TIMES, OPINIONS, TEXTS, TextRow},
    tests::support::Exchange,
};

const AUTHOR: DealRole = DealRole::QuoteAuthor;
const OTHER: DealRole = DealRole::Counterparty;
const CALLER: &str = "did:key:zCaller";

fn answer(deal: &DealFixture, supersedes: Option<String>) -> String {
    deal.opinion_response(OTHER, ResponseOptions { supersedes, ..ResponseOptions::default() })
}

fn taken_back(deal: &DealFixture) -> String {
    deal.opinion_withdrawal(AUTHOR, WithdrawalLabel::ComplaintWithdrawn)
}

async fn state_of(exchange: &Exchange, deal: &DealFixture, asker: DealRole) -> OpinionStateOutput {
    let now = clock::now_secs();
    let request = deal.state_request(asker, CALLER, now);
    exchange.state(request, CALLER, now).await.expect("an answer")
}

/// The stored text of the record `envelope`.
async fn text_of(exchange: &Exchange, envelope: &str) -> String {
    let mut texts = exchange.stored::<TextRow>(TEXTS).await;
    texts.remove(&record_id_of(envelope)).expect("a text row").envelope
}

#[tokio::test]
async fn an_answer_waits_for_the_reveal() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    assert_eq!(exchange.respond(&answer(&deal, None)).await.unwrap_err(), "no-such-record");

    exchange.write_opinion(&opinion(&deal, AUTHOR, Some(0))).await.unwrap();
    assert_eq!(exchange.respond(&answer(&deal, None)).await.unwrap_err(), "no-such-record");

    exchange.write_opinion(&opinion(&deal, OTHER, Some(2))).await.unwrap();
    let first = answer(&deal, None);
    let receipt = exchange.respond(&first).await.unwrap();
    assert_eq!(exchange.respond(&first).await.unwrap(), receipt);

    let unrelated = answer(&deal, Some(record_id_of(&opinion(&deal, AUTHOR, Some(1)))));
    assert_eq!(exchange.respond(&unrelated).await.unwrap_err(), "not-latest");
    exchange.respond(&answer(&deal, Some(record_id_of(&first)))).await.expect("a new answer");

    let shown = state_of(&exchange, &deal, AUTHOR).await;
    assert!(shown.mine.expect("mine").response.is_some());
}

#[tokio::test]
async fn an_answer_carries_words_only() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    exchange.write_opinion(&opinion(&deal, AUTHOR, Some(1))).await.unwrap();
    exchange.write_opinion(&opinion(&deal, OTHER, Some(1))).await.unwrap();
    let records = vec![deal.claim(1)];
    let proof = ResponseOptions { records, ..ResponseOptions::default() };

    let refused = exchange.respond(&deal.opinion_response(OTHER, proof)).await;

    assert_eq!(refused.unwrap_err(), "record-not-allowed");
}

#[tokio::test]
async fn a_sealed_opinion_that_is_taken_back_loses_its_text_and_keeps_its_receipt() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    let mine = with_end(&deal, AUTHOR, Some(0));
    let receipt = exchange.write_opinion(&mine).await.unwrap();

    let taken = exchange.withdraw(&taken_back(&deal)).await.unwrap();

    assert_eq!(text_of(&exchange, &mine).await, "", "no text is left");
    assert_eq!(exchange.write_opinion(&mine).await.unwrap(), receipt);
    assert_eq!(exchange.withdraw(&taken_back(&deal)).await.unwrap(), taken);
    let row = exchange.opinions().await.remove(&record_id_of(&mine)).expect("the row stays");
    assert_eq!((row.taken_sealed, row.publish_at_secs), (1, None));
    assert!(row.remove_after_secs.is_some());
    let again = replacing(&deal, AUTHOR, Some(2), &mine);
    assert_eq!(exchange.write_opinion(&again).await.unwrap_err(), "withdrawn");
    assert_eq!(exchange.respond(&answer(&deal, None)).await.unwrap_err(), "no-such-record");
}

#[tokio::test]
async fn a_withdrawal_that_stopped_before_the_text_was_emptied_is_finished() {
    // The mark on the list row, and the text itself.
    for collection in [OPINIONS, TEXTS] {
        let exchange = Exchange::new();
        let deal = exchange.deal().await;
        let mine = with_end(&deal, AUTHOR, Some(0));
        let receipt = exchange.write_opinion(&mine).await.unwrap();

        // The first write to each stores the withdrawal.
        exchange.host.crash_on_write_skip(collection, "*", 1);
        exchange.withdraw(&taken_back(&deal)).await.expect_err("the crash");
        assert!(exchange.host.was_crashed_write_hit(), "{collection}");
        assert_eq!(text_of(&exchange, &mine).await, mine, "{collection}");
        exchange.host.restart();
        exchange.withdraw(&taken_back(&deal)).await.expect("the next try finishes it");

        assert_eq!(text_of(&exchange, &mine).await, "", "{collection}");
        assert_eq!(exchange.write_opinion(&mine).await.unwrap(), receipt, "{collection}");
        let row = exchange.opinions().await.remove(&record_id_of(&mine)).expect("the row");
        assert_eq!((row.taken_sealed, row.publish_at_secs), (1, None), "{collection}");
    }
}

#[tokio::test]
async fn an_opinion_taken_back_while_sealed_counts_as_written() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    exchange.write_opinion(&with_end(&deal, AUTHOR, Some(0))).await.unwrap();
    exchange.withdraw(&taken_back(&deal)).await.unwrap();
    let theirs = with_end(&deal, OTHER, Some(2));
    exchange.write_opinion(&theirs).await.unwrap();

    let shown = state_of(&exchange, &deal, OTHER).await;

    assert!(shown.other_withdrew_sealed && !shown.other_removed_sealed);
    assert!(shown.theirs.is_none(), "nothing of what they wrote");
    assert_eq!(shown.mine.expect("mine").envelope, Some(theirs.clone()));
    let row = exchange.opinions().await.remove(&record_id_of(&theirs)).expect("a row");
    assert!(row.publish_at_secs.is_some());
    assert_eq!(exchange.count(DEAL_TIMES).await, 1);
}

#[tokio::test]
async fn a_revealed_opinion_that_is_taken_back_stays_with_its_words() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    let mine = opinion(&deal, AUTHOR, Some(1));
    exchange.write_opinion(&mine).await.unwrap();
    exchange.write_opinion(&opinion(&deal, OTHER, Some(1))).await.unwrap();

    exchange.withdraw(&taken_back(&deal)).await.unwrap();

    let shown = state_of(&exchange, &deal, OTHER).await;
    let item = shown.theirs.expect("theirs");
    assert_eq!(item.envelope, Some(mine));
    assert!(item.withdrawal.is_some());
    assert!(!shown.other_withdrew_sealed);
}

#[tokio::test]
async fn there_is_nothing_to_take_back_without_an_opinion() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;

    let refused = exchange.withdraw(&taken_back(&deal)).await;

    assert_eq!(refused.unwrap_err(), "no-such-record");
}
