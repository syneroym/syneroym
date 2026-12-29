//! Scenarios 352 to 356: the opinions of a deal, at its home exchange and on
//! the node of a party, on both builds.

use serde_json::{Value, json};
use syneroym_roym_core::{
    deal::transition::CommitmentState,
    reputation::records::WithdrawalLabel,
    services,
    testing::deal::{DealFixture, OpinionOptions, Party, ResponseOptions, record_id_of},
    transaction::DealRole,
};

use super::{
    evidence::{asked, comparable, taken},
    evidence_fixtures::{
        hold_deal_with_no_exchange, hold_formed_deal, listed_deal, listed_deal_by,
        seed_published_opinion, write,
    },
    fixtures::{both_rpc, drive_exchange, enrol_signing},
    fixtures_status::seed_service_rows,
    helpers::{Harness, did_for_service, harness, owner_did, owner_identity},
};

const AUTHOR: DealRole = DealRole::QuoteAuthor;
const OTHER: DealRole = DealRole::Counterparty;

/// An opinion that shows the report that the work ended.
fn opinion(deal: &DealFixture, author: DealRole, rating: u8, old: Option<&str>) -> String {
    let records = vec![deal.snapshot(2, &deal.all(CommitmentState::Fulfilled))];
    let supersedes = old.map(record_id_of);
    deal.opinion(
        author,
        OpinionOptions { rating: Some(rating), records, supersedes, ..OpinionOptions::default() },
    )
}

/// What the party in `asker` is told, asked by the node of the harness.
async fn state(h: &Harness, deal: &DealFixture, asker: DealRole) -> Value {
    let request = deal.state_request(asker, &owner_did(), DealFixture::now());
    asked(h, "exchange.opinion-state", json!({ "request": request })).await
}

#[tokio::test]
async fn scenario_352_an_opinion_is_written_and_stays_sealed_parity() {
    let h = harness().await;
    let deal = listed_deal(&h).await;
    let mine = opinion(&deal, AUTHOR, 0, None);

    taken(&h, "exchange.write-opinion", &mine).await;
    taken(&h, "exchange.write-opinion", &mine).await;

    let theirs = state(&h, &deal, OTHER).await;
    assert_eq!(theirs["state"], "sealed", "{theirs}");
    assert_eq!(theirs["other_wrote"], true, "{theirs}");
    assert!(theirs["theirs"].is_null(), "{theirs}");
    let own = state(&h, &deal, AUTHOR).await;
    assert_ne!(own["other_wrote"], true, "{own}");
    assert!(own["mine"].is_null(), "opinions come from the reveal on: {own}");

    let about = json!({ "subject_did": deal.counterparty.did });
    let public = asked(&h, "exchange.evidence", about).await;
    assert_eq!(public["opinions"], json!([]), "{public}");
    assert_eq!(public["opinion_totals"]["opinions"], 0, "{public}");
}

#[tokio::test]
async fn scenario_353_opinions_are_revised_answered_and_taken_back_parity() {
    let h = harness().await;
    let deal = listed_deal(&h).await;
    let first = opinion(&deal, AUTHOR, 1, None);
    taken(&h, "exchange.write-opinion", &first).await;
    taken(&h, "exchange.write-opinion", &opinion(&deal, OTHER, 2, None)).await;

    let revised = opinion(&deal, AUTHOR, 2, Some(&first));
    taken(&h, "exchange.write-opinion", &revised).await;
    let answer = deal.opinion_response(OTHER, ResponseOptions::default());
    taken(&h, "exchange.respond", &answer).await;
    let end = deal.snapshot(2, &deal.all(CommitmentState::Fulfilled));
    taken(&h, "exchange.report-final", &deal.final_proof(OTHER, end)).await;

    let seen = state(&h, &deal, OTHER).await;
    let item = &seen["theirs"];
    assert_eq!(item["envelope"], revised, "{seen}");
    assert_eq!(item["first"]["envelope"], first, "{seen}");
    assert_eq!(item["response"]["envelope"], answer, "{seen}");

    let back = deal.opinion_withdrawal(AUTHOR, WithdrawalLabel::ComplaintWithdrawn);
    let (w, n) = write(&h, "exchange.withdraw", &back).await;
    assert_eq!(comparable(&w), comparable(&n), "withdraw parity");
    let seen = state(&h, &deal, OTHER).await;
    assert_eq!(seen["theirs"]["withdrawal"]["envelope"], back, "{seen}");
}

#[tokio::test]
async fn scenario_354_published_opinions_are_read_counted_and_named_parity() {
    let h = harness().await;
    let deal = listed_deal(&h).await;
    let about = json!({ "subject_did": deal.counterparty.did });
    // The first read makes the collections that the rows go into.
    asked(&h, "exchange.evidence", about.clone()).await;
    let mine = opinion(&deal, AUTHOR, 2, None);
    seed_published_opinion(&h, &deal, &mine).await;

    let public = asked(&h, "exchange.evidence", about).await;
    assert_eq!(public["opinions"][0]["envelope"], mine, "{public}");
    assert_eq!(public["opinion_totals"]["opinions"], 1, "{public}");
    assert_eq!(public["opinion_totals"]["rated_2"], 1, "{public}");

    let dids = json!({ "dids": [deal.counterparty.did] });
    let sets = asked(&h, "exchange.counterparty-sets", dids).await;
    assert_eq!(sets["sets"][0]["counterparties"], json!([deal.author.did]), "{sets}");

    let signers = json!({ "signer_dids": [deal.author.did] });
    let (w, n) = both_rpc(&h, "exchange.remove-signer", signers).await;
    assert_eq!(comparable(&w), comparable(&n), "remove-signer parity");
}

#[tokio::test]
async fn scenario_355_the_owner_writes_and_keeps_opinions_parity() {
    let h = harness().await;
    listed_deal(&h).await;
    enrol_signing(&h, "transaction").await;
    let sent = hold_formed_deal(&h, DealRole::Counterparty).await;

    let params =
        json!({ "agreement": sent, "rating": 2, "text": { "lang": "en", "text": "On time." } });
    let (w, n) = both_rpc(&h, "transaction.write-opinion", params).await;
    for answer in [&w, &n] {
        assert_eq!(answer["result"]["state"], "waiting", "{answer}");
    }
    let (w, n) = both_rpc(&h, "transaction.outcome", json!({ "agreement": sent })).await;
    for answer in [&w, &n] {
        assert_eq!(answer["result"]["records"][0]["kind"], "opinion", "{answer}");
        assert_eq!(answer["result"]["opinion"]["words"]["rating"], 2, "{answer}");
    }

    let kept = hold_deal_with_no_exchange(&h, DealRole::Counterparty).await;
    let params = json!({ "agreement": kept, "text": { "lang": "en", "text": "Kept here." } });
    let (w, n) = both_rpc(&h, "transaction.write-opinion", params).await;
    for answer in [&w, &n] {
        assert_eq!(answer["result"]["state"], "kept", "{answer}");
    }
    let about = json!({ "agreement": kept });
    let (w, n) = both_rpc(&h, "transaction.outcome", about.clone()).await;
    assert_eq!(comparable(&w), comparable(&n), "kept opinion parity");
    assert_eq!(w["result"]["home_exchange"], Value::Null, "{w}");
    let (w, n) = both_rpc(&h, "transaction.delete-opinion", about).await;
    assert_eq!(comparable(&w), comparable(&n), "delete parity");
    assert!(w["result"].is_object(), "{w}");
}

#[tokio::test]
async fn scenario_356_a_due_watch_is_asked_about_and_wants_a_final_proof_parity() {
    let h = harness().await;
    let deal = listed_deal_by(&h, Party::of(&owner_identity())).await;
    // With no report that the work ended, the owner's time to write has no end.
    let theirs = deal.opinion(OTHER, OpinionOptions::default());
    taken(&h, "exchange.write-opinion", &theirs).await;
    let asked_for = json!({ "agreements": [deal.agreement] });
    // The first read makes the collection that the row goes into.
    both_rpc(&h, "exchange.deal-watches", asked_for.clone()).await;
    let now = DealFixture::now();
    let row = json!({
        "agreement": deal.agreement,
        "home_exchange": did_for_service(services::EXCHANGE.name),
        "final_proof_wanted": false,
        "next_ask_at_secs": now - 60,
        "formed_at_secs": now,
        "created_at_secs": now,
    });
    let rows = [(deal.agreement.clone(), serde_json::to_vec(&row).unwrap())];
    for wasm in [true, false] {
        seed_service_rows(&h, wasm, "exchange", "deal_watches", &rows).await;
    }

    drive_exchange(&h).await;

    let (w, n) = both_rpc(&h, "exchange.deal-watches", asked_for).await;
    assert_eq!(comparable(&w), comparable(&n), "watch parity");
    let watch = &w["result"]["watches"][0];
    assert_eq!(watch["final_proof_wanted"], true, "{w}");
    assert_eq!(watch["standing"]["other_wrote"], true, "{w}");
}
