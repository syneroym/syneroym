//! Publishing wants and offerings, and reading the inbox, for the match and
//! notification tests.

use serde_json::{Value, json};

use super::{roym::RoymNode as Node, roym_want::want_params};

pub fn want_payload(
    node: &Node,
    slug: &str,
    category: &str,
    close_at_secs: u64,
    now: u64,
) -> Value {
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

pub async fn publish_want_to(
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

pub fn offering_payload(
    node: &Node,
    slug: &str,
    category: &str,
    title: &str,
    summary: &str,
) -> Value {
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

pub async fn publish_offering_to(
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

pub async fn publish_offering_locally(
    node: &Node,
    slug: &str,
    category: &str,
    title: &str,
    summary: &str,
) -> String {
    publish_locally(node, offering_payload(node, slug, category, title, summary)).await
}

/// Saves the intent and publishes it to the exchange on the same node.
pub async fn publish_locally(node: &Node, intent: Value) -> String {
    let saved = node.rpc_ok("intent.set", intent).await;
    let intent_id = saved["intent_id"].as_str().expect("intent id").to_string();
    let got = node.rpc_ok("intent.get", json!({ "intent_id": intent_id })).await;
    let envelope = got["envelope"].as_str().expect("intent envelope").to_string();
    let published = node.rpc_ok("exchange.publish", json!({ "envelope": envelope })).await;
    assert_eq!(published["intent_id"], intent_id, "local exchange.publish: {published}");
    intent_id
}

pub async fn inbox_items(node: &Node) -> Vec<Value> {
    node.rpc_ok("inbox.list", json!({})).await["items"].as_array().cloned().unwrap_or_default()
}
