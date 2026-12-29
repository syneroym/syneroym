//! Nothing about an opinion that nobody can read yet reaches anyone.

use serde_json::json;
use syneroym_app_host::AppDataLayer;
use syneroym_roym_core::{
    clock,
    method::exchange::reputation::{CounterpartySetsInput, EvidenceInput},
    reputation::{records::WithdrawalLabel, windows::OpinionState},
    testing::deal::{DealFixture, ResponseOptions},
    transaction::DealRole,
};

use super::{DAY, opinion, read_at, with_end};
use crate::app::evidence::{rows::OPINIONS, sets, tests::support::Exchange};

const AUTHOR: DealRole = DealRole::QuoteAuthor;
const OTHER: DealRole = DealRole::Counterparty;
const CALLER: &str = "did:key:zCaller";

async fn sealed_by_one() -> (Exchange, DealFixture, String) {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    let mine = with_end(&deal, AUTHOR, Some(0));
    exchange.write_opinion(&mine).await.expect("written");
    (exchange, deal, mine)
}

/// What the public sees of the person that the sealed opinion is about.
async fn assert_nothing_public(exchange: &Exchange, deal: &DealFixture) {
    let about =
        EvidenceInput { subject_did: deal.counterparty.did.clone(), ..EvidenceInput::default() };
    let page = read_at(exchange, about, clock::now_secs()).await;
    assert!(page.records.is_empty() && page.opinions.is_empty());
    assert_eq!(page.opinion_totals.opinions, 0);
    assert!(page.next_cursor.is_none() && page.next_opinions_cursor.is_none());
    assert!(page.memberships.is_empty() && page.memberships_left_out.is_empty());

    let dids = vec![deal.counterparty.did.clone(), deal.author.did.clone()];
    let answer = sets::counterparty_sets(&exchange.host, CounterpartySetsInput { dids })
        .await
        .expect("sets");
    assert!(answer.sets.iter().all(|set| set.total == 0), "{:?}", answer.sets);
}

#[tokio::test]
async fn a_sealed_opinion_is_nowhere_in_what_others_read() {
    let (exchange, deal, _) = sealed_by_one().await;
    assert_nothing_public(&exchange, &deal).await;

    let now = clock::now_secs();
    let asked = exchange.state(deal.state_request(OTHER, CALLER, now), CALLER, now).await.unwrap();
    assert_eq!(asked.state, OpinionState::Sealed);
    assert!(asked.other_wrote, "that they wrote is all that is said");
    assert!(asked.theirs.is_none() && asked.reveal_at_secs.is_none());

    let answered = deal.opinion_response(OTHER, ResponseOptions::default());
    assert_eq!(exchange.respond(&answered).await.unwrap_err(), "no-such-record");
    let taken = deal.opinion_withdrawal(OTHER, WithdrawalLabel::ComplaintWithdrawn);
    assert_eq!(exchange.withdraw(&taken).await.unwrap_err(), "no-such-record");

    let wrong = "did:key:zSomeoneElse";
    let request = deal.state_request(AUTHOR, CALLER, now);
    assert!(exchange.state(request, wrong, now).await.is_err());
}

#[tokio::test]
async fn a_wrong_publication_time_does_not_show_a_sealed_opinion() {
    let (exchange, deal, _) = sealed_by_one().await;
    for (row_id, _) in exchange.stored::<serde_json::Value>(OPINIONS).await {
        let patch = json!({ "publish_at_secs": 1 }).to_string().into_bytes();
        AppDataLayer::patch(&exchange.host, OPINIONS.to_string(), row_id, patch).await.unwrap();
    }

    let about =
        EvidenceInput { subject_did: deal.counterparty.did.clone(), ..EvidenceInput::default() };
    let page = read_at(&exchange, about, clock::now_secs()).await;

    assert!(page.opinions.is_empty());
    assert!(page.memberships.is_empty());
}

#[tokio::test]
async fn a_final_proof_moves_the_publication_earlier() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    exchange.write_opinion(&opinion(&deal, AUTHOR, Some(2))).await.unwrap();
    exchange.write_opinion(&opinion(&deal, OTHER, Some(2))).await.unwrap();
    let about =
        EvidenceInput { subject_did: deal.counterparty.did.clone(), ..EvidenceInput::default() };
    let later = clock::now_secs() + 8 * DAY;
    let before = read_at(&exchange, about.clone(), later).await;
    assert!(before.opinions.is_empty(), "without a report of the end the cap holds");

    let end = deal
        .snapshot(2, &deal.all(syneroym_roym_core::deal::transition::CommitmentState::Fulfilled));
    exchange.report_final(&deal.final_proof(AUTHOR, end)).await.expect("accepted");

    let after = read_at(&exchange, about, later).await;
    assert_eq!(after.opinions.len(), 1);
}
