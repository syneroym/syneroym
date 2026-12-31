//! Helpers for the two- and three-node want/bid tests.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rustls::crypto::aws_lc_rs;
use serde_json::{Value, json};
use syneroym_identity::Identity;

use super::{
    roym::{RoymNode as Node, boot_pair, fast_conversation_role, wait_delivered, wait_until},
    roym_exchange::establish_synorg,
};

pub struct WantWorld {
    pub wanter: Node,
    pub exchange: Node,
    pub exchange_did: String,
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).expect("clock").as_secs()
}

pub fn want_params(slug: &str, conversation_address: &str, now: u64) -> Value {
    json!({
        "kind": "want",
        "slug": slug,
        "lang": "en",
        "title": "Rice",
        "summary": "Need a bag of rice.",
        "categories": ["groceries"],
        "conversation_address": conversation_address,
        "want": {
            "description": { "lang": "en", "text": "Need a bag of rice" },
            "area": { "kind": "named", "label": "Near the market" },
            "window": { "earliest_secs": now + 60, "latest_secs": now + 1_200 },
            "closes_at_secs": now + 86_400,
            "gives": [{ "kind": "currency", "methods": ["cash"] }],
            "budget": { "currency": "INR", "max_minor": 50_000 }
        }
    })
}

/// Boots two nodes: the wanter on the first and the exchange (and bidder) on
/// the second.
pub async fn boot_world() -> WantWorld {
    let _ = aws_lc_rs::default_provider().install_default();
    let (wanter, exchange) = boot_pair().await;
    profile_set(&wanter, "Wanter").await;
    profile_set(&exchange, "Exchange").await;
    establish_synorg(
        &wanter,
        "Want Test Guild",
        "Be honest.",
        &["groceries"],
        "help@example.org",
        "Write first.",
        30 * 24 * 3600,
        json!({ "window_secs": 24 * 3600, "max_per_window": 20 }),
    )
    .await;
    for member in [wanter.owner_did(), exchange.owner_did()] {
        wanter
            .rpc_ok(
                "credential.issue",
                json!({
                    "member_did": member,
                    "categories": ["groceries"],
                    "expires_at_secs": now_secs() + 30 * 24 * 3600,
                }),
            )
            .await;
    }
    let exchange_did = wanter.dids["exchange"].clone();
    WantWorld { wanter, exchange, exchange_did }
}

/// A third node on the same registry, with its own owner and profile.
pub async fn boot_third(registry_url: &str, display_name: &str) -> Node {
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
    profile_set(&node, display_name).await;
    node
}

/// Sets the node's profile with its own conversation service as address.
pub async fn profile_set(node: &Node, display_name: &str) {
    let conv = node.dids["conversation"].clone();
    node.rpc_ok(
        "profile.set",
        json!({ "display_name": display_name, "conversation_address": conv, "lang": "en" }),
    )
    .await;
}

/// Saves a want on `node` and publishes it to `exchange_did`.
pub async fn publish_want(node: &Node, exchange_did: &str, slug: &str) -> String {
    let conv = node.dids["conversation"].clone();
    let saved = node.rpc_ok("intent.set", want_params(slug, &conv, now_secs())).await;
    let intent_id = saved["intent_id"].as_str().expect("want intent id").to_string();
    node.rpc_ok("exchange.add-source", json!({ "did": exchange_did, "label": "Want Test Guild" }))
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

/// Searches the exchange as `node` and returns the envelope of the first want.
pub async fn find_want_envelope(node: &Node, exchange_did: &str, intent_id: &str) -> String {
    node.rpc_ok("exchange.add-source", json!({ "did": exchange_did, "label": "Want Test Guild" }))
        .await;
    let found = wait_until(Duration::from_secs(30), || async {
        let result = node.rpc("exchange.find", json!({ "query": { "kind": "want" } })).await;
        result["result"]["hits"]
            .as_array()
            .is_some_and(|hits| hits.iter().any(|hit| hit["intent_id"] == intent_id))
    })
    .await;
    assert!(found, "{} finds the want on {exchange_did}", node.label);
    let result = node.rpc_ok("exchange.find", json!({ "query": { "kind": "want" } })).await;
    let run_id = result["run_id"].as_str().expect("run id").to_string();
    let record_id = result["hits"]
        .as_array()
        .unwrap()
        .iter()
        .find(|hit| hit["intent_id"] == intent_id)
        .and_then(|hit| hit["record_id"].as_str())
        .expect("hit record id")
        .to_string();
    let env = node
        .rpc_ok("exchange.run-envelope", json!({ "run_id": run_id, "record_id": record_id }))
        .await;
    env["envelope"].as_str().expect("hit envelope").to_string()
}

/// Opens the direct conversation between two nodes from `a` and returns its id.
pub async fn open_direct(a: &Node, b: &Node) -> String {
    let out = a.rpc_ok("conversation.open", json!({ "address": b.dids["conversation"] })).await;
    out["conversation_id"].as_str().expect("conversation id").to_string()
}

/// Sends one signed bid answering `want_envelope`, delivered to the wanter.
pub async fn send_bid(
    bidder: &Node,
    want_envelope: &str,
    payee: &str,
    amount_minor: u64,
    quote_id: Option<&str>,
) -> Value {
    let mut params = json!({
        "want": { "envelope": want_envelope },
        "expires_in_secs": 3600,
        "terms": super::roym_flow::quote_terms(payee, amount_minor),
    });
    if let Some(quote_id) = quote_id {
        params["quote_id"] = json!(quote_id);
    }
    let quote = bidder.rpc_ok("quote.set", params).await;
    let message_id = quote["message_id"].as_str().expect("bid message id");
    assert!(wait_delivered(bidder, message_id).await, "bid card delivered");
    quote
}

pub async fn sync(node: &Node, conversation: &str) {
    let out = node.rpc("transaction.sync", json!({ "conversation": conversation })).await;
    assert!(out.get("error").is_none(), "{} sync: {out}", node.label);
}

pub async fn bids(node: &Node, intent_id: &str) -> Vec<Value> {
    let out = node.rpc_ok("transaction.bids", json!({ "intent_id": intent_id })).await;
    out["bids"].as_array().cloned().unwrap_or_default()
}

pub async fn accept_bid(wanter: &Node, conversation: &str, quote_record_id: &str) {
    sync(wanter, conversation).await;
    let accept =
        wanter.rpc_ok("agreement.accept", json!({ "quote_record_id": quote_record_id })).await;
    assert_eq!(accept["pair"]["state"], "half", "accept response: {accept}");
    let message_id = accept["message_id"].as_str().expect("accept message id");
    assert!(wait_delivered(wanter, message_id).await, "acceptance delivered");
}

pub async fn wait_agreed_both(
    a: &Node,
    z: &Node,
    conversation: &str,
    quote_record_id: &str,
    secs: u64,
) -> bool {
    wait_until(Duration::from_secs(secs), || async {
        sync(a, conversation).await;
        sync(z, conversation).await;
        let a_row = a.rpc_ok("agreement.get", json!({ "quote_record_id": quote_record_id })).await;
        let z_row = z.rpc_ok("agreement.get", json!({ "quote_record_id": quote_record_id })).await;
        a_row["state"] == "agreed" && z_row["state"] == "agreed"
    })
    .await
}

pub async fn close_want(node: &Node, intent_id: &str) -> Value {
    node.rpc_ok("transaction.close-want", json!({ "intent_id": intent_id })).await
}
