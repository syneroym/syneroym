#![allow(
    clippy::cognitive_complexity,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    dead_code
)]
//! Two friend exchanges on two real substrate nodes: a search and an evidence
//! read passed on to a friend, and a want passed on, matched there and notified
//! here.
//!
//! Skips when the Roym wasm artifacts are absent (`mise run build:roym`).

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rustls::crypto::aws_lc_rs;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use syneroym_roym_core::{
    deal::CommitmentKind,
    testing::deal::{DealFixture, EvidenceOptions, Party},
    transaction::DealRole,
};
use tokio::time::sleep;

mod common;

use common::{
    roym::{RoymNode as Node, boot_node, roym_artifacts_present, wait_until},
    roym_exchange::establish_synorg,
    roym_match::{inbox_items, publish_offering_locally, publish_want_to},
    roym_reputation::from_elsewhere,
};

const CATEGORIES: &[&str] = &["groceries"];

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).expect("clock").as_secs()
}

async fn set_up(node: &Node, name: &str) {
    establish_synorg(
        node,
        name,
        "Be honest.",
        CATEGORIES,
        "help@example.org",
        "Write first.",
        30 * 24 * 3600,
        json!({ "window_secs": 24 * 3600, "max_per_window": 50 }),
    )
    .await;
    let expires = now_secs() + 30 * 86_400;
    node.rpc_ok(
        "credential.issue",
        json!({
            "member_did": node.owner_did(),
            "categories": CATEGORIES,
            "expires_at_secs": expires,
        }),
    )
    .await;
}

async fn add_friend(node: &Node, friend: &Node, label: &str) {
    let mut settings = node.rpc_ok("exchange.settings", json!({})).await;
    settings["friends"] = json!([{ "address": friend.dids["exchange"], "label": label }]);
    node.rpc_ok("exchange.set-settings", settings).await;
}

/// Two nodes, each with its own exchange, that name each other as friends.
/// The first one also lists its own exchange as a source to search.
async fn friends() -> (Node, Node) {
    let home = boot_node("home", None).await;
    let far = boot_node("far", Some(home.registry_url.clone())).await;
    set_up(&home, "Home Guild").await;
    set_up(&far, "Far Guild").await;
    add_friend(&home, &far, "Far Guild").await;
    add_friend(&far, &home, "Home Guild").await;
    home.rpc_ok(
        "exchange.add-source",
        json!({ "did": home.dids["exchange"], "label": "Home Guild" }),
    )
    .await;
    (home, far)
}

/// Publishes a record about `subject` at the exchange of `node`, as a customer
/// from elsewhere does. The exchange then takes every publisher.
async fn publish_about(node: &Node, subject: &Party) {
    let mut settings = node.rpc_ok("exchange.settings", json!({})).await;
    settings["policy"] = json!({ "mode": "open" });
    node.rpc_ok("exchange.set-settings", settings).await;
    let owed = [(DealRole::QuoteAuthor, CommitmentKind::Fulfilment)];
    let home = &node.dids["exchange"];
    let deal = DealFixture::between(subject.clone(), Party::new(), home, &owed, 1);
    from_elsewhere(node, "exchange.publish", &subject.offering("repairs")).await;
    let evidence = deal.evidence(DealRole::Counterparty, EvidenceOptions::default());
    let taken = from_elsewhere(node, "exchange.publish-evidence", &evidence).await;
    assert!(taken["receipt"].is_string(), "{taken}");
}

fn artifacts_missing() -> bool {
    let missing = !roym_artifacts_present();
    if missing {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
    }
    missing
}

async fn find(node: &Node) -> Value {
    node.rpc_ok("exchange.find", json!({ "query": {}, "hops": 1 })).await
}

fn hit_ids(found: &Value) -> Vec<&str> {
    found["hits"]
        .as_array()
        .expect("hits")
        .iter()
        .map(|h| h["intent_id"].as_str().unwrap())
        .collect()
}

fn friend_part<'a>(found: &'a Value, address: &str) -> &'a Value {
    found["outcomes"][0]["parts"]
        .as_array()
        .expect("parts")
        .iter()
        .find(|part| part["source"] == address)
        .unwrap_or_else(|| panic!("no part for the friend: {found}"))
}

/// The key under which a friend's want is stored.
fn forwarded_key(forwarder: &str, intent_id: &str) -> String {
    hex::encode(Sha256::digest(format!("{forwarder}|{intent_id}").as_bytes()))
}

#[tokio::test]
async fn a_search_reaches_a_friend_and_still_answers_when_it_is_off() {
    let _guard = common::serial_guard().await;
    let _ = aws_lc_rs::default_provider().install_default();
    if artifacts_missing() {
        return;
    }
    let (home, mut far) = friends().await;
    let near = publish_offering_locally(&home, "near", "groceries", "Rice", "Rice.").await;
    let farther = publish_offering_locally(&far, "far", "groceries", "Wheat", "Wheat.").await;
    let far_exchange = far.dids["exchange"].clone();

    let found = find(&home).await;
    assert_eq!(hit_ids(&found), vec![near.as_str(), farther.as_str()], "{found}");
    assert_eq!(friend_part(&found, &far_exchange)["outcome"], "ok", "{found}");

    far.stop(None).await;
    // One search is passed on in each time step of two seconds.
    sleep(Duration::from_secs(2)).await;
    let found = find(&home).await;
    assert_eq!(hit_ids(&found), vec![near.as_str()], "{found}");
    assert_ne!(friend_part(&found, &far_exchange)["outcome"], "ok", "{found}");

    far.teardown().await;
    home.teardown().await;
}

#[tokio::test]
async fn a_record_at_a_friend_reaches_the_reader_with_its_source() {
    let _guard = common::serial_guard().await;
    let _ = aws_lc_rs::default_provider().install_default();
    if artifacts_missing() {
        return;
    }
    let (home, mut far) = friends().await;
    let subject = Party::new();
    publish_about(&home, &subject).await;
    publish_about(&far, &subject).await;
    let read = json!({
        "exchange": home.dids["exchange"],
        "subject_did": subject.did,
        "hops": 1,
    });

    let got = home.rpc_ok("exchange.read-evidence", read.clone()).await;
    assert_eq!(got["records"][0]["state"], "checked", "{got}");
    let part = &got["parts"][0];
    assert_eq!(part["source"], far.dids["exchange"], "{got}");
    assert_eq!(part["outcome"], "ok", "{got}");
    assert_eq!(part["records"][0]["state"], "checked", "{got}");
    assert_eq!(part["totals"]["records"], 1, "{got}");

    far.stop(None).await;
    // One question is passed on in each time step of two seconds.
    sleep(Duration::from_secs(2)).await;
    let got = home.rpc_ok("exchange.read-evidence", read).await;
    assert_eq!(got["records"][0]["state"], "checked", "{got}");
    assert_ne!(got["parts"][0]["outcome"], "ok", "{got}");

    far.teardown().await;
    home.teardown().await;
}

#[tokio::test]
async fn a_want_passed_to_a_friend_is_matched_and_a_closed_one_is_not() {
    let _guard = common::serial_guard().await;
    let _ = aws_lc_rs::default_provider().install_default();
    if artifacts_missing() {
        return;
    }
    let (home, far) = friends().await;
    let home_exchange = home.dids["exchange"].clone();
    let far_exchange = far.dids["exchange"].clone();
    let now = now_secs();
    let want_id =
        publish_want_to(&home, &home_exchange, "rice-want", "groceries", now + 3600, now).await;
    let key = forwarded_key(&home_exchange, &want_id);
    let held = |status: &'static str| {
        let far = &far;
        let key = key.clone();
        async move {
            far.get_service_row("exchange", "forwarded_wants", &key)
                .is_some_and(|row| row["status"] == status)
        }
    };
    assert!(wait_until(Duration::from_secs(120), || held("active")).await, "the want reaches far");

    let offer = publish_offering_locally(&far, "rice", "groceries", "Rice", "Rice.").await;
    let arrived = wait_until(Duration::from_secs(120), || {
        let home = &home;
        async move { inbox_items(home).await.len() == 1 }
    })
    .await;
    let items = inbox_items(&home).await;
    assert!(arrived, "the wanter is told of the far offering: {items:?}");
    assert_eq!(items[0]["own_intent_id"], json!(want_id));
    assert_eq!(items[0]["key"]["offering_id"], json!(offer));
    assert_eq!(items[0]["source_exchange"], json!(far_exchange));

    home.rpc_ok("transaction.close-want", json!({ "intent_id": want_id })).await;
    assert!(
        wait_until(Duration::from_secs(120), || held("withdrawn")).await,
        "the withdrawal reaches far"
    );
    publish_offering_locally(&far, "more-rice", "groceries", "More rice", "Rice.").await;
    // Long enough for the friend to match and send, if it wrongly would.
    sleep(Duration::from_secs(10)).await;
    assert_eq!(inbox_items(&home).await.len(), 1, "a closed want gets nothing new");

    far.teardown().await;
    home.teardown().await;
}
