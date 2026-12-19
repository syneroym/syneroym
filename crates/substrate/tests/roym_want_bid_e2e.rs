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

use rustls::crypto::aws_lc_rs;
use serde_json::json;
use syneroym_identity::Identity;

mod common;

use common::{
    roym::{RoymNode as Node, fast_conversation_role, roym_artifacts_present, wait_until},
    roym_want::{
        accept_bid, bids, boot_world, close_want, find_want_envelope, open_direct, profile_set,
        publish_want, send_bid, sync, wait_agreed_both,
    },
};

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
