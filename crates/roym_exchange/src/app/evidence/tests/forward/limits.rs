//! How often a passed-on read is taken, and how often one caller asks friends.

use serde_json::{Value, json};
use syneroym_app_host::types::invocation::CallerOrigin;
use syneroym_roym_core::{
    clock,
    envelope::Request,
    exchange::{FORWARD_GAP_SECS, FORWARD_PER_CALLER_MINUTE, FORWARDED_PER_MINUTE},
    method::exchange::friends::PartOutcome,
    testing::TestHost,
};

use super::{BOB, CALLER, answers, ask, exchange, one_record, outcomes, person, seed};
use crate::app::{WIRE_SLOTS, forward_search::delete_old_permits, invoke};

pub(super) fn counters(host: &TestHost, prefix: &str) -> usize {
    host.stored_rows(WIRE_SLOTS).iter().filter(|(id, _)| id.starts_with(prefix)).count()
}

fn call(method: &str, extra: Value) -> Request {
    let mut params = json!({ "subject_did": "did:key:zSubject" });
    if method == "exchange.search" {
        params = json!({ "query": {} });
    }
    for (key, value) in extra.as_object().unwrap() {
        params[key] = value.clone();
    }
    Request { method: method.to_string(), params }
}

#[tokio::test]
async fn a_passed_on_read_is_limited_by_the_minute_and_apart_from_searches() {
    let exchange = exchange(&[], 1, CallerOrigin::Verified(BOB.to_string()));
    let passed_on = |method: &str| call(method, json!({ "visited": [BOB], "hops": 0 }));
    let minute = clock::now_secs() / 60;
    for _ in 0..FORWARDED_PER_MINUTE {
        let resp = invoke(&exchange.host, passed_on("exchange.evidence")).await;
        assert!(resp.error.is_none(), "{resp:?}");
    }

    let refused = invoke(&exchange.host, passed_on("exchange.evidence")).await;
    let search = invoke(&exchange.host, passed_on("exchange.search")).await;

    if clock::now_secs() / 60 == minute {
        assert_eq!(refused.error.expect("the 61st").message, "rate-limited");
        assert_eq!(counters(&exchange.host, "count:min:fwd-ev:"), 1);
    }
    assert!(search.error.is_none(), "{search:?}");
    assert_eq!(counters(&exchange.host, "count:slot:"), 0);
}

#[tokio::test]
async fn a_read_that_only_looks_passed_on_is_counted_as_an_ordinary_one() {
    for extra in [
        json!({}),
        json!({ "visited": ["did:key:zSomeoneElse"] }),
        json!({ "visited": [BOB], "hops": 1 }),
    ] {
        let exchange = exchange(&[], 1, CallerOrigin::Verified(BOB.to_string()));

        let _ = invoke(&exchange.host, call("exchange.evidence", extra.clone())).await;

        assert_eq!(counters(&exchange.host, "count:slot:"), 1, "{extra}");
        assert_eq!(counters(&exchange.host, "count:min:"), 0, "{extra}");
    }
}

#[tokio::test]
async fn one_caller_asks_friends_at_most_ten_times_a_minute_and_keeps_its_own_page() {
    let exchange = person(&[BOB]);
    answers(&exchange.host, BOB, &one_record(BOB));
    for age in 1..=8 {
        seed(&exchange, age, 90 * 1024);
    }
    let minute = clock::now_secs() / 60;
    for _ in 0..FORWARD_PER_CALLER_MINUTE {
        let answer = ask(&exchange, json!({})).await;
        assert_eq!(outcomes(&answer), [(BOB, PartOutcome::Ok)]);
        assert_eq!(answer.records.len(), 3, "the page is cut while friends are asked");
        delete_old_permits(&exchange.host, u64::MAX).await.unwrap();
    }

    let over = ask(&exchange, json!({})).await;

    if clock::now_secs() / 60 == minute {
        assert_eq!(outcomes(&over), [(BOB, PartOutcome::RateLimited)]);
        assert_eq!(over.records.len(), 8);
    }
    assert_eq!(counters(&exchange.host, "count:min:out-ev:"), 1);
    assert_eq!(counters(&exchange.host, "count:min:out:"), 0, "{CALLER}");
}

/// Makes one read that asks friends, and tells whether the friend got no call
/// because of a limit.
async fn is_held_back(host: &TestHost, method: &str) -> bool {
    let answer = invoke(host, call(method, json!({ "hops": 1 }))).await;
    let result = answer.result.expect("an answer");
    result["parts"][0]["outcome"] == json!(PartOutcome::RateLimited)
}

#[tokio::test]
async fn a_search_and_an_evidence_read_share_the_one_start_of_a_step() {
    let step = || clock::now_secs() / FORWARD_GAP_SECS;
    for (first, second) in
        [("exchange.search", "exchange.evidence"), ("exchange.evidence", "exchange.search")]
    {
        // Again when a step ended between the two reads.
        loop {
            let exchange = person(&[BOB]);
            answers(&exchange.host, BOB, &one_record(BOB));
            exchange.host.on_call(BOB, "exchange.search", |_| Ok("{}".to_string()));
            let started = step();
            let first_held_back = is_held_back(&exchange.host, first).await;
            let second_held_back = is_held_back(&exchange.host, second).await;
            if step() == started {
                assert!(!first_held_back, "{first} takes the start");
                assert!(second_held_back, "{second} comes after {first}");
                break;
            }
        }
    }
}
