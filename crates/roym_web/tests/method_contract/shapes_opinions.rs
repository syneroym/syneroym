//! The answers of the opinion methods at an exchange.

use serde_json::json;
use syneroym_roym_core::{
    deal::transition::CommitmentState,
    services,
    testing::deal::{DealFixture, OpinionOptions, Party, ResponseOptions},
    transaction::DealRole,
};

use super::{
    evidence_fixtures::{listed_deal, listed_deal_by, seed_published_opinion, write},
    fixtures::{both_rpc, env},
    fixtures_status::seed_service_rows,
    helpers::{Harness, harness, owner_did, owner_identity},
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

/// The answers of this node about the opinions of its own deal.
#[tokio::test]
async fn own_opinion_state_shapes() {
    let h = harness().await;
    let deal = listed_deal_by(&h, Party::of(&owner_identity())).await;
    for author in [DealRole::QuoteAuthor, DealRole::Counterparty] {
        write(&h, "exchange.write-opinion", &opinion(&deal, author)).await;
    }
    let about = json!({ "agreement": deal.agreement, "home_exchange": deal.home_exchange });

    let read = rpc(&h, "exchange.read-opinion-state", about).await;
    assert_shape("exchange_read_opinion_state", &read);

    let asked = json!({ "agreements": [deal.agreement] });
    rpc(&h, "exchange.deal-watches", asked.clone()).await;
    let row = json!({
        "agreement": deal.agreement,
        "home_exchange": deal.home_exchange,
        "standing": { "state": "sealed", "other_wrote": true, "window_set_by": "cap" },
        "final_proof_wanted": true,
        "asked_at_secs": DealFixture::now(),
        "next_ask_at_secs": DealFixture::now(),
        "formed_at_secs": DealFixture::now(),
        "created_at_secs": DealFixture::now(),
    });
    let rows = [(deal.agreement.clone(), serde_json::to_vec(&row).unwrap())];
    seed_service_rows(&h, false, "exchange", "deal_watches", &rows).await;

    let watches = rpc(&h, "exchange.deal-watches", asked).await;
    assert_shape("exchange_deal_watches", &watches);
}
