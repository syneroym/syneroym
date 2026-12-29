//! What a party is told about the opinions of a deal, and who is told nothing.

use syneroym_roym_core::{
    clock,
    deal::transition::CommitmentState,
    method::exchange::opinions::{OpinionStateOutput, WindowSetBy},
    reputation::windows::OpinionState,
    testing::deal::{DealFixture, OpinionOptions, Party},
    transaction::DealRole,
};

use super::support::Exchange;

const AUTHOR: DealRole = DealRole::QuoteAuthor;
const OTHER: DealRole = DealRole::Counterparty;
const CALLER: &str = "did:key:zCaller";
const DAY: u64 = 24 * 60 * 60;

fn opinion(deal: &DealFixture, author: DealRole, rating: Option<u8>) -> String {
    let records = vec![deal.snapshot(2, &deal.all(CommitmentState::Fulfilled))];
    deal.opinion(author, OpinionOptions { rating, records, ..OpinionOptions::default() })
}

async fn ask(exchange: &Exchange, deal: &DealFixture, asker: DealRole) -> OpinionStateOutput {
    ask_at(exchange, deal, asker, clock::now_secs()).await
}

async fn ask_at(
    exchange: &Exchange,
    deal: &DealFixture,
    asker: DealRole,
    now: u64,
) -> OpinionStateOutput {
    let request = deal.state_request(asker, CALLER, now);
    exchange.state(request, CALLER, now).await.expect("an answer")
}

#[tokio::test]
async fn a_deal_that_is_not_here_is_unknown() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;

    let answer = ask(&exchange, &deal, AUTHOR).await;

    assert_eq!(answer, OpinionStateOutput::bare(OpinionState::Unknown));
}

#[tokio::test]
async fn a_request_is_refused_unless_it_is_fresh_and_names_this_exchange_and_caller() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    let now = clock::now_secs();
    let request = deal.state_request(AUTHOR, CALLER, now);

    let other = exchange.state(request.clone(), "did:key:zSomeone", now).await;
    assert_eq!(other.unwrap_err(), "record-refused");
    let late = exchange.state(request, CALLER, now + 301).await;
    assert_eq!(late.unwrap_err(), "request-expired");

    let mut elsewhere = exchange.deal().await;
    elsewhere.home_exchange = "did:key:zElsewhere".to_string();
    let request = elsewhere.state_request(AUTHOR, CALLER, now);
    let refused = exchange.state(request, CALLER, now).await;
    assert_eq!(refused.unwrap_err(), "not-home-exchange");
}

#[tokio::test]
async fn a_person_who_is_not_a_party_learns_nothing() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    exchange.write_opinion(&opinion(&deal, AUTHOR, Some(1))).await.unwrap();
    let mut stranger = exchange.deal().await;
    stranger.agreement = deal.agreement.clone();
    stranger.author = Party::new();

    let answer = ask(&exchange, &stranger, AUTHOR).await;

    assert_eq!(answer, OpinionStateOutput::bare(OpinionState::Unknown));
}

#[tokio::test]
async fn while_sealed_a_party_learns_that_the_other_wrote_and_not_what() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    exchange.write_opinion(&opinion(&deal, AUTHOR, Some(1))).await.unwrap();

    let theirs = ask(&exchange, &deal, OTHER).await;
    assert_eq!(theirs.state, OpinionState::Sealed);
    assert!(theirs.other_wrote);
    assert_eq!(theirs.window_set_by, Some(WindowSetBy::Cap));
    assert!(theirs.mine.is_none() && theirs.theirs.is_none());
    assert_eq!((theirs.reveal_at_secs, theirs.publish_at_secs), (None, None));

    let mine = ask(&exchange, &deal, AUTHOR).await;
    assert!(!mine.other_wrote);
    assert_eq!(mine.window_set_by, Some(WindowSetBy::FinalProof));
}

#[tokio::test]
async fn from_the_reveal_on_both_read_both_and_the_date_of_publication() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    let first = opinion(&deal, AUTHOR, Some(1));
    let second = opinion(&deal, OTHER, Some(2));
    exchange.write_opinion(&first).await.unwrap();
    exchange.write_opinion(&second).await.unwrap();

    let answer = ask(&exchange, &deal, AUTHOR).await;

    assert_eq!(answer.state, OpinionState::Revealed);
    let mine = answer.mine.expect("mine");
    let theirs = answer.theirs.expect("theirs");
    assert_eq!((mine.envelope, theirs.envelope), (Some(first), Some(second)));
    assert_eq!(theirs.author_did, deal.counterparty.did);
    assert!(answer.publish_at_secs.is_some() && answer.reveal_at_secs.is_some());
    assert!(!answer.publish_may_move_earlier, "both showed that the work ended");

    let later = ask_at(&exchange, &deal, OTHER, clock::now_secs() + 8 * DAY).await;
    assert_eq!(later.state, OpinionState::Published);
}

#[tokio::test]
async fn without_a_final_report_the_date_of_publication_can_still_move() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    let halves = |author| deal.opinion(author, OpinionOptions::default());
    exchange.write_opinion(&halves(AUTHOR)).await.unwrap();
    exchange.write_opinion(&halves(OTHER)).await.unwrap();

    let answer = ask(&exchange, &deal, AUTHOR).await;

    assert_eq!(answer.state, OpinionState::Revealed);
    assert!(answer.publish_may_move_earlier);
}
