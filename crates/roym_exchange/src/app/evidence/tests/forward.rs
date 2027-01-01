//! When an exchange asks its friends for evidence, what it gives them, and
//! what it does with their answers.

mod limits;
mod size;

use serde_json::{Value, json};
use syneroym_app_host::types::{
    invocation::CallerOrigin,
    proxy::{CallTarget, ProxyError},
};
use syneroym_roym_core::{
    clock,
    envelope::Request,
    exchange::OWN_PAGE_FORWARD_BYTES,
    method::exchange::{
        friends::PartOutcome,
        reputation::{EvidenceInput, EvidenceItem, EvidenceOutput, EvidencePart, EvidenceTotals},
    },
    reputation::records::Target,
    testing::{HostCallKind, TestHost},
};

use super::{
    super::{
        read,
        rows::{DealRecord, EvidenceRow, ROWS, TEXTS},
    },
    support::{Exchange, code, text_row},
};
use crate::app::{forward_search::delete_old_permits, invoke};

const SUBJECT: &str = "did:key:zSubject";
const BOB: &str = "did:key:zBob";
const CARA: &str = "did:key:zCara";
const CALLER: &str = "did:key:zCaller";

/// An exchange with these friends, asked by a person it verified.
fn exchange(friends: &[&str], max_hops: u8, caller: CallerOrigin) -> Exchange {
    let exchange = Exchange::new();
    let friends: Vec<Value> =
        friends.iter().map(|address| json!({ "address": address, "label": "" })).collect();
    exchange.set_settings(json!({ "friends": friends, "max_hops": max_hops }));
    exchange.host.set_caller_origin(caller);
    exchange
}

fn person(friends: &[&str]) -> Exchange {
    exchange(friends, 1, CallerOrigin::Verified(CALLER.to_string()))
}

/// Puts a record of `SUBJECT` with this text, first received `age` seconds ago.
fn seed_text(exchange: &Exchange, age: u64, text: String) {
    let received = clock::now_secs() - age;
    let record_id = format!("rec_{age:04}");
    let deal = DealRecord {
        deal_key: format!("{age:04}{:060}", 0),
        publisher_did: "did:key:zPublisher".to_string(),
        target: Target::Evidence,
    };
    let row = EvidenceRow {
        subject_did: SUBJECT.to_string(),
        publisher_did: deal.publisher_did.clone(),
        record_id: record_id.clone(),
        received_at_secs: received,
        first_received_at_secs: received,
        ..EvidenceRow::default()
    };
    exchange.host.set_storage_row(ROWS, &deal.row_id(received), &row);
    exchange.host.set_storage_row(TEXTS, &record_id, &text_row(text, deal.key()));
}

fn seed(exchange: &Exchange, age: u64, text_len: usize) {
    seed_text(exchange, age, "x".repeat(text_len));
}

fn friend_record(id: &str, envelope: String) -> EvidenceItem {
    EvidenceItem {
        record_id: id.to_string(),
        publisher_did: "did:key:zOther".to_string(),
        envelope: Some(envelope),
        received_at_secs: 1,
        first_received_at_secs: 1,
        not_received_changed_at_secs: None,
        removed_at_secs: None,
        response: None,
        withdrawal: None,
    }
}

fn answers(host: &TestHost, friend: &str, output: &EvidenceOutput) {
    let text = serde_json::to_string(output).unwrap();
    host.on_call(friend, "exchange.evidence", move |_| Ok(text.clone()));
}

fn one_record(friend: &str) -> EvidenceOutput {
    EvidenceOutput {
        records: vec![friend_record(&format!("rec_of_{friend}"), "{}".to_string())],
        totals: EvidenceTotals { records: 4, withdrawn: 1, with_not_received: 0 },
        ..EvidenceOutput::default()
    }
}

fn input(extra: Value) -> EvidenceInput {
    let mut value = json!({ "subject_did": SUBJECT, "hops": 1 });
    for (key, field) in extra.as_object().unwrap() {
        value[key] = field.clone();
    }
    serde_json::from_value(value).unwrap()
}

async fn ask(exchange: &Exchange, extra: Value) -> EvidenceOutput {
    read::evidence(&exchange.host, input(extra)).await.expect("an answer")
}

fn outcomes(answer: &EvidenceOutput) -> Vec<(&str, PartOutcome)> {
    answer.parts.iter().map(|part| (part.source.as_str(), part.outcome)).collect()
}

/// What this node sent: the friend, the params, the timeout and whether the
/// call may be tried again.
fn sent(host: &TestHost) -> Vec<(String, Value, u32, bool)> {
    let logged = host.call_log();
    let batches = logged.into_iter().filter(|call| matches!(call.kind, HostCallKind::Batch(_)));
    batches
        .flat_map(|batch| batch.calls)
        .map(|call| {
            let args: Vec<String> = serde_json::from_str(&call.params).unwrap();
            let request: Value = serde_json::from_str(&args[0]).unwrap();
            assert_eq!(request["method"], "exchange.evidence");
            let options = call.options.unwrap();
            let friend = match call.target {
                CallTarget::Service(friend) => friend,
                other => panic!("not a service call: {other:?}"),
            };
            let timeout_ms = options.timeout_ms.unwrap();
            (friend, request["params"].clone(), timeout_ms, options.idempotent)
        })
        .collect()
}

#[tokio::test]
async fn friends_get_a_smaller_read_and_their_answers_become_parts() {
    let exchange = person(&[BOB, CARA]);
    answers(&exchange.host, BOB, &one_record(BOB));
    exchange.host.on_call(CARA, "exchange.evidence", |_| Err(ProxyError::TimedOut));

    let answer = ask(&exchange, json!({ "limit": 7 })).await;

    assert_eq!(outcomes(&answer), [(BOB, PartOutcome::Ok), (CARA, PartOutcome::TimedOut)]);
    let bob = &answer.parts[0];
    assert_eq!(bob.records[0].record_id, format!("rec_of_{BOB}"));
    assert_eq!(bob.totals.map(|totals| totals.records), Some(4));
    let cara = serde_json::to_value(&answer.parts[1]).unwrap();
    assert!(cara.get("totals").is_none() && cara.get("opinion_totals").is_none(), "{cara}");
    assert_eq!(answer.totals.records, 0, "a friend's total is never added");

    let sent = sent(&exchange.host);
    assert_eq!(sent.len(), 2);
    for (_, params, timeout_ms, idempotent) in sent {
        assert_eq!(params["hops"], 0);
        assert_eq!(params["visited"], json!(["did:key:zExchange"]));
        assert_eq!(params["limit"], 7);
        assert_eq!(params["budget_ms"], timeout_ms);
        assert!(!idempotent);
    }
}

#[tokio::test]
async fn no_friend_is_asked_unless_every_condition_holds() {
    let person_origin = CallerOrigin::Verified(CALLER.to_string());
    let cases = [
        (person_origin.clone(), 1, json!({ "hops": null })),
        (person_origin.clone(), 1, json!({ "hops": 0 })),
        (person_origin.clone(), 1, json!({ "cursor": "a" })),
        (person_origin.clone(), 1, json!({ "opinions_cursor": "a" })),
        (CallerOrigin::Anonymous, 1, json!({})),
        (person_origin.clone(), 0, json!({})),
        (person_origin, 1, json!({ "visited": [BOB] })),
        (CallerOrigin::Verified(BOB.to_string()), 1, json!({})),
    ];
    for (caller, max_hops, extra) in cases {
        let exchange = exchange(&[BOB], max_hops, caller);
        answers(&exchange.host, BOB, &one_record(BOB));

        let answer = ask(&exchange, extra.clone()).await;

        assert!(sent(&exchange.host).is_empty(), "{extra}");
        assert!(answer.parts.is_empty(), "{extra}");
    }
}

#[tokio::test]
async fn with_no_time_left_every_friend_is_named_and_none_is_asked() {
    let exchange = person(&[BOB, CARA]);

    let answer = ask(&exchange, json!({ "budget_ms": 800 })).await;

    assert!(sent(&exchange.host).is_empty());
    let late = PartOutcome::TimedOut;
    assert_eq!(outcomes(&answer), [(BOB, late), (CARA, late)]);
}

#[tokio::test]
async fn a_part_of_too_much_is_unreadable() {
    let exchange = person(&[BOB, CARA]);
    let mut nested = one_record(BOB);
    nested.parts = vec![one_part()];
    answers(&exchange.host, BOB, &nested);
    let mut many = one_record(CARA);
    many.records = (0..51).map(|n| friend_record(&format!("rec_{n}"), "{}".to_string())).collect();
    answers(&exchange.host, CARA, &many);

    let answer = ask(&exchange, json!({})).await;

    let unreadable = PartOutcome::Unreadable;
    assert_eq!(outcomes(&answer), [(BOB, unreadable), (CARA, unreadable)]);
    assert!(answer.parts.iter().all(|part| part.records.is_empty() && part.totals.is_none()));
}

fn one_part() -> EvidencePart {
    EvidencePart {
        source: CARA.to_string(),
        outcome: PartOutcome::Ok,
        records: Vec::new(),
        totals: None,
        memberships: Vec::new(),
        memberships_left_out: Vec::new(),
        opinions: Vec::new(),
        opinion_totals: None,
        truncated: false,
    }
}

#[tokio::test]
async fn a_cursor_of_either_kind_with_a_visited_list_is_refused() {
    for field in ["cursor", "opinions_cursor"] {
        let exchange = person(&[BOB]);
        let extra = json!({ "visited": [CALLER], field: "a" });

        let refused = read::evidence(&exchange.host, input(extra)).await.unwrap_err();

        assert_eq!(code(&refused), "cursor-not-allowed", "{field}");
    }
}

#[tokio::test]
async fn a_read_passed_on_by_someone_else_is_small_and_counted_as_ordinary() {
    let exchange = person(&[BOB]);
    for age in 1..=4 {
        seed(&exchange, age, 40 * 1024);
    }

    let extra = json!({ "visited": ["did:key:zSomeoneElse"], "hops": 0 });
    let request = Request {
        method: "exchange.evidence".to_string(),
        params: serde_json::to_value(input(extra)).unwrap(),
    };
    let answer: EvidenceOutput =
        serde_json::from_value(invoke(&exchange.host, request).await.result.unwrap()).unwrap();

    assert_eq!(answer.records.len(), 2);
    assert!(answer.truncated && answer.next_cursor.is_none());
    assert_eq!(limits::counters(&exchange.host, "count:slot:"), 1);
}

#[tokio::test]
async fn the_own_page_before_friends_keeps_its_cap_from_the_second_record_on() {
    let small = person(&[BOB]);
    for age in 1..=10 {
        seed(&small, age, 100 * 1024);
    }
    let large = person(&[BOB]);
    seed(&large, 1, 400 * 1024);
    seed(&large, 2, 10);
    for exchange in [&small, &large] {
        answers(&exchange.host, BOB, &one_record(BOB));
    }

    let answer = ask(&small, json!({})).await;
    delete_old_permits(&large.host, u64::MAX).await.unwrap();
    let first_only = ask(&large, json!({})).await;

    let own = serde_json::to_vec(&answer.records).unwrap().len();
    assert!(own <= OWN_PAGE_FORWARD_BYTES, "{own}");
    assert!(answer.records.len() == 3 && answer.next_cursor.is_some());
    assert_eq!(first_only.records.len(), 1, "the first record goes in whatever its size");
    assert!(first_only.next_cursor.is_some());
}
