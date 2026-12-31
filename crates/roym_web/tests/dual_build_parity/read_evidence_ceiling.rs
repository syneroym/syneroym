//! The largest pages of evidence and opinions, read and checked by a guest
//! that has 70 % of the default instruction budget.

use serde_json::{Value, json};
use syneroym_roym_core::{
    deal::{ExtensionRef, transition::CommitmentState},
    reputation::records::{MAX_REPUTATION_TEXT_BYTES, WithdrawalLabel},
    services,
    testing::deal::{DealFixture, OpinionOptions, Party, ResponseOptions},
    transaction::DealRole,
};

use super::{
    evidence_ceiling::{
        DEALS, INSTRUCTION_LIMIT, full_deal_with, full_records, member, members_exchange,
        records_of,
    },
    evidence_fixtures::{seed_published_opinions, write},
    fixtures::{both_rpc, drive_exchange},
    helpers::{Harness, did_for_service, harness_with_instruction_limit},
};

/// More opinions than one page holds.
const OPINIONS: u32 = 21;

/// The states of the records of one answer, in the order of the page.
fn states(answer: &Value) -> Vec<String> {
    let records = answer["result"]["records"].as_array().unwrap_or_else(|| panic!("{answer}"));
    records.iter().map(|r| r["state"].as_str().unwrap().to_string()).collect()
}

#[tokio::test]
async fn the_largest_evidence_page_is_checked_within_the_instruction_limit() {
    let h = harness_with_instruction_limit(INSTRUCTION_LIMIT).await;
    let subject = Party::new();
    members_exchange(&h, &subject).await;
    for sequence in 1..=DEALS {
        let publisher = Party::new();
        member(&h, &publisher).await;
        for (method, envelope) in full_records(publisher, subject.clone(), sequence) {
            let (w, n) = write(&h, method, &envelope).await;
            assert!(w["result"]["receipt"].is_string(), "{method} wasm: {w}");
            assert!(n["result"]["receipt"].is_string(), "{method} native: {n}");
        }
    }
    let (w, n) = read_all_checked(&h, &subject).await;

    assert_eq!(states(&w), states(&n), "read parity");
    let checked = states(&w).iter().filter(|state| *state == "checked").count();
    assert!(checked > 1, "{:?}", states(&w));
    for answer in [&w, &n] {
        let first = &answer["result"]["records"][0];
        for part in [first, &first["response"], &first["withdrawal"]] {
            assert_eq!(part["state"], "checked", "{}", first["code"]);
        }
        assert_eq!(first["membership"]["kind"], "verdict", "{}", first["membership"]);
        let size = serde_json::to_vec(answer).unwrap().len();
        assert!(size < 1 << 20, "{size}");
    }
}

/// Drives the exchange and reads the page about `subject` on both builds, as a
/// reader that trusts the authority.
async fn read_all_checked(h: &Harness, subject: &Party) -> (Value, Value) {
    drive_exchange(h).await;
    trust_the_authority(h).await;

    let home = did_for_service(services::EXCHANGE.name);
    let asked = json!({ "exchange": home, "subject_did": subject.did });
    both_rpc(h, "exchange.read-evidence", asked).await
}

/// Makes the reader trust the exchange's authority, so that each publisher's
/// membership is checked too. Gives the authority's DID.
pub(super) async fn trust_the_authority(h: &Harness) -> String {
    let (info, _) = both_rpc(h, "membership.info", json!({})).await;
    let trust = json!({
        "address": info["result"]["address"],
        "issuer_did": info["result"]["issuer_did"],
    });
    let (w, n) = both_rpc(h, "trust.add", trust).await;
    assert!(w["result"].is_object() && n["result"].is_object(), "{w} {n}");
    info["result"]["issuer_did"].as_str().expect("an issuer").to_string()
}

/// A full deal whose first commitment takes a work step, which a reader has to
/// verify the deal a second time for.
fn deal_with_step(publisher: Party, subject: Party, sequence: u32) -> DealFixture {
    full_deal_with(publisher, subject, sequence, |terms| {
        terms.commitments[0].extension =
            Some(ExtensionRef { id: "future".to_string(), version: 1 });
    })
}

/// An opinion with the longest text, the report of the most commitments and a
/// work step.
fn full_opinion(deal: &DealFixture) -> String {
    let records = vec![deal.snapshot(40, &deal.all(CommitmentState::Failed))];
    let text = "a".repeat(MAX_REPUTATION_TEXT_BYTES);
    let step = Some(deal.step(0));
    let options =
        OpinionOptions { rating: Some(2), text, records, step, ..OpinionOptions::default() };
    deal.opinion(DealRole::QuoteAuthor, options)
}

/// The answer to an opinion and its withdrawal.
fn added_to(deal: &DealFixture) -> [(&'static str, String); 2] {
    let options = ResponseOptions::default();
    let response = deal.opinion_response(DealRole::Counterparty, options);
    let back = deal.opinion_withdrawal(DealRole::QuoteAuthor, WithdrawalLabel::Forgiven);
    [("exchange.respond", response), ("exchange.withdraw", back)]
}

/// An exchange that holds more of the largest records and opinions about
/// `subject` than one answer takes.
pub(super) async fn seed_both_lists(h: &Harness, subject: &Party) {
    members_exchange(h, subject).await;
    let mut deals = Vec::new();
    for sequence in 1..=OPINIONS {
        let publisher = Party::new();
        member(h, &publisher).await;
        deals.push(deal_with_step(publisher, subject.clone(), sequence));
    }
    // The first read makes the collections that the opinions go into.
    both_rpc(h, "exchange.evidence", json!({ "subject_did": subject.did })).await;
    let opinions: Vec<_> = deals.iter().map(|deal| (deal, full_opinion(deal))).collect();
    seed_published_opinions(h, &opinions).await;
    // As many deals have an evidence record too, with all that can be added to
    // both.
    for deal in deals.iter().take(DEALS as usize) {
        for (method, envelope) in records_of(deal).into_iter().chain(added_to(deal)) {
            let (w, n) = write(h, method, &envelope).await;
            assert!(w["result"]["receipt"].is_string(), "{method} wasm: {w}");
            assert!(n["result"]["receipt"].is_string(), "{method} native: {n}");
        }
    }
}

#[tokio::test]
async fn the_largest_page_with_both_lists_is_checked_within_the_instruction_limit() {
    let h = harness_with_instruction_limit(INSTRUCTION_LIMIT).await;
    let subject = Party::new();
    seed_both_lists(&h, &subject).await;

    let (w, n) = read_all_checked(&h, &subject).await;

    for list in ["records", "opinions"] {
        let states = |answer: &Value| -> Vec<Value> {
            let items = answer["result"][list].as_array().unwrap_or_else(|| panic!("{answer}"));
            items.iter().map(|item| item["state"].clone()).collect()
        };
        assert_eq!(states(&w), states(&n), "{list} parity");
        assert_eq!(states(&w).first(), Some(&json!("checked")), "{list}: {:?}", states(&w));
    }
    for answer in [&w, &n] {
        assert!(answer["result"]["next_opinions_cursor"].is_string(), "the page is full");
        let size = serde_json::to_vec(answer).unwrap().len();
        assert!(size < 1 << 20, "{size}");
    }
}
