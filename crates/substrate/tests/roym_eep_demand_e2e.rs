#![allow(
    clippy::cognitive_complexity,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    dead_code
)]
//! A demand across two independent substrate nodes: the issuer answers it
//! with a person's decline and with a quote, and receives it after being
//! offline.

use std::time::Duration;

use serde_json::{Value, json};

mod common;

use common::{
    roym::{RoymNode as Node, roym_artifacts_present, wait_until},
    roym_flow::{
        MixedFixture, accept_quote, offering_envelope, send_quote_with, setup_mixed_fixture,
    },
};

const EEP_LIFE_SECS: u64 = 365 * 24 * 60 * 60;

fn eep_issue_commitment(giver: &str, face_minor: i64) -> Value {
    json!({
        "giver": giver,
        "resource_kind": "eep",
        "kind": "eep-issue",
        "after": [],
        "description": { "lang": "en", "text": "EEP" },
        "declared_value_minor": face_minor,
        "eep": {
            "face_value_minor": face_minor,
            "expires_in_secs": EEP_LIFE_SECS,
            "transferable": true,
        }
    })
}

fn fulfilment(giver: &str, amount_minor: i64) -> Value {
    json!({
        "giver": giver,
        "resource_kind": "goods-or-service",
        "kind": "fulfilment",
        "after": [],
        "description": { "lang": "en", "text": "Guitar lesson" },
        "declared_value_minor": amount_minor,
    })
}

fn quote_terms(first: Value, second: Value, intent_id: Option<&str>) -> Value {
    json!({
        "currency": "EUR",
        "commitments": [first, second],
        "intent_id": intent_id,
        "scope": { "lang": "en", "text": "Lesson paid with an EEP" },
        "cancellation_terms": { "lang": "en", "text": "Cancel 24h prior" },
        "refund_terms": { "lang": "en", "text": "Full refund if unsatisfactory" },
        "dispute_path": { "lang": "en", "text": "Talk first" }
    })
}

/// Y publishes one offering and returns its intent id.
async fn publish_offering(node: &Node) -> String {
    let offering = node
        .rpc_ok(
            "intent.set",
            json!({
                "title": "Guitar lessons",
                "summary": "Weekly lessons",
                "lang": "en",
                "categories": ["music"],
                "shop_address": node.dids["catalog"],
                "price": { "currency": "EUR", "model": "fixed", "amount_minor": 20000, "tax_included": true },
                "accepts": [{ "kind": "currency", "payee": "Guitar teacher" }]
            }),
        )
        .await;
    offering["intent_id"].as_str().unwrap().to_string()
}

/// The issuer gives the holder an EEP, so the holder has a promise to redeem.
async fn issue_eep_to_holder(f: &MixedFixture) -> (String, String) {
    let terms = quote_terms(
        eep_issue_commitment("quote-author", 20000),
        fulfilment("counterparty", 20000),
        None,
    );
    let quote = send_quote_with(
        &f.node_y,
        json!({ "enquiry_record_id": f.req_x, "expires_in_secs": 3600, "terms": terms }),
    )
    .await;
    accept_quote(&f.node_x, &f.conv_x, &quote).await;
    assert!(
        wait_until(Duration::from_secs(120), || async {
            let list = f.node_x.rpc_ok("eep.list", json!({})).await;
            !list["held"].as_array().unwrap_or(&vec![]).is_empty()
        })
        .await,
        "the holder receives the version"
    );
    let list = f.node_x.rpc_ok("eep.list", json!({})).await;
    let eep_id = list["held"][0]["eep_id"].as_str().unwrap().to_string();
    let record_id = list["held"][0]["record_id"].as_str().unwrap().to_string();
    (eep_id, record_id)
}

async fn send_demand(node: &Node, eep_id: &str, offering: &str) -> Value {
    node.rpc_ok(
        "demand.send",
        json!({
            "eep_id": eep_id,
            "version": 1,
            "intent_envelope": offering,
            "variant_id": null,
            "note": { "lang": "en", "text": "Can I redeem this?" },
            "conversation_address": node.dids["conversation"],
        }),
    )
    .await
}

/// Syncs every direct conversation, so incoming quote cards are filed.
async fn sync_direct_conversations(node: &Node) {
    let list = node.rpc_ok("conversation.list", json!({})).await;
    for conv in list["conversations"].as_array().cloned().unwrap_or_default() {
        if conv["kind"] != "direct" {
            continue;
        }
        let id = conv["id"].as_str().unwrap_or_default();
        let _ = node.rpc("transaction.sync", json!({ "conversation": id, "full": true })).await;
    }
}

async fn sent_demand(node: &Node, record_id: &str) -> Value {
    let list = node.rpc_ok("demand.list", json!({})).await;
    list["sent"]
        .as_array()
        .and_then(|rows| rows.iter().find(|r| r["record_id"] == record_id).cloned())
        .unwrap_or(Value::Null)
}

#[tokio::test]
async fn an_issuer_declines_and_then_quotes_a_demand() {
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let f = setup_mixed_fixture().await;
    let intent_id = publish_offering(&f.node_y).await;
    let (eep_id, eep_record) = issue_eep_to_holder(&f).await;
    let offering = offering_envelope(&f.node_y, &intent_id).await;

    // The holder sends a demand and the issuer lists it.
    let demand = send_demand(&f.node_x, &eep_id, &offering).await;
    let demand_id = demand["record_id"].as_str().unwrap().to_string();
    assert!(
        wait_until(Duration::from_secs(120), || async {
            let list = f.node_y.rpc_ok("demand.list", json!({})).await;
            list["received"][0]["record_id"] == demand_id
        })
        .await,
        "the issuer lists the demand"
    );

    // A person's decline carries a reason and the holder stores it.
    f.node_y
        .rpc_ok(
            "demand.decline",
            json!({
                "record_id": demand_id,
                "reason": { "lang": "en", "text": "Out of stock this week" },
            }),
        )
        .await;
    assert!(
        wait_until(Duration::from_secs(180), || async {
            sent_demand(&f.node_x, &demand_id).await["state"] == "declined"
        })
        .await,
        "the holder reads the decline"
    );
    let got = f.node_x.rpc_ok("demand.get", json!({ "record_id": demand_id })).await;
    assert_eq!(got["answer"]["kind"], "decline");
    assert_eq!(got["answer"]["reason"]["text"], "Out of stock this week");
    assert_eq!(got["answer"]["code"], Value::Null);

    // A new demand after the decline: the issuer answers it with a quote above
    // the listed price, and the holder's wallet shows the price warning.
    let second = send_demand(&f.node_x, &eep_id, &offering).await;
    let second_id = second["record_id"].as_str().unwrap().to_string();
    assert!(
        wait_until(Duration::from_secs(120), || async {
            let list = f.node_y.rpc_ok("demand.list", json!({})).await;
            list["received"]
                .as_array()
                .is_some_and(|rows| rows.iter().any(|r| r["record_id"] == second_id))
        })
        .await,
        "the issuer lists the second demand"
    );
    let terms = quote_terms(
        fulfilment("quote-author", 25000),
        json!({
            "giver": "counterparty",
            "resource_kind": "eep",
            "kind": "eep-return",
            "after": [],
            "description": { "lang": "en", "text": "EEP back" },
            "declared_value_minor": 20000,
            "eep": {
                "eep_id": eep_id,
                "version": 1,
                "eep_record": eep_record,
                "face_value_minor": 20000,
            },
        }),
        Some(&intent_id),
    );
    let _ = send_quote_with(
        &f.node_y,
        json!({ "demand": { "record_id": second_id }, "expires_in_secs": 3600, "terms": terms }),
    )
    .await;
    assert!(
        wait_until(Duration::from_secs(180), || async {
            sync_direct_conversations(&f.node_x).await;
            f.node_x.rpc_ok("demand.get", json!({ "record_id": second_id })).await["state"]
                == "quoted"
        })
        .await,
        "the holder files the quote against its demand"
    );
    let quoted = f.node_x.rpc_ok("demand.get", json!({ "record_id": second_id })).await;
    assert_eq!(quoted["price_check"]["kind"], "above");
    assert_eq!(quoted["price_check"]["listed_minor"], 20000);
    assert_eq!(quoted["price_check"]["declared_minor"], 25000);
}

#[tokio::test]
async fn a_demand_waits_for_an_offline_issuer_and_arrives_when_it_returns() {
    let mut f = setup_mixed_fixture().await;
    let intent_id = publish_offering(&f.node_y).await;
    let (eep_id, _) = issue_eep_to_holder(&f).await;
    let offering = offering_envelope(&f.node_y, &intent_id).await;

    // The issuer is offline while the holder sends.
    f.node_y.stop(None).await;
    let demand = send_demand(&f.node_x, &eep_id, &offering).await;
    let demand_id = demand["record_id"].as_str().unwrap().to_string();
    assert!(
        wait_until(Duration::from_secs(60), || async {
            let got = f.node_x.rpc_ok("demand.get", json!({ "record_id": demand_id })).await;
            got["evidence"]["never_through"] == true
        })
        .await,
        "the holder keeps the demand with no delivery"
    );
    let got = f.node_x.rpc_ok("demand.get", json!({ "record_id": demand_id })).await;
    assert!(got["proofs"].as_array().unwrap_or(&vec![]).is_empty());

    // The issuer comes back and receives it before the answer date.
    f.node_y.resume(None).await;
    assert!(
        wait_until(Duration::from_secs(180), || async {
            let list = f.node_y.rpc_ok("demand.list", json!({})).await;
            list["received"]
                .as_array()
                .is_some_and(|rows| rows.iter().any(|r| r["record_id"] == demand_id))
        })
        .await,
        "the issuer receives the demand after coming back"
    );
}
