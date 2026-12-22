#![allow(
    clippy::cognitive_complexity,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    dead_code
)]
//! Match notifications across real substrate nodes: the allow-list, mutes,
//! a mailbox while the buyer is offline, and the same-node internal path.
//!
//! Skips when the Roym wasm artifacts are absent (`mise run build:roym`).

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rustls::crypto::aws_lc_rs;
use serde_json::{Value, json};
use syneroym_core::config::AppSandboxRole;
use syneroym_identity::Identity;
use tokio::time::sleep;

mod common;

use common::{
    roym::{RoymNode as Node, fast_conversation_role, roym_artifacts_present, wait_until},
    roym_exchange::establish_synorg,
    roym_mailbox::{self, RoymMailbox},
    roym_want::want_params,
};
use syneroym_sdk::SyneroymClient;

const INBOX_INTERFACE: &str = "syneroym-roym:inbox/api@0.1.0";
const CATEGORIES: &[&str] = &["groceries", "gardening"];

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).expect("clock").as_secs()
}

fn fast_role() -> AppSandboxRole {
    AppSandboxRole {
        queue_tick_secs: 1,
        queue_max_attempts: 20,
        queue_max_backoff_secs: 1,
        queue_visibility_timeout_secs: 0,
        ..fast_conversation_role(3600)
    }
}

async fn boot_node(label: &'static str, registry: Option<String>, mailbox: Option<String>) -> Node {
    let dir = tempfile::tempdir().unwrap().keep();
    let owner = Identity::generate().unwrap();
    let mut node =
        Node::boot(label, dir, registry, Identity::from_bytes(&owner.to_bytes()), fast_role())
            .await;
    node.mailbox_node_did = mailbox;
    node.full_bring_up().await;
    node
}

async fn issue_credential(authority: &Node, member: &str, categories: &[&str]) {
    let expires = now_secs() + 30 * 86_400;
    authority
        .rpc_ok(
            "credential.issue",
            json!({
                "member_did": member,
                "categories": categories,
                "expires_at_secs": expires,
            }),
        )
        .await;
}

fn want_payload(node: &Node, slug: &str, category: &str, close_at_secs: u64, now: u64) -> Value {
    let conv = node.dids["conversation"].clone();
    let mut params = want_params(slug, &conv, now);
    params["categories"] = json!([category]);
    params["title"] = json!(format!("Need {category}"));
    params["summary"] = json!(format!("Looking for {category}."));
    params["want"]["description"] = json!({ "lang": "en", "text": format!("Need {category}") });
    params["want"]["window"] = json!({ "earliest_secs": now, "latest_secs": close_at_secs });
    params["want"]["closes_at_secs"] = json!(close_at_secs);
    params
}

async fn publish_want_to(
    node: &Node,
    exchange_did: &str,
    slug: &str,
    category: &str,
    close_at_secs: u64,
    now: u64,
) -> String {
    let saved =
        node.rpc_ok("intent.set", want_payload(node, slug, category, close_at_secs, now)).await;
    let intent_id = saved["intent_id"].as_str().expect("want id").to_string();
    node.rpc_ok("exchange.add-source", json!({ "did": exchange_did, "label": "Match Guild" }))
        .await;
    let published = node
        .rpc_ok(
            "exchange.publish-to-source",
            json!({ "source": exchange_did, "intent_id": intent_id }),
        )
        .await;
    assert_eq!(published["intent_id"], intent_id, "publish-to-source: {published}");
    intent_id
}

async fn publish_want_locally(
    node: &Node,
    slug: &str,
    category: &str,
    close_at_secs: u64,
    now: u64,
) -> String {
    let saved =
        node.rpc_ok("intent.set", want_payload(node, slug, category, close_at_secs, now)).await;
    let intent_id = saved["intent_id"].as_str().expect("want id").to_string();
    let got = node.rpc_ok("intent.get", json!({ "intent_id": intent_id })).await;
    let envelope = got["envelope"].as_str().expect("want envelope").to_string();
    let published = node.rpc_ok("exchange.publish", json!({ "envelope": envelope })).await;
    assert_eq!(published["intent_id"], intent_id, "local exchange.publish: {published}");
    intent_id
}

fn offering_payload(node: &Node, slug: &str, category: &str, title: &str, summary: &str) -> Value {
    json!({
        "slug": slug,
        "lang": "en",
        "title": title,
        "summary": summary,
        "categories": [category],
        "conversation_address": node.dids["conversation"],
        "shop_address": node.dids["catalog"],
        "accepts": [{ "kind": "currency", "methods": ["cash"], "payee": "Seller" }],
        "price": {
            "currency": "INR",
            "model": "fixed",
            "amount_minor": 20_000,
            "tax_included": true
        },
        "location": { "where": "remote", "address_disclosure": "on-agreement" }
    })
}

async fn publish_offering_to(
    node: &Node,
    exchange_did: &str,
    slug: &str,
    category: &str,
    title: &str,
    summary: &str,
) -> (String, String) {
    let saved =
        node.rpc_ok("intent.set", offering_payload(node, slug, category, title, summary)).await;
    let intent_id = saved["intent_id"].as_str().expect("offering id").to_string();
    node.rpc_ok("exchange.add-source", json!({ "did": exchange_did, "label": "Match Guild" }))
        .await;
    let published = node
        .rpc_ok(
            "exchange.publish-to-source",
            json!({ "source": exchange_did, "intent_id": intent_id }),
        )
        .await;
    assert_eq!(published["intent_id"], intent_id, "publish-to-source: {published}");
    let record_id = published["record_id"].as_str().unwrap_or_default().to_string();
    assert!(!record_id.is_empty(), "publish-to-source returns a record id: {published}");
    (intent_id, record_id)
}

async fn publish_offering_locally(
    node: &Node,
    slug: &str,
    category: &str,
    title: &str,
    summary: &str,
) -> String {
    let saved =
        node.rpc_ok("intent.set", offering_payload(node, slug, category, title, summary)).await;
    let intent_id = saved["intent_id"].as_str().expect("offering id").to_string();
    let got = node.rpc_ok("intent.get", json!({ "intent_id": intent_id })).await;
    let envelope = got["envelope"].as_str().expect("offering envelope").to_string();
    let published = node.rpc_ok("exchange.publish", json!({ "envelope": envelope })).await;
    assert_eq!(published["intent_id"], intent_id, "local exchange.publish: {published}");
    intent_id
}

async fn inbox_items(node: &Node) -> Vec<Value> {
    node.rpc_ok("inbox.list", json!({})).await["items"].as_array().cloned().unwrap_or_default()
}

async fn pull_mailbox(node: &Node) -> syneroym_core::mailbox::PullSummary {
    node.node
        .as_ref()
        .unwrap()
        .substrate_client
        .mailbox_pull_now()
        .await
        .expect("the buyer pulls its mailbox")
}

async fn wait_for_notification(node: &Node) -> Vec<Value> {
    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        let summary = pull_mailbox(node).await;
        let items = inbox_items(node).await;
        if !items.is_empty() {
            return items;
        }
        if Instant::now() >= deadline {
            panic!("the notification is stored: items={items:?} last={summary:?}");
        }
        sleep(Duration::from_millis(500)).await;
    }
}

async fn exchange_stopped(node: &Node) -> u64 {
    node.rpc_ok("exchange.info", json!({})).await["matching"]["notifications_stopped"]
        .as_u64()
        .unwrap_or(0)
}

async fn wire_invoke_error(
    registry: &str,
    target_did: &str,
    interface: &str,
    method: &str,
    params: Value,
) -> String {
    wire_invoke_error_as(
        registry,
        target_did,
        interface,
        method,
        params,
        Identity::generate().unwrap(),
    )
    .await
}

async fn wire_invoke_error_as(
    registry: &str,
    target_did: &str,
    interface: &str,
    method: &str,
    params: Value,
    identity: Identity,
) -> String {
    let frame = json!({ "method": method, "params": params }).to_string();
    let mut client =
        SyneroymClient::new_with_identity(target_did.to_string(), registry.to_string(), identity)
            .with_registry_dht(false);
    client.connect().await.expect("the caller connects");
    let result = client.request(interface, "invoke", json!([frame])).await;
    let _ = client.shutdown().await;
    match result {
        Ok(reply) => reply.result.as_str().unwrap_or_default().to_string(),
        Err(error) => format!("{error}"),
    }
}

#[tokio::test]
async fn two_nodes_notify_only_the_allowlisted_buyer_and_mute_stops_a_new_version() {
    let _guard = common::serial_guard().await;
    let _ = aws_lc_rs::default_provider().install_default();
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let exchange = boot_node("exchange", None, None).await;
    let registry = exchange.registry_url.clone();
    establish_synorg(
        &exchange,
        "Match Guild",
        "Be honest.",
        CATEGORIES,
        "help@example.org",
        "Write first.",
        30 * 24 * 3600,
        json!({ "window_secs": 24 * 3600, "max_per_window": 50 }),
    )
    .await;
    let exchange_did = exchange.dids["exchange"].clone();
    let buyer = boot_node("buyer", Some(registry.clone()), None).await;
    let seller = boot_node("seller", Some(registry.clone()), None).await;
    issue_credential(&exchange, &exchange.owner_did(), CATEGORIES).await;
    issue_credential(&exchange, &buyer.owner_did(), CATEGORIES).await;
    issue_credential(&exchange, &seller.owner_did(), CATEGORIES).await;

    let now = now_secs();
    let want_id =
        publish_want_to(&buyer, &exchange_did, "kurta-want", "groceries", now + 3600, now).await;
    assert!(inbox_items(&buyer).await.is_empty(), "no notification before a matching offering");
    let (offer_id, first_record) = publish_offering_to(
        &seller,
        &exchange_did,
        "kurta-offer",
        "groceries",
        "Cotton kurta",
        "Cotton kurta in size M",
    )
    .await;
    let arrived = wait_until(Duration::from_secs(120), || {
        let buyer = &buyer;
        async move { inbox_items(buyer).await.len() == 1 }
    })
    .await;
    let items = inbox_items(&buyer).await;
    assert!(arrived, "the buyer inbox shows one notification: {items:?}");
    assert_eq!(items.len(), 1, "{items:?}");
    assert_eq!(items[0]["own_intent_id"], json!(want_id));
    assert_eq!(items[0]["key"]["offering_id"], json!(offer_id));
    assert_eq!(items[0]["role"], json!("wanter"));
    assert_eq!(items[0]["source_exchange"], json!(exchange_did));

    let refused = wire_invoke_error(
        &registry,
        &buyer.dids["inbox"],
        INBOX_INTERFACE,
        "inbox.notify",
        json!({
            "key": {
                "want_id": "int_other_want",
                "offering_id": "int_other_offer",
                "offering_record_id": "rec_other_offer"
            },
            "role": "wanter",
            "own_intent_id": "int_other_want",
            "own_issuer": "did:key:zOtherIssuer",
            "matched": "{}",
            "source_exchange": "did:key:zOtherExchange",
            "valid_until_secs": now_secs() + 3600
        }),
    )
    .await;
    assert!(
        refused.contains("not-my-exchange"),
        "a node not on the allow-list is refused: {refused}"
    );

    buyer.rpc_ok("inbox.mute", json!({ "intent_id": want_id })).await;
    let (_, second_record) = publish_offering_to(
        &seller,
        &exchange_did,
        "kurta-offer",
        "groceries",
        "Cotton kurta updated",
        "Cotton kurta in size M, updated",
    )
    .await;
    assert_ne!(first_record, second_record, "a new offering version has a new record id");
    let stopped = wait_until(Duration::from_secs(120), || {
        let exchange = &exchange;
        async move { exchange_stopped(exchange).await >= 1 }
    })
    .await;
    assert!(stopped, "the exchange shows the muted send was refused");
    let after = inbox_items(&buyer).await;
    assert_eq!(after.len(), 1, "a muted want gets nothing new: {after:?}");

    buyer.teardown().await;
    seller.teardown().await;
    exchange.teardown().await;
}

#[tokio::test]
async fn offline_buyer_pulls_a_valid_notification_and_an_expired_one_is_refused() {
    let _guard = common::serial_guard().await;
    let _ = aws_lc_rs::default_provider().install_default();
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let exchange = boot_node("exchange", None, None).await;
    let registry = exchange.registry_url.clone();
    let relay = exchange.node.as_ref().unwrap().relay_url().to_string();
    establish_synorg(
        &exchange,
        "Match Guild",
        "Be honest.",
        CATEGORIES,
        "help@example.org",
        "Write first.",
        30 * 24 * 3600,
        json!({ "window_secs": 24 * 3600, "max_per_window": 50 }),
    )
    .await;
    let exchange_did = exchange.dids["exchange"].clone();
    let mailbox: RoymMailbox = roym_mailbox::boot(&registry, &relay).await;
    let mut buyer = boot_node("buyer", Some(registry.clone()), Some(mailbox.did())).await;
    let summary = pull_mailbox(&buyer).await;
    assert_eq!(summary.registered, 2, "inbox and obligation queues register: {summary:?}");
    issue_credential(&exchange, &exchange.owner_did(), CATEGORIES).await;
    issue_credential(&exchange, &buyer.owner_did(), CATEGORIES).await;

    let now = now_secs();
    let long_want =
        publish_want_to(&buyer, &exchange_did, "long-want", "groceries", now + 3600, now).await;
    let short_now = now_secs();
    let short_close = short_now + 25;
    let short_want =
        publish_want_to(&buyer, &exchange_did, "short-want", "gardening", short_close, short_now)
            .await;
    buyer.stop(None).await;
    sleep(Duration::from_secs(3)).await;

    let long_offer = publish_offering_locally(
        &exchange,
        "long-offer",
        "groceries",
        "Rice bag",
        "A bag of rice.",
    )
    .await;
    sleep(Duration::from_secs(3)).await;
    let _short_offer = publish_offering_locally(
        &exchange,
        "short-offer",
        "gardening",
        "Garden bench",
        "A bench for the garden.",
    )
    .await;
    sleep(Duration::from_secs(3)).await;
    if now_secs() >= short_close {
        panic!("the short want closed before the offerings were matched");
    }
    let wait = short_close + 1 - now_secs();
    sleep(Duration::from_secs(wait)).await;

    buyer.resume(None).await;
    let items = wait_for_notification(&buyer).await;
    assert_eq!(items.len(), 1, "only the valid notification is stored: {items:?}");
    assert_eq!(items[0]["own_intent_id"], json!(long_want));
    assert_eq!(items[0]["key"]["offering_id"], json!(long_offer));
    assert_ne!(long_want, short_want);
    let item = &items[0];
    let expired = wire_invoke_error_as(
        &exchange.registry_url,
        &buyer.dids["inbox"],
        INBOX_INTERFACE,
        "inbox.notify",
        json!({
            "key": {
                "want_id": "int_expired_probe",
                "offering_id": item["key"]["offering_id"],
                "offering_record_id": item["key"]["offering_record_id"]
            },
            "role": "wanter",
            "own_intent_id": "int_expired_probe",
            "own_issuer": item["own_issuer"],
            "matched": item["matched"],
            "source_exchange": item["source_exchange"],
            "valid_until_secs": now_secs().saturating_sub(1)
        }),
        Identity::from_bytes(&exchange.masters["exchange"].to_bytes()),
    )
    .await;
    assert!(expired.contains("expired"), "the expired notification is refused: {expired}");
    let after = inbox_items(&buyer).await;
    assert_eq!(after.len(), 1, "the expired notification is refused: {after:?}");

    buyer.teardown().await;
    mailbox.teardown().await;
    exchange.teardown().await;
}

#[tokio::test]
async fn exchange_and_wanter_on_one_node_notify_internally() {
    let _guard = common::serial_guard().await;
    let _ = aws_lc_rs::default_provider().install_default();
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let home = boot_node("home", None, None).await;
    let registry = home.registry_url.clone();
    establish_synorg(
        &home,
        "Match Guild",
        "Be honest.",
        CATEGORIES,
        "help@example.org",
        "Write first.",
        30 * 24 * 3600,
        json!({ "window_secs": 24 * 3600, "max_per_window": 50 }),
    )
    .await;
    let exchange_did = home.dids["exchange"].clone();
    let seller = boot_node("seller", Some(registry), None).await;
    issue_credential(&home, &home.owner_did(), CATEGORIES).await;
    issue_credential(&home, &seller.owner_did(), CATEGORIES).await;

    let now = now_secs();
    let want_id = publish_want_locally(&home, "local-want", "groceries", now + 3600, now).await;
    let (offer_id, _) = publish_offering_to(
        &seller,
        &exchange_did,
        "local-offer",
        "groceries",
        "Cotton kurta",
        "Cotton kurta in size M",
    )
    .await;
    let arrived = wait_until(Duration::from_secs(120), || {
        let home = &home;
        async move { inbox_items(home).await.len() == 1 }
    })
    .await;
    let items = inbox_items(&home).await;
    assert!(arrived, "the local inbox shows one notification: {items:?}");
    assert_eq!(items[0]["own_intent_id"], json!(want_id));
    assert_eq!(items[0]["key"]["offering_id"], json!(offer_id));
    assert_eq!(items[0]["role"], json!("wanter"));
    assert_eq!(items[0]["caller"], json!("internal"), "same-node delivery is Internal");

    seller.teardown().await;
    home.teardown().await;
}
