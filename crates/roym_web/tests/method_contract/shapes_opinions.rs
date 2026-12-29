//! The answers of the opinion methods at an exchange.

use serde_json::json;
use syneroym_roym_core::{
    deal::transition::CommitmentState,
    services,
    testing::deal::{DealFixture, OpinionOptions, ResponseOptions},
    transaction::DealRole,
};

use super::{
    evidence_fixtures::{listed_deal, seed_published_opinion, write},
    fixtures::{both_rpc, env},
    helpers::{Harness, harness, owner_did},
    shapes::{assert_shape, rpc},
};

fn opinion(deal: &DealFixture, author: DealRole) -> String {
    let records = vec![deal.snapshot(2, &deal.all(CommitmentState::Fulfilled))];
    let options = OpinionOptions { rating: Some(2), records, ..OpinionOptions::default() };
    deal.opinion(author, options)
}

async fn state(h: &Harness, deal: &DealFixture, asker: DealRole) -> serde_json::Value {
    let request = deal.state_request(asker, &owner_did(), DealFixture::now());
    let call = env("exchange.opinion-state", json!({ "request": request }));
    let (_, native) = h.wire_invoke(services::EXCHANGE, &call).await;
    native["result"].clone()
}

#[tokio::test]
async fn opinion_shapes() {
    let h = harness().await;
    let deal = listed_deal(&h).await;

    let (_, written) =
        write(&h, "exchange.write-opinion", &opinion(&deal, DealRole::QuoteAuthor)).await;
    assert_shape("exchange_write_opinion", &written["result"]);
    let sealed = state(&h, &deal, DealRole::Counterparty).await;
    assert_shape("exchange_opinion_state_sealed", &sealed);

    let end = deal.snapshot(2, &deal.all(CommitmentState::Fulfilled));
    let report = deal.final_proof(DealRole::Counterparty, end);
    let (_, reported) = write(&h, "exchange.report-final", &report).await;
    assert_shape("exchange_report_final", &reported["result"]);

    write(&h, "exchange.write-opinion", &opinion(&deal, DealRole::Counterparty)).await;
    let answer = deal.opinion_response(DealRole::Counterparty, ResponseOptions::default());
    write(&h, "exchange.respond", &answer).await;
    let revealed = state(&h, &deal, DealRole::Counterparty).await;
    assert_shape("exchange_opinion_state_revealed", &revealed);
}

#[tokio::test]
async fn published_opinion_shapes() {
    let h = harness().await;
    let deal = listed_deal(&h).await;
    let about = json!({ "subject_did": deal.counterparty.did });
    // Both builds make their collections on the first read.
    both_rpc(&h, "exchange.evidence", about.clone()).await;
    seed_published_opinion(&h, &deal, &opinion(&deal, DealRole::QuoteAuthor)).await;

    let found = rpc(&h, "exchange.evidence", about).await;

    assert_shape("exchange_evidence_with_opinion", &found);
}
