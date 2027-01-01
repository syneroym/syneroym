//! Tests for a search that one exchange passes on to its friend exchanges:
//! the same answer on both builds, and what a burst of searches does to the
//! node while its friends are slow.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use syneroym_roym_core::{clock, exchange::FORWARD_GAP_SECS, services};
use syneroym_rpc::JsonRpcRequest;
use syneroym_sandbox_wasm::AppSandboxEngine;
use tokio::{task::JoinSet, time};

use super::{fixtures::*, fixtures_status::*, helpers::*, slow_friend};

/// Writes this exchange's settings again, now with these friends.
async fn set_friends(h: &Harness, friends: Value) {
    let (current, _) = both_rpc(h, "exchange.settings", json!({})).await;
    let mut settings = current["result"].clone();
    settings["friends"] = friends;
    let (w, n) = both_rpc(h, "exchange.set-settings", settings).await;
    assert!(w["result"].is_object(), "set-settings wasm: {w}");
    assert!(n["result"].is_object(), "set-settings native: {n}");
}

#[tokio::test]
async fn scenario_342_a_search_passed_on_to_a_friend_matches_the_native_and_wasm_builds() {
    let h = harness().await;
    ensure_synorg(&h).await;
    ensure_dir2_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    let friend = did_for_service("exchange2");
    set_friends(&h, json!([{ "address": friend, "label": "Second exchange" }])).await;
    publish_offering_to_primary(&h, "near-hedge", "Hedge trimming here").await;
    publish_offering_to_dir2(&h, "far-hedge", "Hedge trimming there").await;
    both_rpc(&h, "exchange.add-source", json!({ "did": "did:key:hForeignWire" })).await;

    let (mut wasm, mut native) = both_rpc(&h, "exchange.find", json!({})).await;
    wasm["result"]["run_id"] = json!("stripped_run_id");
    native["result"]["run_id"] = json!("stripped_run_id");
    assert_eq!(stripped(&wasm), stripped(&native));

    let outcome = &wasm["result"]["outcomes"][0];
    assert_eq!(outcome["error"], Value::Null, "{wasm}");
    assert_eq!(outcome["friends"][0]["address"], json!(friend), "{wasm}");
    assert_eq!(outcome["parts"][0]["source"], json!(friend), "{wasm}");
    assert_eq!(outcome["parts"][0]["outcome"], "ok", "{wasm}");
    assert_eq!(outcome["parts"][0]["verified"], 1, "{wasm}");

    let hits = wasm["result"]["hits"].as_array().unwrap();
    assert_eq!(hits.len(), 2, "{wasm}");
    let found: Vec<(&str, &Value, &Value)> = hits
        .iter()
        .map(|hit| {
            let source = &hit["sources"][0];
            (hit["title"].as_str().unwrap(), &source["source"], &source["via"])
        })
        .collect();
    let asked = json!("did:key:hForeignWire");
    assert!(found.contains(&("Hedge trimming here", &asked, &Value::Null)), "{wasm}");
    assert!(found.contains(&("Hedge trimming there", &json!(friend), &asked)), "{wasm}");
}

/// The words of the engine when a service already runs as many instances as
/// it may. A caller then tries again.
const ALL_INSTANCES_BUSY: &str = "concurrent limit";

/// How long every caller of a burst makes the same kind of call. It covers two
/// steps of the forwarding permit, so each kind gets a step in which the other
/// kind does not compete.
const KIND_BLOCK_SECS: u64 = 4;

/// How long a burst lasts: at least the first time, and longer only until a
/// call of each kind was passed on, but never past the second time.
#[derive(Clone, Copy)]
struct Burst {
    shortest: Instant,
    longest: Instant,
}

impl Burst {
    fn starting_now() -> Self {
        let now = Instant::now();
        Self { shortest: now + Duration::from_secs(5), longest: now + Duration::from_secs(20) }
    }

    fn goes_on(self) -> bool {
        let now = Instant::now();
        let evidence = slow_friend::held_evidence();
        let both = evidence > 0 && slow_friend::held_in_all() > evidence;
        now < self.longest && (now < self.shortest || !both)
    }
}

/// Searches or reads evidence, again and again, until the burst is over. The
/// caller has a new name in each step of the forwarding permit, because one
/// name may pass on only a few calls a minute.
async fn call_in_a_burst(
    engine: Arc<AppSandboxEngine>,
    number: usize,
    calls: [Value; 2],
    burst: Burst,
) {
    let [search, read] = calls.map(|call| JsonRpcRequest {
        jsonrpc: "2.0".to_string(),
        method: "invoke".to_string(),
        params: json!([call.to_string()]),
        id: None,
        idempotency_key: None,
    });
    let exchange = did_for_service("exchange");
    while burst.goes_on() {
        let now = clock::now_secs();
        let request = if (now / KIND_BLOCK_SECS).is_multiple_of(2) { &search } else { &read };
        let caller_did = format!("did:key:zBurstCaller{number}-{}", now / FORWARD_GAP_SECS);
        let answer = engine
            .execute_wasm_json_from_wire(
                &exchange,
                services::EXCHANGE.interface,
                request,
                Some(custom_caller(&caller_did)),
            )
            .await;
        if let Err(error) = answer {
            assert!(error.to_string().contains(ALL_INSTANCES_BUSY), "a call failed: {error}");
        }
        time::sleep(Duration::from_millis(50)).await;
    }
}

/// Runs the drive as soon as an instance is free for it.
async fn drive_when_free(h: &Harness) -> Value {
    for _ in 0..100 {
        let (drive, _) =
            h.local_invoke(services::EXCHANGE, &env("exchange.drive", json!({}))).await;
        if !drive.to_string().contains(ALL_INSTANCES_BUSY) {
            return drive;
        }
        time::sleep(Duration::from_millis(20)).await;
    }
    panic!("no instance became free for the drive");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_burst_of_searches_and_reads_waits_for_a_slow_friend_in_at_most_two_batches() {
    let h = harness().await;
    let authority = FixtureAuthority::new("forward-burst");
    let now = clock::now_secs();
    let member = "did:key:zBurstMember".to_string();
    authority.set_members(vec![valid_member_row(&authority, &member, now - 200, now - 100)]);
    let mut settings = settings_body(policy_of("members", &[&authority]));
    settings["friends"] = json!([{ "address": slow_friend::address(), "label": "Slow" }]);
    let (w, _) = both_rpc(&h, "exchange.set-settings", settings).await;
    assert!(w["result"].is_object(), "set-settings: {w}");

    let search = env("exchange.search", json!({ "query": {}, "hops": 1 }));
    let read = env("exchange.evidence", json!({ "subject_did": member, "hops": 1 }));
    let burst = Burst::starting_now();
    let mut callers = JoinSet::new();
    for number in 0..20 {
        let calls = [search.clone(), read.clone()];
        callers.spawn(call_in_a_burst(h.wasm.engine.clone(), number, calls, burst));
    }
    time::sleep(Duration::from_millis(2_500)).await;
    let drive = drive_when_free(&h).await;
    while let Some(caller) = callers.join_next().await {
        caller.unwrap();
    }

    assert!(drive["result"].is_object(), "exchange.drive: {drive}");
    let rows = service_row_count(&h, true, "exchange", "status_cache").await;
    assert_eq!(rows, 1, "the drive read its remote authority");
    let evidence = slow_friend::held_evidence();
    assert!(evidence > 0, "an evidence read was passed on");
    assert!(slow_friend::held_in_all() > evidence, "a search was passed on");
    let most = slow_friend::held_at_once();
    assert!(most <= 2, "{most} batches waited at once");
}

#[tokio::test]
async fn a_refused_call_of_a_friend_method_reaches_the_sender_as_a_failure() {
    let h = harness().await;
    ensure_synorg(&h).await;
    let forward = env("exchange.forward-want", json!({ "envelope": "{}" }));

    // A queued call reads an error as `Rejected`. A caller that is no friend,
    // from the wire or from this node, gets one.
    for (label, (wasm, native)) in [
        ("wire", wire_invoke(&h, services::EXCHANGE, &forward).await),
        ("same node", h.local_invoke(services::EXCHANGE, &forward).await),
    ] {
        for reply in [wasm, native] {
            let message = reply["error"]["message"].as_str().unwrap_or_default();
            assert_eq!(reply["error"]["code"], -32603, "{label}: {reply}");
            assert!(message.contains("not-a-friend"), "{label}: {reply}");
        }
    }

    let matched = env(
        "exchange.forwarded-match",
        json!({ "want_id": "int_none", "matched": "{}", "source_exchange": "did:key:zFriend" }),
    );
    for (label, (wasm, native)) in [
        ("wire", wire_invoke(&h, services::EXCHANGE, &matched).await),
        ("same node", h.local_invoke(services::EXCHANGE, &matched).await),
    ] {
        for reply in [wasm, native] {
            assert_eq!(reply["error"]["code"], -32603, "{label}: {reply}");
        }
    }

    // `exchange.publish` is not sent through a queue: its refusal is still an
    // answer the caller reads.
    let publish = env("exchange.publish", json!({ "envelope": "{}" }));
    let (wasm, native) = wire_invoke(&h, services::EXCHANGE, &publish).await;
    for reply in [wasm, native] {
        assert_eq!(reply["error"]["code"], -32602, "{reply}");
    }
}
