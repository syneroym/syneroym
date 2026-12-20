#![allow(
    clippy::cognitive_complexity,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    dead_code
)]
//! Multi-node want and bid flows: publish, find, bid, revise and accept on
//! two nodes; two bidders on three nodes; closing a want published to the
//! node's own exchange.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rustls::crypto::aws_lc_rs;
use serde_json::{Value, json};
use syneroym_identity::Identity;

mod common;

use common::{
    roym::{
        RoymNode as Node, boot_node, fast_conversation_role, roym_artifacts_present, wait_until,
    },
    roym_exchange::establish_synorg,
    roym_flow::{
        accept_quote, open_request_conv, quote_author_conv_for, quote_terms,
        request_record_on_quote_author, send_quote_with,
    },
    roym_want::{
        accept_bid, bids, boot_world, close_want, find_want_envelope, open_direct, profile_set,
        publish_want, send_bid, sync, wait_agreed_both, want_params,
    },
};

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).expect("clock").as_secs()
}

fn object_keys(value: &Value) -> Vec<String> {
    let mut keys: Vec<String> =
        value.as_object().map(|map| map.keys().cloned().collect()).unwrap_or_default();
    keys.sort();
    keys
}

async fn exchange_lists_want(exchange: &Node, intent_id: &str) -> bool {
    let out = exchange.rpc("exchange.search", json!({ "query": { "kind": "want" } })).await;
    out["result"]["results"]
        .as_array()
        .is_some_and(|rows| rows.iter().any(|row| row["intent_id"] == intent_id))
}

async fn boot_third(registry_url: &str) -> Node {
    let dir = tempfile::tempdir().unwrap().keep();
    let owner = Identity::generate().unwrap();
    let mut node = Node::boot(
        "node-b",
        dir,
        Some(registry_url.to_string()),
        Identity::from_bytes(&owner.to_bytes()),
        fast_conversation_role(3600),
    )
    .await;
    node.full_bring_up().await;
    profile_set(&node, "Bidder B").await;
    node
}

#[tokio::test]
async fn want_publish_find_bid_revise_and_accept_parity() {
    let _guard = common::serial_guard().await;
    let _ = aws_lc_rs::default_provider().install_default();
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let world = boot_world().await;
    let wanter = &world.wanter;
    let exchange = &world.exchange;
    let intent_id = publish_want(wanter, &world.exchange_did, "want-bid-flow").await;
    let want_envelope = find_want_envelope(exchange, &world.exchange_did, &intent_id).await;
    let conv = open_direct(exchange, wanter).await;

    let first = send_bid(exchange, &want_envelope, "Exchange", 50_000, None).await;
    let first_quote_id = first["quote_id"].as_str().unwrap().to_string();
    let first_record_id = first["record_id"].as_str().unwrap().to_string();
    sync(wanter, &conv).await;
    let listed = bids(wanter, &intent_id).await;
    assert_eq!(listed.len(), 1, "{listed:?}");
    assert_eq!(listed[0]["quote_id"], first_quote_id);
    assert_eq!(listed[0]["state"], "open");

    // Revise the bid.
    let revised =
        send_bid(exchange, &want_envelope, "Exchange", 51_000, Some(&first_quote_id)).await;
    let revised_record = revised["record_id"].as_str().unwrap().to_string();
    assert_eq!(revised["version_count"], 2);
    assert_ne!(revised_record, first_record_id);
    sync(wanter, &conv).await;
    let listed = bids(wanter, &intent_id).await;
    assert_eq!(listed.len(), 1, "a revision replaces the old row: {listed:?}");
    assert_eq!(listed[0]["quote_record_id"], revised_record);
    assert_eq!(listed[0]["totals"]["gives_minor"], 51_000);

    accept_bid(wanter, &conv, &revised_record).await;
    let agreed = wait_agreed_both(wanter, exchange, &conv, &revised_record, 60).await;
    assert!(agreed, "both nodes reach agreed");
    let receipt =
        exchange.rpc_ok("agreement.get", json!({ "quote_record_id": revised_record })).await;
    assert_eq!(receipt["state"], "agreed");
    assert!(receipt["counterparty"].is_object());
    assert!(receipt["quote_author"].is_object());
    let progress =
        exchange.rpc_ok("agreement.progress", json!({ "agreement": revised_record })).await;
    assert!(progress.is_object(), "progress snapshot: {progress}");
    let want_receipt_keys = object_keys(&receipt);
    let want_snapshot = &progress["snapshots"][0]["snapshot"];
    let want_snapshot_keys = object_keys(want_snapshot);
    let want_snapshot_state = want_snapshot["state"].clone();

    // The same nodes also run one List-Search deal: its receipt and first
    // progress snapshot must carry the same fields and state.
    let (listing_conv, _) = open_request_conv(
        exchange,
        &wanter.dids["conversation"],
        "Need help with a small job",
        &["groceries"],
    )
    .await;
    let wanter_conv = quote_author_conv_for(wanter, &exchange.dids["conversation"]).await;
    let wanter_request = request_record_on_quote_author(wanter, &wanter_conv).await;
    let listing_record = send_quote_with(
        wanter,
        json!({
            "enquiry_record_id": wanter_request,
            "expires_in_secs": 3600,
            "terms": quote_terms("Wanter", 40_000),
        }),
    )
    .await;
    accept_quote(exchange, &listing_conv, &listing_record).await;
    let listing_agreed = wait_until(Duration::from_secs(60), || async {
        sync(exchange, &listing_conv).await;
        sync(wanter, &wanter_conv).await;
        let receipt =
            exchange.rpc_ok("agreement.get", json!({ "quote_record_id": listing_record })).await;
        receipt["state"] == "agreed"
    })
    .await;
    assert!(listing_agreed, "the List-Search deal reaches agreed");
    let listing_receipt =
        exchange.rpc_ok("agreement.get", json!({ "quote_record_id": listing_record })).await;
    let listing_progress =
        exchange.rpc_ok("agreement.progress", json!({ "agreement": listing_record })).await;
    let listing_snapshot = &listing_progress["snapshots"][0]["snapshot"];
    assert_eq!(object_keys(&listing_receipt), want_receipt_keys);
    assert_eq!(object_keys(listing_snapshot), want_snapshot_keys);
    assert_eq!(listing_snapshot["state"], want_snapshot_state);
}

#[tokio::test]
async fn three_nodes_show_two_bids_in_the_wanters_bid_list() {
    let _guard = common::serial_guard().await;
    let _ = aws_lc_rs::default_provider().install_default();
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let world = boot_world().await;
    let wanter = &world.wanter;
    let exchange = &world.exchange;
    let registry = wanter.registry_url.clone();
    let third = boot_third(&registry).await;
    world
        .wanter
        .rpc_ok(
            "credential.issue",
            json!({
                "member_did": third.owner_did(),
                "categories": ["groceries"],
                "expires_at_secs": std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .expect("clock")
                    .as_secs()
                    + 30 * 24 * 3600,
            }),
        )
        .await;

    let intent_id = publish_want(wanter, &world.exchange_did, "want-two-bidders").await;
    let want_envelope = find_want_envelope(exchange, &world.exchange_did, &intent_id).await;

    let conv_z = open_direct(exchange, wanter).await;
    let bid_z = send_bid(exchange, &want_envelope, "Exchange", 40_000, None).await;
    let conv_b = open_direct(&third, wanter).await;
    let third_envelope = find_want_envelope(&third, &world.exchange_did, &intent_id).await;
    let bid_b = send_bid(&third, &third_envelope, "Third", 45_000, None).await;

    sync(wanter, &conv_z).await;
    sync(wanter, &conv_b).await;
    let listed = bids(wanter, &intent_id).await;
    assert_eq!(listed.len(), 2, "one row per bidder's quote: {listed:?}");
    let bidders: Vec<&str> = listed.iter().filter_map(|b| b["bidder_did"].as_str()).collect();
    assert!(bidders.contains(&exchange.owner_did().as_str()), "{listed:?}");
    assert!(bidders.contains(&third.owner_did().as_str()), "{listed:?}");
    assert!(listed.iter().any(|b| b["quote_id"] == bid_z["quote_id"]));
    assert!(listed.iter().any(|b| b["quote_id"] == bid_b["quote_id"]));
}

#[tokio::test]
async fn closing_a_want_withdrawn_on_the_nodes_own_exchange_in_process() {
    let _guard = common::serial_guard().await;
    let _ = aws_lc_rs::default_provider().install_default();
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let world = boot_world().await;
    let wanter = &world.wanter;
    let own_exchange = world.exchange_did.clone();
    let intent_id = publish_want(wanter, &own_exchange, "want-own-exchange").await;
    let before = wanter.rpc_ok("exchange.published-to", json!({ "intent_id": intent_id })).await;
    assert_eq!(before["rows"][0]["address"], own_exchange, "{before}");
    assert_eq!(before["rows"][0]["withdrawn"], false, "{before}");

    let closed = close_want(wanter, &intent_id).await;
    assert_eq!(closed["already_closed"], false, "{closed}");
    let applied = wait_until(std::time::Duration::from_secs(70), || async {
        let rows = wanter.rpc_ok("exchange.published-to", json!({ "intent_id": intent_id })).await;
        rows["rows"][0]["withdrawn"] == true
    })
    .await;
    assert!(applied, "the own exchange mark is applied in process");
    let _ = world.exchange;
}

#[tokio::test]
async fn a_want_published_to_two_remote_exchanges_leaves_both_even_after_one_restarts() {
    let _guard = common::serial_guard().await;
    let _ = aws_lc_rs::default_provider().install_default();
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let wanter = boot_node("wanter", None).await;
    let registry = wanter.registry_url.clone();
    let online_exchange = boot_node("exchange-online", Some(registry.clone())).await;
    let mut offline_exchange = boot_node("exchange-offline", Some(registry)).await;
    profile_set(&wanter, "Wanter").await;
    for exchange in [&online_exchange, &offline_exchange] {
        establish_synorg(
            exchange,
            "Want Test Guild",
            "Be honest.",
            &["groceries"],
            "help@example.org",
            "Write first.",
            30 * 24 * 3600,
            json!({ "window_secs": 24 * 3600, "max_per_window": 20 }),
        )
        .await;
        exchange.rpc_ok("member.add", json!({ "did": wanter.owner_did() })).await;
        exchange
            .rpc_ok(
                "credential.issue",
                json!({
                    "member_did": wanter.owner_did(),
                    "categories": ["groceries"],
                    "expires_at_secs": now_secs() + 30 * 24 * 3600,
                }),
            )
            .await;
    }
    let online_did = online_exchange.dids["exchange"].clone();
    let offline_did = offline_exchange.dids["exchange"].clone();
    let saved = wanter
        .rpc_ok(
            "intent.set",
            want_params("want-two-exchanges", &wanter.dids["conversation"], now_secs()),
        )
        .await;
    let intent_id = saved["intent_id"].as_str().expect("want intent id").to_string();
    for did in [&online_did, &offline_did] {
        wanter
            .rpc_ok("exchange.add-source", json!({ "did": did, "label": "Want Test Guild" }))
            .await;
        let published = wanter
            .rpc_ok("exchange.publish-to-source", json!({ "source": did, "intent_id": intent_id }))
            .await;
        assert_eq!(published["intent_id"], intent_id, "publish-to-source: {published}");
    }
    assert!(exchange_lists_want(&online_exchange, &intent_id).await);
    assert!(exchange_lists_want(&offline_exchange, &intent_id).await);

    offline_exchange.stop(None).await;
    let closed = close_want(&wanter, &intent_id).await;
    assert_eq!(closed["already_closed"], false, "{closed}");
    let online_dropped = wait_until(Duration::from_secs(70), || async {
        !exchange_lists_want(&online_exchange, &intent_id).await
    })
    .await;
    assert!(online_dropped, "the online exchange drops the closed want within 70 s");

    offline_exchange.resume(None).await;
    let offline_dropped = wait_until(Duration::from_secs(150), || async {
        !exchange_lists_want(&offline_exchange, &intent_id).await
    })
    .await;
    assert!(offline_dropped, "the restarted exchange drops the closed want within 150 s");
}
