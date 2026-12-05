#![allow(
    clippy::cognitive_complexity,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    dead_code
)]
//! Agree as listed to one variant, across two independent installations.
//!
//! Node A offers "Cotton kurta" in two sizes. Node B verifies A's envelope and
//! taps size L through `enquiry.set`. With no `transaction.sync` by hand, both
//! nodes reach `agreed` at the size L amount.
//!
//! Skips when the Roym wasm artifacts or the UI bundle are absent
//! (`mise run build:roym`).

use std::time::Duration;

use rustls::crypto::aws_lc_rs;
use serde_json::json;
use syneroym_identity::Identity;
use syneroym_roym_core::transaction;

mod common;

use common::{
    roym::{
        RoymNode as Node, fast_conversation_role, roym_artifacts_present, wait_delivered,
        wait_until,
    },
    roym_flow::offering_envelope,
};

async fn boot_node(label: &'static str, registry: Option<String>) -> Node {
    let dir = tempfile::tempdir().unwrap().keep();
    let owner = Identity::generate().unwrap();
    let mut node = Node::boot(
        label,
        dir,
        registry,
        Identity::from_bytes(&owner.to_bytes()),
        fast_conversation_role(3600),
    )
    .await;
    node.full_bring_up().await;
    node
}

async fn boot_pair() -> (Node, Node) {
    let _ = aws_lc_rs::default_provider().install_default();
    let node_a = boot_node("variant-a", None).await;
    let registry = node_a.registry_url.clone();
    let node_b = boot_node("variant-b", Some(registry)).await;
    (node_a, node_b)
}

async fn set_profiles(node: &Node, label: &str) {
    node.rpc_ok(
        "profile.set",
        json!({
            "display_name": label,
            "conversation_address": node.dids["conversation"],
            "lang": "en",
        }),
    )
    .await;
}

async fn wait_for_agreed(node: &Node, secs: u64) -> bool {
    wait_until(Duration::from_secs(secs), || async {
        let list = node.rpc_ok("agreement.list", json!({})).await;
        list["agreements"]
            .as_array()
            .is_some_and(|rows| rows.iter().any(|row| row["state"] == "agreed"))
    })
    .await
}

/// The one agreement's terms on `node`, once it is agreed.
async fn agreed_terms(node: &Node) -> serde_json::Value {
    let list = node.rpc_ok("agreement.list", json!({})).await;
    let row = list["agreements"]
        .as_array()
        .and_then(|rows| rows.iter().find(|row| row["state"] == "agreed"))
        .expect("an agreed row");
    row["terms"].clone()
}

#[tokio::test]
async fn a_variant_tap_forms_an_agreement_at_the_variant_amount() {
    let _guard = common::serial_guard().await;
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let (node_a, node_b) = boot_pair().await;
    set_profiles(&node_a, "A").await;
    set_profiles(&node_b, "B").await;

    let x_conv = node_a.dids["conversation"].clone();
    let set = node_a
        .rpc_ok(
            "intent.set",
            json!({
                "title": "Cotton kurta",
                "summary": "Handloom cotton.",
                "lang": "en",
                "categories": ["clothing"],
                "conversation_address": x_conv,
                "shop_address": node_a.dids["catalog"],
                "price": { "currency": "EUR", "model": "fixed", "amount_minor": 120000, "tax_included": true },
                "accepts": [{ "kind": "currency", "methods": ["cash"], "payee": "A. Tailor" }],
                "location": { "where": "at-giver", "address_disclosure": "on-agreement" },
                "relationship": { "open_to": "anyone" },
                "acceptance": "instant",
                "not_limited": true,
                "deal_terms": {
                    "cancellation_terms": { "lang": "en", "text": "Free until 24 hours before" },
                    "refund_terms": { "lang": "en", "text": "Full refund" },
                    "dispute_path": { "lang": "en", "text": "Write to us first" },
                    "quote_valid_secs": 3600
                },
                "attributes": [{ "code": "fabric", "value": "cotton" }],
                "variants": [
                    {
                        "variant_id": "size-m",
                        "label": { "lang": "en", "text": "Size M" },
                        "attributes": [{ "code": "size", "value": "m" }],
                        "amount_minor": 120000
                    },
                    {
                        "variant_id": "size-l",
                        "label": { "lang": "en", "text": "Size L" },
                        "attributes": [{ "code": "size", "value": "l" }],
                        "amount_minor": 130000
                    }
                ]
            }),
        )
        .await;
    let intent_id = set["intent_id"].as_str().expect("intent id").to_string();
    let envelope = offering_envelope(&node_a, &intent_id).await;

    let opened = node_b.rpc_ok("conversation.open", json!({ "address": x_conv })).await;
    let conversation = opened["conversation_id"].as_str().expect("conversation").to_string();
    let tap = node_b
        .rpc_ok(
            "enquiry.set",
            json!({
                "conversation": conversation,
                "as_listed": {
                    "envelope": envelope,
                    "variant": "size-l",
                    "valid_for_secs": 3600,
                    "viewed_lang": "en",
                    "viewed_via_mt": false
                },
                "data_use_notice": transaction::DEFAULT_DATA_USE_NOTICE,
            }),
        )
        .await;
    let message_id = tap["message_id"].as_str().expect("message id").to_string();
    assert!(wait_delivered(&node_b, &message_id).await, "the tap was delivered to A");

    assert!(wait_for_agreed(&node_a, 90).await, "A reached agreed");
    assert!(wait_for_agreed(&node_b, 90).await, "B reached agreed");

    for node in [&node_a, &node_b] {
        let terms = agreed_terms(node).await;
        let amounts: Vec<i64> = terms["commitments"]
            .as_array()
            .expect("commitments")
            .iter()
            .map(|c| c["declared_value_minor"].as_i64().expect("amount"))
            .collect();
        assert_eq!(amounts, vec![130000, 130000]);
        assert_eq!(terms["scope"]["text"], "Cotton kurta — Size L");
    }
}
