use serde_json::{Value, json};
use syneroym_app_host::types::{
    invocation::CallerOrigin,
    proxy::{CallTarget, ProxyError},
    signing::SigningIdentity,
};
use syneroym_identity::{Identity, substrate};
use syneroym_roym_core::{
    browse::{
        self, AreaMatch, BrowseOutput, BrowseResult, BrowseSort, Cursor, FRAME_BYTES,
        MAX_ANSWER_BYTES,
    },
    clock,
    exchange::{FORWARD_PER_CALLER_MINUTE, FRIEND_PART_BYTES, MAX_VISITED, OWN_PAGE_FORWARD_BYTES},
    membership::{ModerationAction, ModerationDecisionPayload, ModerationScope},
    method::exchange::{ExchangeSettings, SearchInput, friends::PartOutcome},
    store,
    testing::{HostCallKind, RecordedCall, TestHost},
};

use crate::app::{
    DECISIONS, PUBLICATIONS, SEARCH_INDEX, SETTINGS, SETTINGS_KEY, WIRE_SLOTS, forward_search,
    hide_ops::HideDecisionRow,
    publication_ops::PublicationRow,
    search_ops::{build_index_rows, search_index_key, tests::sample_payload},
    status_cache::tests::{signed_decision, signed_suspension},
};

const OWN: &str = "did:key:zOwnExchange";
const BOB: &str = "did:key:zBob";
const CARA: &str = "did:key:zCara";
const CALLER: &str = "did:key:zCaller";

async fn exchange(friends: &[&str], max_hops: u8, caller: CallerOrigin) -> TestHost {
    let host = TestHost::default();
    host.set_now(clock::now_secs());
    host.set_service_id(OWN);
    host.set_caller_origin(caller);
    let friends: Vec<Value> =
        friends.iter().map(|address| json!({ "address": address, "label": "" })).collect();
    let settings: ExchangeSettings = serde_json::from_value(json!({
        "name": "Guild",
        "rules": "r",
        "area": [],
        "categories": ["gardening"],
        "support_contact": "s@example.org",
        "dispute_path": "d",
        "retention_secs": 2_592_000,
        "publication_limits": { "window_secs": 86400, "max_per_window": 20 },
        "policy": { "mode": "open" },
        "friends": friends,
        "max_hops": max_hops,
    }))
    .unwrap();
    store::ensure_coll(&host, SETTINGS, &[]).await.unwrap();
    store::put_json(&host, SETTINGS, SETTINGS_KEY, &settings).await.unwrap();
    host
}

async fn person(friends: &[&str]) -> TestHost {
    exchange(friends, 1, CallerOrigin::Verified(CALLER.to_string())).await
}

fn hit(intent_id: &str, envelope: &str) -> BrowseResult {
    BrowseResult {
        intent_id: intent_id.to_string(),
        record_id: format!("rec_{intent_id}"),
        envelope: envelope.to_string(),
        issued_at_secs: 1,
        variant_ids: Vec::new(),
        area_match: AreaMatch::NotQueried,
        thumb: None,
        sources: Vec::new(),
    }
}

fn answers(host: &TestHost, friend: &str, results: Vec<BrowseResult>) {
    let output =
        BrowseOutput { results, next_cursor: Some("more".to_string()), ..Default::default() };
    let text = serde_json::to_string(&output).unwrap();
    host.on_call(friend, "exchange.search", move |_| Ok(text.clone()));
}

/// Puts one offering in this exchange's own index.
fn own_offering(host: &TestHost, intent_id: &str, envelope: &str, issued_at_secs: u64) {
    let mut payload = sample_payload();
    payload.intent_id = intent_id.to_string();
    let record_id = format!("rec_{intent_id}");
    let window = (0, (1u64 << 53) - 1, None);
    let publisher = "did:key:zPublisher";
    for row in build_index_rows(
        &payload,
        &record_id,
        publisher,
        issued_at_secs,
        issued_at_secs,
        None,
        window,
    ) {
        let key = search_index_key(&row.intent_id, row.area_index);
        host.set_storage_row(SEARCH_INDEX, &key, &row);
    }
    let row = PublicationRow {
        envelope: envelope.to_string(),
        record_id: record_id.clone(),
        intent_id: intent_id.to_string(),
        issuer: publisher.to_string(),
        published_by: publisher.to_string(),
        issued_at_secs,
        received_at_secs: issued_at_secs,
        shop_name: None,
        storefront_issued_at_secs: None,
    };
    host.set_storage_row(PUBLICATIONS, &record_id, &row);
}

fn input(extra: Value) -> SearchInput {
    let mut value = json!({ "query": {}, "hops": 1 });
    for (key, field) in extra.as_object().unwrap() {
        value[key] = field.clone();
    }
    serde_json::from_value(value).unwrap()
}

async fn search(host: &TestHost, extra: Value) -> BrowseOutput {
    forward_search::search(host, input(extra)).await.unwrap()
}

/// What this node sent in each batch: the friend, its input, and the call's
/// timeout and retry setting.
fn batches(host: &TestHost) -> Vec<Vec<(String, SearchInput, u32, bool)>> {
    host.call_log()
        .into_iter()
        .map(|logged| {
            assert_eq!(logged.kind, HostCallKind::Batch(logged.calls.len()));
            logged.calls.into_iter().map(sent).collect()
        })
        .collect()
}

fn sent(call: RecordedCall) -> (String, SearchInput, u32, bool) {
    let CallTarget::Service(friend) = call.target else { panic!("not a service call") };
    let args: Vec<String> = serde_json::from_str(&call.params).unwrap();
    let request: Value = serde_json::from_str(&args[0]).unwrap();
    assert_eq!(request["method"], "exchange.search");
    let options = call.options.unwrap();
    let input = serde_json::from_value(request["params"].clone()).unwrap();
    (friend, input, options.timeout_ms.unwrap(), options.idempotent)
}

fn parts(output: &BrowseOutput) -> Vec<(&str, PartOutcome)> {
    output.parts.iter().map(|part| (part.source.as_str(), part.outcome)).collect()
}

fn ids(output: &BrowseOutput) -> Vec<&str> {
    output.results.iter().map(|result| result.intent_id.as_str()).collect()
}

#[tokio::test]
async fn friends_get_one_batch_with_a_smaller_search() {
    let host = person(&[BOB, CARA]).await;
    answers(&host, BOB, Vec::new());
    answers(&host, CARA, Vec::new());
    let output =
        search(&host, json!({ "query": { "page": { "size": 50 }, "thumbnails": true } })).await;
    assert_eq!(parts(&output), vec![(BOB, PartOutcome::Ok), (CARA, PartOutcome::Ok)]);
    assert_eq!(output.parts[0].next_cursor.as_deref(), Some("more"));
    let batches = batches(&host);
    assert_eq!(batches.len(), 1);
    let friends: Vec<&str> = batches[0].iter().map(|call| call.0.as_str()).collect();
    assert_eq!(friends, vec![BOB, CARA]);
    for (_, onward, timeout_ms, idempotent) in &batches[0] {
        assert_eq!(onward.hops, Some(0));
        assert_eq!(onward.visited, vec![OWN.to_string()]);
        assert_eq!(onward.query.page.size, Some(10));
        assert!(!onward.query.thumbnails);
        assert_eq!(onward.budget_ms, Some(*timeout_ms));
        assert!(!idempotent);
    }
}

#[tokio::test]
async fn the_time_for_friends_is_cut_from_what_the_caller_gives() {
    for (extra, shortest, longest) in
        [(json!({ "budget_ms": 100_000 }), 1_000, 1_700), (json!({}), 500, 1_000)]
    {
        let host = person(&[BOB]).await;
        answers(&host, BOB, Vec::new());
        search(&host, extra.clone()).await;
        let timeout_ms = batches(&host)[0][0].2;
        assert!((shortest..=longest).contains(&timeout_ms), "{extra}: {timeout_ms}");
    }

    let host = person(&[BOB, CARA]).await;
    let output = search(&host, json!({ "budget_ms": 800 })).await;
    assert!(batches(&host).is_empty());
    assert_eq!(parts(&output), vec![(BOB, PartOutcome::TimedOut), (CARA, PartOutcome::TimedOut)]);
}

#[tokio::test]
async fn some_searches_ask_no_friend_and_still_name_them() {
    let cursor =
        Cursor { sort: BrowseSort::Newest, key: 1, intent_id: "int_a".to_string() }.to_text();
    let person_origin = CallerOrigin::Verified(CALLER.to_string());
    let cases = [
        (CallerOrigin::Anonymous, 1, json!({})),
        (person_origin.clone(), 1, json!({ "hops": 0 })),
        (person_origin.clone(), 1, json!({ "hops": null })),
        (person_origin.clone(), 1, json!({ "query": { "page": { "cursor": cursor } } })),
        (person_origin.clone(), 0, json!({})),
        (person_origin, 1, json!({ "visited": [BOB] })),
    ];
    for (caller, max_hops, extra) in cases {
        let host = exchange(&[BOB], max_hops, caller).await;
        let output = search(&host, extra.clone()).await;
        assert!(batches(&host).is_empty(), "{extra}");
        assert!(output.parts.is_empty(), "{extra}");
        assert_eq!(output.friends.len(), 1, "{extra}");
        assert_eq!(output.source.as_deref(), Some(OWN), "{extra}");
    }
}

#[tokio::test]
async fn a_slow_a_refusing_and_an_absent_friend_are_named_beside_the_others() {
    let [slow, refusing, busy, off] =
        ["did:key:zSlow", "did:key:zRefusing", "did:key:zBusy", "did:key:zOff"];
    let host = person(&[slow, refusing, busy, off]).await;
    host.on_call(slow, "exchange.search", |_| Err(ProxyError::TimedOut));
    let refusal = |message: &str| json!({ "error": { "code": -32602, "message": message } });
    let no_exchange = refusal("no-exchange").to_string();
    host.on_call(refusing, "exchange.search", move |_| Ok(no_exchange.clone()));
    let limited = refusal("rate-limited").to_string();
    host.on_call(busy, "exchange.search", move |_| Ok(limited.clone()));
    host.on_call(off, "exchange.search", |_| {
        Err(ProxyError::ServiceNotFound("did:key:zOff".to_string()))
    });
    let output = search(&host, json!({})).await;
    assert_eq!(
        parts(&output),
        vec![
            (slow, PartOutcome::TimedOut),
            (refusing, PartOutcome::Refused),
            (busy, PartOutcome::RateLimited),
            (off, PartOutcome::NotFound),
        ]
    );

    let host = person(&[BOB]).await;
    host.fail_call_all(ProxyError::TimedOut);
    let output = search(&host, json!({})).await;
    assert_eq!(parts(&output), vec![(BOB, PartOutcome::NotStarted)]);
}

#[tokio::test]
async fn a_part_that_is_too_large_or_too_long_is_unreadable() {
    let host = person(&[BOB, CARA]).await;
    let large = "x".repeat(FRIEND_PART_BYTES + FRAME_BYTES);
    answers(&host, BOB, vec![hit("int_large", &large)]);
    let many = (0..11).map(|n| hit(&format!("int_{n}"), "{}")).collect();
    answers(&host, CARA, many);
    let output = search(&host, json!({})).await;
    assert_eq!(
        parts(&output),
        vec![(BOB, PartOutcome::Unreadable), (CARA, PartOutcome::Unreadable)]
    );
    assert!(output.results.is_empty());
}

#[tokio::test]
async fn what_this_exchange_hides_is_left_out_of_a_friends_results_until_the_hide_is_lifted() {
    let host = person(&[BOB]).await;
    let key = Identity::from_bytes(&[9; 32]);
    let owner = substrate::derive_did_key(&key.public_key());
    host.set_signing_id(SigningIdentity {
        signing_did: "did:key:zSigning".to_string(),
        pubkey_hex: "00".to_string(),
        owner_did: Some(owner.clone()),
    });
    answers(&host, BOB, vec![hit("int_hidden", "{}"), hit("int_shown", "{}")]);
    let now = clock::now_secs();
    let scope = ModerationScope::Intent { intent_id: "int_hidden".to_string() };
    let envelope = signed_suspension(&key, &owner, "did:key:zMember", scope.clone(), None, now);
    let hide = HideDecisionRow {
        record_id: "rec_hide".to_string(),
        member_did: "did:key:zMember".to_string(),
        intent_id: "int_hidden".to_string(),
        about: String::new(),
        rule: "conduct".to_string(),
        reason: "test".to_string(),
        until_secs: None,
        issued_at_secs: now,
        envelope,
    };
    store::ensure_coll(&host, DECISIONS, &[]).await.unwrap();
    store::put_json(&host, DECISIONS, &hide.record_id, &hide).await.unwrap();
    assert_eq!(ids(&search(&host, json!({})).await), vec!["int_shown"]);

    let payload = ModerationDecisionPayload {
        action: ModerationAction::Lift,
        member_did: "did:key:zMember".to_string(),
        scope,
        rule: "conduct".to_string(),
        reason: "test".to_string(),
        until_secs: None,
    };
    let lift = HideDecisionRow {
        record_id: "rec_lift".to_string(),
        about: "rec_hide".to_string(),
        envelope: signed_decision(&key, &owner, &payload, now),
        ..hide
    };
    store::put_json(&host, DECISIONS, &lift.record_id, &lift).await.unwrap();
    forward_search::delete_old_permits(&host, u64::MAX).await.unwrap();
    assert_eq!(ids(&search(&host, json!({})).await), vec!["int_hidden", "int_shown"]);
}

#[tokio::test]
async fn a_failed_hide_read_leaves_out_friends_results_and_marks_their_parts() {
    let host = person(&[BOB]).await;
    own_offering(&host, "int_own", "{}", clock::now_secs());
    answers(&host, BOB, vec![hit("int_far", "{}")]);
    let hide = HideDecisionRow {
        record_id: "rec_hide".to_string(),
        member_did: "did:key:zMember".to_string(),
        intent_id: "int_far".to_string(),
        about: String::new(),
        rule: "conduct".to_string(),
        reason: "test".to_string(),
        until_secs: None,
        issued_at_secs: clock::now_secs(),
        envelope: "{}".to_string(),
    };
    store::ensure_coll(&host, DECISIONS, &[]).await.unwrap();
    store::put_json(&host, DECISIONS, &hide.record_id, &hide).await.unwrap();
    let output = search(&host, json!({})).await;
    assert_eq!(ids(&output), vec!["int_own"]);
    assert_eq!(parts(&output), vec![(BOB, PartOutcome::Unreadable)]);
}

#[tokio::test]
async fn a_full_visited_list_does_not_forward() {
    let host = person(&[BOB]).await;
    answers(&host, BOB, vec![hit("int_far", "{}")]);
    let visited: Vec<String> = (0..MAX_VISITED).map(|i| format!("did:key:zVisited{i}")).collect();
    let output = search(&host, json!({ "visited": visited })).await;
    assert!(batches(&host).is_empty());
    assert!(output.parts.is_empty());
    assert_eq!(output.friends.len(), 1);
}

#[tokio::test]
async fn a_second_search_in_one_time_step_has_its_own_results_and_no_friend() {
    let host = person(&[BOB]).await;
    own_offering(&host, "int_own", "{}", clock::now_secs());
    answers(&host, BOB, vec![hit("int_far", "{}")]);
    let first = search(&host, json!({})).await;
    assert_eq!(ids(&first), vec!["int_own", "int_far"]);
    assert_eq!(first.results[1].sources, vec![BOB.to_string()]);
    // The next step too, in case the clock passed into it.
    let _ = forward_search::take_forward_permit(&host, clock::now_secs() + 2).await;
    let second = search(&host, json!({})).await;
    assert_eq!(parts(&second), vec![(BOB, PartOutcome::RateLimited)]);
    assert_eq!(ids(&second), vec!["int_own"]);
    assert_eq!(batches(&host).len(), 1);
}

#[tokio::test]
async fn one_caller_asks_friends_at_most_ten_times_a_minute() {
    for caller in [CallerOrigin::Verified(CALLER.to_string()), CallerOrigin::Internal] {
        let host = exchange(&[BOB], 1, caller.clone()).await;
        answers(&host, BOB, Vec::new());
        let minute = clock::now_secs() / 60;
        for _ in 0..FORWARD_PER_CALLER_MINUTE {
            assert_eq!(parts(&search(&host, json!({})).await), vec![(BOB, PartOutcome::Ok)]);
            forward_search::delete_old_permits(&host, u64::MAX).await.unwrap();
        }
        let eleventh = search(&host, json!({})).await;
        if clock::now_secs() / 60 == minute {
            assert_eq!(parts(&eleventh), vec![(BOB, PartOutcome::RateLimited)], "{caller:?}");
        }
        let hourly = host.stored_rows(WIRE_SLOTS);
        assert!(!hourly.iter().any(|(id, _)| id.starts_with("count:slot:")), "{hourly:?}");
    }
}

#[tokio::test]
async fn a_caller_over_its_forward_limit_gets_its_full_own_page() {
    let host = person(&[BOB]).await;
    answers(&host, BOB, Vec::new());
    let now = clock::now_secs();
    for n in 0..9 {
        own_offering(&host, &format!("int_own_{n}"), &"x".repeat(40 * 1024), now - n);
    }
    for _ in 0..FORWARD_PER_CALLER_MINUTE {
        let output = search(&host, json!({})).await;
        assert!(output.next_cursor.is_some(), "the own page is cut while forwarding");
        forward_search::delete_old_permits(&host, u64::MAX).await.unwrap();
    }
    let over = search(&host, json!({})).await;
    assert_eq!(ids(&over).len(), 9);
    assert_eq!(over.next_cursor, None);
    assert_eq!(parts(&over), vec![(BOB, PartOutcome::RateLimited)]);
}

#[tokio::test]
async fn a_full_own_page_and_four_full_parts_fit_one_answer() {
    let friends = [BOB, CARA, "did:key:zDan", "did:key:zEve"];
    let host = person(&friends).await;
    let now = clock::now_secs();
    for n in 0..12 {
        own_offering(&host, &format!("int_own_{n}"), &"x".repeat(40 * 1024), now - n);
    }
    let envelope = "y".repeat(FRIEND_PART_BYTES / 2 - 2_048);
    for friend in friends {
        let results =
            (0..2).map(|n| hit(&format!("int_{n}_{friend}"), &envelope)).collect::<Vec<_>>();
        answers(&host, friend, results);
    }
    let output = search(&host, json!({ "query": { "page": { "size": 50 } } })).await;
    assert!(browse::serialized_len(&output) <= MAX_ANSWER_BYTES - FRAME_BYTES);
    let own: Vec<&BrowseResult> =
        output.results.iter().filter(|result| result.sources.is_empty()).collect();
    assert!(browse::serialized_len(&own) <= OWN_PAGE_FORWARD_BYTES);
    assert!(own.len() < 12 && output.next_cursor.is_some());
    assert_eq!(output.results.len() - own.len(), 8);
}

/// What a friend of this exchange gets: a search it already passed on.
async fn part(host: &TestHost, cursor: Option<&str>) -> BrowseOutput {
    search(host, json!({ "hops": 0, "visited": [BOB], "query": { "page": { "cursor": cursor } } }))
        .await
}

#[tokio::test]
async fn a_part_skips_a_result_that_is_too_large_and_has_no_facets() {
    let host = exchange(&[], 1, CallerOrigin::Verified(BOB.to_string())).await;
    let now = clock::now_secs();
    let large = "x".repeat(FRIEND_PART_BYTES);
    for (age, id, envelope) in
        [(0, "int_a", large.as_str()), (1, "int_b", "{}"), (2, "int_c", &large), (3, "int_d", "{}")]
    {
        own_offering(&host, id, envelope, now - age);
    }
    let output = part(&host, None).await;
    assert_eq!(ids(&output), vec!["int_b", "int_d"]);
    assert_eq!(output.next_cursor, None);
    assert_eq!(output.facets, Default::default());
    assert!(output.parts.is_empty());
}

#[tokio::test]
async fn a_parts_cursor_names_the_last_result_it_sent() {
    let host = exchange(&[], 1, CallerOrigin::Verified(BOB.to_string())).await;
    let now = clock::now_secs();
    let envelope = "x".repeat(40 * 1024);
    for (age, id) in ["int_a", "int_b", "int_c"].into_iter().enumerate() {
        own_offering(&host, id, &envelope, now - age as u64);
    }
    let first = part(&host, None).await;
    assert_eq!(ids(&first), vec!["int_a", "int_b"]);
    let cursor = first.next_cursor.expect("a third result is left");
    assert!(cursor.ends_with(".int_b"), "{cursor}");
    assert_eq!(ids(&part(&host, Some(&cursor)).await), vec!["int_c"]);
}
