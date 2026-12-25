#![allow(
    clippy::cognitive_complexity,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    dead_code
)]
//! An exchange that accepts members of a membership authority on another
//! node, over real transports and one shared registry.
//!
//! Node A runs a membership authority and its owner holds a credential from
//! it. Node B runs an exchange whose policy names A's authority. B reads A's
//! changes feed only after A's owner adds B's exchange to the reader list.
//!
//! Skips when the Roym wasm artifacts or the UI bundle are absent
//! (`mise run build:roym` / `mise run build:roym-ui`).

use std::{
    path::Path,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use futures::future;
use rustls::crypto::aws_lc_rs;
use serde_json::{Value, json};
use tokio::time;

mod common;

use common::{
    roym::{RoymNode as Node, fast_conversation_role, roym_artifacts_present, wait_until},
    roym_exchange::{own_authority_policy, serve_exchange_with_cache, serve_membership},
};
use syneroym_identity::Identity;

const CATEGORY: &str = "cycling";
const CREDENTIAL_DAYS: u64 = 30;
/// How long B's exchange may take to read a feed: its wake interval plus the
/// time a read needs.
const FEED_READ_WAIT: Duration = Duration::from_secs(120);

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs()
}

async fn boot(label: &'static str, dir: &Path, registry: Option<String>) -> Node {
    Node::boot_ready(
        label,
        dir.to_path_buf(),
        registry,
        Identity::generate().unwrap(),
        fast_conversation_role(3600),
    )
    .await
}

/// Boots a node whose exchange wake runs only at its first tick, so a test
/// that checks the publish wait has no drive between the stop and the publish.
async fn boot_with_slow_exchange_wake(
    label: &'static str,
    dir: &Path,
    registry: Option<String>,
) -> Node {
    let mut node = Node::boot(
        label,
        dir.to_path_buf(),
        registry,
        Identity::generate().unwrap(),
        fast_conversation_role(3600),
    )
    .await
    .with_exchange_wake_secs(86_400);
    node.full_bring_up().await;
    node
}

/// A running authority: its membership settings and the policy that names it.
async fn serve_authority(node: &Node, name: &str) -> Value {
    serve_membership(node, name, "Be honest.", &[CATEGORY], "help@example.org", "Write first.")
        .await;
    own_authority_policy(node).await
}

/// B's exchange settings: `policy` and a one-minute cache.
async fn serve_remote_exchange(exchange: &Node, policy: Value) {
    serve_remote_exchange_with_cache(exchange, policy, 60).await;
}

/// Like [`serve_remote_exchange`], with the given cache time.
async fn serve_remote_exchange_with_cache(exchange: &Node, policy: Value, status_cache_secs: u64) {
    serve_exchange_with_cache(
        exchange,
        "Remote Exchange",
        "Be honest.",
        &[CATEGORY],
        "help@example.org",
        "Write first.",
        30 * 24 * 3600,
        json!({ "window_secs": 24 * 3600, "max_per_window": 50 }),
        policy,
        status_cache_secs,
    )
    .await;
}

/// The row `exchange.authority-states` holds for `issuer_did`, if any.
async fn state_of(exchange: &Node, issuer_did: &str) -> Option<Value> {
    let states = exchange.rpc_ok("exchange.authority-states", json!({})).await;
    states["authorities"].as_array()?.iter().find(|row| row["issuer_did"] == issuer_did).cloned()
}

/// Waits until `check` holds for the authority's state row.
async fn wait_for_state(
    exchange: &Node,
    issuer_did: &str,
    check: impl Fn(&Value) -> bool,
) -> Value {
    let deadline = Instant::now() + FEED_READ_WAIT;
    loop {
        let row = state_of(exchange, issuer_did).await.unwrap_or(Value::Null);
        if check(&row) {
            return row;
        }
        assert!(
            Instant::now() < deadline,
            "{} authority state never reached the wanted shape: {row}",
            exchange.label
        );
        time::sleep(Duration::from_millis(500)).await;
    }
}

/// A profile and one offering on `node`; returns its id and signed envelope.
async fn make_offering(node: &Node, title: &str) -> (String, String) {
    node.rpc_ok(
        "profile.set",
        json!({
            "display_name": title,
            "conversation_address": node.dids["conversation"],
            "lang": "en",
        }),
    )
    .await;
    let offering = node
        .rpc_ok(
            "intent.set",
            json!({
                "title": title,
                "summary": "Same-day, at your door.",
                "lang": "en",
                "categories": [CATEGORY],
                "shop_address": node.dids["catalog"],
                "price": { "currency": "EUR", "model": "fixed", "amount_minor": 6000, "tax_included": true },
                "accepts": [{ "kind": "currency", "payee": title }]
            }),
        )
        .await;
    let intent_id = offering["intent_id"].as_str().unwrap().to_string();
    let got = node.rpc_ok("intent.get", json!({ "intent_id": intent_id })).await;
    (intent_id, got["envelope"].as_str().unwrap().to_string())
}

async fn listed(exchange: &Node) -> usize {
    let found =
        exchange.rpc_ok("exchange.search", json!({ "query": { "category": CATEGORY } })).await;
    found["results"].as_array().map_or(0, Vec::len)
}

#[tokio::test]
async fn a_member_of_an_authority_on_another_node_publishes_and_is_removed_on_revocation() {
    let _guard = common::serial_guard().await;
    let _ = aws_lc_rs::default_provider().install_default();
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let (dir_a, dir_b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let a = boot("node-authority", dir_a.path(), None).await;
    let b = boot("node-exchange", dir_b.path(), Some(a.registry_url.clone())).await;

    let policy = serve_authority(&a, "Remote Guild").await;
    let issuer = policy["authorities"][0]["issuer_did"].as_str().unwrap().to_string();
    serve_remote_exchange(&b, policy).await;
    let b_address = b.rpc_ok("exchange.info", json!({})).await["address"]
        .as_str()
        .expect("the exchange reports its address")
        .to_string();

    // B may not read A's feed until A lists it.
    let refused = wait_for_state(&b, &issuer, |row| row["last_error"] == "not-a-reader").await;
    assert!(refused["last_ok_secs"].is_null(), "{refused}");
    a.rpc_ok("membership.add-reader", json!({ "address": b_address, "label": "B" })).await;
    let read = wait_for_state(&b, &issuer, |row| {
        row["last_error"].is_null() && !row["last_ok_secs"].is_null()
    })
    .await;
    assert_eq!(read["stale"], false, "{read}");

    // A's owner, a member of A, publishes to B and is listed there.
    let credential = a
        .rpc_ok(
            "credential.issue",
            json!({
                "member_did": a.owner_did(),
                "categories": [CATEGORY],
                "expires_at_secs": now_secs() + CREDENTIAL_DAYS * 24 * 3600,
            }),
        )
        .await;
    let (intent_id, _) = make_offering(&a, "Remote Repair").await;
    a.rpc_ok("exchange.add-source", json!({ "did": b_address, "label": "B" })).await;
    let published = a
        .rpc_ok(
            "exchange.publish-to-source",
            json!({ "source": b_address, "intent_id": intent_id }),
        )
        .await;
    assert_eq!(published["intent_id"], intent_id, "{published}");
    assert_eq!(listed(&b).await, 1, "B lists the member's offering");

    // A revokes. B's drive reads the change within its wake interval plus the
    // cache time.
    a.rpc_ok(
        "revocation.issue",
        json!({
            "credential_record_id": credential["record_id"],
            "reason": "left the guild",
        }),
    )
    .await;
    let started = Instant::now();
    let removed = wait_until(Duration::from_secs(150), || async { listed(&b).await == 0 }).await;
    assert!(removed, "the revoked member's offering is still listed after {:?}", started.elapsed());

    b.teardown().await;
    a.teardown().await;
}

/// Publishes sent at once. The Hub's web service lets 4 requests run at a
/// time, so three leaves one slot for the concurrent authority-state read.
const BURST: usize = 3;

/// How long a publish may take when a listed authority cannot be reached.
const DEAD_PUBLISH_LIMIT: Duration = Duration::from_secs(5);

/// A publish that every listed authority leaves unanswered: how long it took
/// and the refusal it got.
async fn publish_refused(exchange: &Node, envelope: &str) -> (Duration, Value) {
    let started = Instant::now();
    let refusal = exchange.rpc_err("exchange.publish", json!({ "envelope": envelope })).await;
    (started.elapsed(), refusal)
}

fn reasons(refusal: &Value) -> Vec<String> {
    refusal["data"]["verdicts"]
        .as_array()
        .map(|rows| {
            rows.iter()
                .filter_map(|row| row["verdict"]["reason"].as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

#[tokio::test]
async fn publishing_while_a_listed_authority_is_down_stays_fast_and_leaves_the_feed_read_working() {
    let _guard = common::serial_guard().await;
    let _ = aws_lc_rs::default_provider().install_default();
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let dirs =
        [tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap()];
    let b = boot("node-exchange", dirs[0].path(), None).await;
    let live = boot("node-live", dirs[1].path(), Some(b.registry_url.clone())).await;
    let mut dead = boot("node-dead", dirs[2].path(), Some(b.registry_url.clone())).await;

    let live_policy = serve_authority(&live, "Live Guild").await;
    let dead_policy = serve_authority(&dead, "Dead Guild").await;
    let live_issuer = live_policy["authorities"][0]["issuer_did"].as_str().unwrap().to_string();
    let policy = json!({
        "mode": "members",
        "authorities": [live_policy["authorities"][0], dead_policy["authorities"][0]],
    });
    let (_, envelope) = make_offering(&b, "Burst Repair").await;
    serve_remote_exchange(&b, policy).await;
    let b_address =
        b.rpc_ok("exchange.info", json!({})).await["address"].as_str().unwrap().to_string();
    live.rpc_ok("membership.add-reader", json!({ "address": b_address, "label": "B" })).await;

    // Both authorities were up when the settings were saved. Now one is gone.
    dead.stop(None).await;

    let (took, refusal) = publish_refused(&b, &envelope).await;
    assert!(took < DEAD_PUBLISH_LIMIT, "a publish held by a dead authority took {took:?}");
    assert_eq!(refusal["data"]["admission"], "not-admitted", "{refusal}");
    let (burst, read) = future::join(
        future::join_all((0..BURST).map(|_| publish_refused(&b, &envelope))),
        wait_for_state(&b, &live_issuer, |row| {
            row["last_error"].is_null() && !row["last_ok_secs"].is_null()
        }),
    )
    .await;
    for (took, refusal) in &burst {
        assert!(*took < DEAD_PUBLISH_LIMIT, "a refused publish took {took:?}: {refusal}");
        assert_eq!(refusal["data"]["admission"], "not-admitted", "{refusal}");
        assert!(
            reasons(refusal).contains(&"authority-unreadable".to_string()),
            "the dead authority is named as unreadable: {refusal}"
        );
    }

    // The burst took no slot the feed read needs: the live authority is read
    // while the burst is in flight.
    assert_eq!(read["stale"], false, "{read}");

    b.teardown().await;
}

#[tokio::test]
async fn a_publish_waiting_on_two_stopped_authorities_ends_under_the_guest_limit() {
    let _guard = common::serial_guard().await;
    let _ = aws_lc_rs::default_provider().install_default();
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let dirs =
        [tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap()];
    let b = boot_with_slow_exchange_wake("node-exchange", dirs[0].path(), None).await;
    let mut first = boot("node-first", dirs[1].path(), Some(b.registry_url.clone())).await;
    let mut second = boot("node-second", dirs[2].path(), Some(b.registry_url.clone())).await;
    let first_policy = serve_authority(&first, "First Guild").await;
    let second_policy = serve_authority(&second, "Second Guild").await;
    let first_issuer = first_policy["authorities"][0]["issuer_did"].as_str().unwrap().to_string();
    let second_issuer = second_policy["authorities"][0]["issuer_did"].as_str().unwrap().to_string();
    let policy = json!({
        "mode": "members",
        "authorities": [first_policy["authorities"][0], second_policy["authorities"][0]],
    });
    let (_, envelope) = make_offering(&b, "Stopped Repair").await;
    // Save the policy while both authorities answer, then stop both before
    // any drive can read them.
    serve_remote_exchange_with_cache(&b, policy, 900).await;
    first.stop(None).await;
    second.stop(None).await;

    let (took, refusal) = publish_refused(&b, &envelope).await;
    assert!(took < DEAD_PUBLISH_LIMIT, "two dead authorities held a publish for {took:?}");
    assert!(
        took >= Duration::from_millis(1_500),
        "the publish did not wait on a stopped authority: {took:?}"
    );
    assert_eq!(refusal["data"]["admission"], "not-admitted", "{refusal}");
    let all = reasons(&refusal);
    assert_eq!(all.iter().filter(|r| *r == "authority-unreadable").count(), 2, "{refusal}");
    for issuer in [&first_issuer, &second_issuer] {
        let row = state_of(&b, issuer).await;
        assert!(
            row.as_ref().is_none_or(|row| row["last_error"].is_null()),
            "the publish wrote no error state: {row:?}"
        );
    }

    b.teardown().await;
}
