//! What a party is told about the opinions of a deal, and who is told nothing.

use serde_json::json;
use syneroym_identity::Identity;
use syneroym_roym_core::{
    clock,
    deal::transition::CommitmentState,
    method::exchange::{
        opinions::{
            MAX_AUTHOR_PAIRS_BYTES, MAX_STATE_ANSWER_BYTES, OpinionStateOutput,
            ReadOpinionStateInput, WindowSetBy,
        },
        reputation::CheckState,
    },
    reputation::{records::MAX_REPUTATION_TEXT_BYTES, windows::OpinionState},
    testing::{
        TestHost,
        deal::{DealFixture, OpinionOptions, Party},
    },
    transaction::DealRole,
};

use super::{
    limits::members_only,
    support::{EXCHANGE, Exchange, seed_pairs},
};
use crate::app::{
    TRUSTED_AUTHORITIES,
    reputation_client::opinion_state::read_opinion_state,
    status_cache::tests::{member_did, signed_credential},
};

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

/// How many credentials of one person fit under the limit of their pairs.
fn most_credentials(authority: &Identity, member: &str) -> usize {
    // The times are as long as those of the credentials that are stored.
    let now = clock::now_secs();
    let credential = signed_credential(authority, &member_did(authority), member, now + DAY, now);
    let one = serde_json::to_vec(&credential).unwrap().len() + 1;
    (MAX_AUTHOR_PAIRS_BYTES - 1_024) / one
}

#[tokio::test]
async fn the_largest_answer_is_read_and_both_authors_are_labelled() {
    let exchange = Exchange::new();
    let authority = Identity::generate().unwrap();
    let issuer = member_did(&authority);
    exchange.set_settings(members_only(&issuer));
    let deal = exchange.deal().await;
    let authors = [&deal.author.did, &deal.counterparty.did];
    for did in authors {
        seed_pairs(&exchange, &authority, did, most_credentials(&authority, did));
    }
    let long = "a".repeat(MAX_REPUTATION_TEXT_BYTES);
    for author in [AUTHOR, OTHER] {
        let records = vec![deal.snapshot(2, &deal.all(CommitmentState::Fulfilled))];
        let options = OpinionOptions { text: long.clone(), records, ..OpinionOptions::default() };
        exchange.write_opinion(&deal.opinion(author, options)).await.expect("written");
    }

    let answer = ask(&exchange, &deal, AUTHOR).await;

    assert_eq!((answer.memberships.len(), answer.memberships_left_out.len()), (2, 0));
    let bytes = serde_json::to_vec(&answer).unwrap().len();
    assert!(bytes > MAX_AUTHOR_PAIRS_BYTES && bytes < MAX_STATE_ANSWER_BYTES, "{bytes}");

    let asker = TestHost::default();
    asker.set_service_id(CALLER);
    asker.set_now(clock::now_secs());
    deal.author.install_on(&asker);
    let row = json!({ "issuer_did": issuer, "address": EXCHANGE, "name": "Guild" });
    asker.set_storage_row(TRUSTED_AUTHORITIES, &issuer, &row);
    let held = serde_json::to_string(&answer).unwrap();
    asker.on_call(EXCHANGE, "exchange.opinion-state", move |_| Ok(held.clone()));
    let input = ReadOpinionStateInput {
        agreement: deal.agreement.clone(),
        home_exchange: EXCHANGE.to_string(),
        with_signed_text: false,
    };

    let read = read_opinion_state(&asker, input).await.expect("read");

    for item in [read.mine, read.theirs] {
        let item = item.expect("an opinion");
        assert_eq!(item.state, CheckState::Checked, "{:?}", item.code);
        assert!(item.membership.is_some());
    }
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
