//! An evidence read that asks friend exchanges: a friend that never answers,
//! and the largest answer with four full parts, checked by a guest that has
//! 70 % of the default instruction budget.

use std::time::{Duration, Instant};

use serde_json::{Value, json};
use syneroym_roym_core::{
    clock,
    deal::{CommitmentKind, transition::CommitmentState},
    exchange::FRIEND_PART_BYTES,
    method::exchange::reputation::EvidenceItem,
    services,
    testing::deal::{DealFixture, EvidenceOptions, Party, record_id_of},
    transaction::DealRole,
};

use super::{
    canned_friend,
    evidence_ceiling::INSTRUCTION_LIMIT,
    fixtures::{both_rpc, drive_exchange, ensure_synorg, env},
    helpers::{Harness, did_for_service, harness, harness_with_instruction_limit},
    read_evidence_ceiling::{seed_both_lists, trust_the_authority},
    slow_friend,
};

/// The time that the host gives one guest call.
const GUEST_CALL_LIMIT: Duration = Duration::from_secs(5);
const FRIENDS: u8 = 4;

fn read_of(exchange: &str, subject: &str) -> Value {
    let params = json!({ "exchange": exchange, "subject_did": subject, "hops": 1 });
    env("exchange.read-evidence", params)
}

/// The WASM build's answer, and how long it took.
async fn wasm_read(h: &Harness, envelope: &Value) -> (Value, Duration) {
    let started = Instant::now();
    let answer = h.local_invoke_wasm(services::EXCHANGE, envelope).await;
    (answer, started.elapsed())
}

#[tokio::test]
async fn an_exchange_that_never_answers_is_unreachable_and_no_internal_error() {
    let h = harness().await;
    ensure_synorg(&h).await;
    let read = read_of(&slow_friend::address(), "did:key:zSubject");

    let (wasm, took) = wasm_read(&h, &read).await;
    let native = h.local_invoke_native(services::EXCHANGE, &read).await;

    for answer in [&wasm, &native] {
        assert_eq!(answer["error"]["data"]["code"], "source-unreachable", "{answer}");
    }
    assert!(took < GUEST_CALL_LIMIT, "{took:?}");
}

/// Records about `subject` that the friend `home` holds, as many as its part
/// takes.
fn full_part(home: &str, subject: &Party) -> Value {
    let owed = [(DealRole::QuoteAuthor, CommitmentKind::Fulfilment)];
    let mut records: Vec<EvidenceItem> = Vec::new();
    let part = |records: &[EvidenceItem]| {
        let count = records.len();
        json!({
            "records": records,
            "totals": { "records": count, "withdrawn": 0, "with_not_received": 0 },
        })
    };
    loop {
        let author = Party::new();
        let deal = DealFixture::between(author.clone(), subject.clone(), home, &owed, 1);
        let report = deal.snapshot(1, &deal.all(CommitmentState::Claimed));
        let options = EvidenceOptions { records: vec![report], ..EvidenceOptions::default() };
        let envelope = deal.evidence(DealRole::QuoteAuthor, options);
        records.push(EvidenceItem {
            record_id: record_id_of(&envelope),
            publisher_did: author.did,
            envelope: Some(envelope),
            received_at_secs: clock::now_secs(),
            first_received_at_secs: clock::now_secs(),
            not_received_changed_at_secs: None,
            removed_at_secs: None,
            response: None,
            withdrawal: None,
        });
        // Room for the frame around the result.
        if part(&records).to_string().len() > FRIEND_PART_BYTES {
            records.pop();
            return part(&records);
        }
    }
}

async fn set_friends(h: &Harness, count: u8) {
    let (current, _) = both_rpc(h, "exchange.settings", json!({})).await;
    let mut settings = current["result"].clone();
    settings["friends"] = (0..count)
        .map(|n| json!({ "address": canned_friend::address(n), "label": "Friend" }))
        .collect();
    settings["max_hops"] = json!(1);
    let (w, n) = both_rpc(h, "exchange.set-settings", settings).await;
    assert!(w["result"].is_object() && n["result"].is_object(), "{w} {n}");
}

/// The states of the records of each part.
fn part_states(answer: &Value) -> Vec<Vec<String>> {
    let parts = answer["result"]["parts"].as_array().unwrap_or_else(|| panic!("{answer}"));
    parts
        .iter()
        .map(|part| {
            assert_eq!(part["outcome"], "ok", "{part}");
            let records = part["records"].as_array().unwrap();
            records.iter().map(|r| r["state"].as_str().unwrap().to_string()).collect()
        })
        .collect()
}

#[tokio::test]
async fn scenario_363_an_evidence_read_passed_on_to_a_friend_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    let subject = Party::new();
    let friend = canned_friend::address(0);
    canned_friend::answers(&friend, &full_part(&friend, &subject));
    set_friends(&h, 1).await;

    let read = json!({
        "exchange": did_for_service(services::EXCHANGE.name),
        "subject_did": subject.did,
        "hops": 1,
    });
    let (wasm, native) = both_rpc(&h, "exchange.read-evidence", read).await;

    assert_eq!(wasm, native);
    let part = &wasm["result"]["parts"][0];
    assert_eq!(part["source"], json!(friend), "{wasm}");
    assert_eq!(part["outcome"], "ok", "{wasm}");
    assert_eq!(part["records"][0]["state"], "checked", "{wasm}");
}

#[tokio::test]
async fn the_largest_page_with_four_full_parts_is_checked_within_the_limits() {
    let h = harness_with_instruction_limit(INSTRUCTION_LIMIT).await;
    let subject = Party::new();
    seed_both_lists(&h, &subject).await;
    drive_exchange(&h).await;
    trust_the_authority(&h).await;
    set_friends(&h, FRIENDS).await;
    for n in 0..FRIENDS {
        let address = canned_friend::address(n);
        canned_friend::answers(&address, &full_part(&address, &subject));
    }
    let home = did_for_service(services::EXCHANGE.name);
    let read = read_of(&home, &subject.did);

    let (wasm, took) = wasm_read(&h, &read).await;
    let native = h.local_invoke_native(services::EXCHANGE, &read).await;

    let size = serde_json::to_vec(&wasm).unwrap().len();
    println!("the check of {size} bytes took {} ms", took.as_millis());
    assert_eq!(part_states(&wasm), part_states(&native), "read parity");
    let states = part_states(&wasm);
    assert_eq!(states.len(), usize::from(FRIENDS));
    let all: Vec<&str> = states.iter().flatten().map(String::as_str).collect();
    let checked = all.iter().filter(|state| **state == "checked").count();
    println!("{checked} of {} records of friends were checked", all.len());
    assert!(checked > 0, "{all:?}");
    assert_eq!(wasm["result"]["records"][0]["state"], "checked", "{wasm}");
    assert!(size < 1 << 20, "{size}");
    assert!(took < GUEST_CALL_LIMIT, "{took:?}");
}
