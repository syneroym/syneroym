#![allow(
    clippy::cognitive_complexity,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    dead_code,
    clippy::too_many_lines
)]
//! EEP issue across two independent substrate nodes: the issuer is the
//! counterparty once, and the writer once.

use std::time::Duration;

use serde_json::{Value, json};

mod common;

use common::{
    roym::{RoymNode as Node, roym_artifacts_present, wait_until},
    roym_flow::{accept_quote, send_quote_with, setup_mixed_fixture},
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

fn quote_terms(first: Value, second: Value) -> Value {
    json!({
        "currency": "EUR",
        "commitments": [first, second],
        "scope": { "lang": "en", "text": "Lesson paid with an EEP" },
        "cancellation_terms": { "lang": "en", "text": "Cancel 24h prior" },
        "refund_terms": { "lang": "en", "text": "Full refund if unsatisfactory" },
        "dispute_path": { "lang": "en", "text": "Talk first" }
    })
}

fn fulfilment(giver: &str) -> Value {
    json!({
        "giver": giver,
        "resource_kind": "goods-or-service",
        "kind": "fulfilment",
        "after": [],
        "description": { "lang": "en", "text": "Guitar lesson" },
        "declared_value_minor": 20000,
    })
}

/// An offering priced in the deal's currency, so `can-issue` accepts.
async fn publish_offering(node: &Node) {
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
    assert!(offering["intent_id"].is_string(), "offering: {offering}");
}

async fn eep_list(node: &Node) -> Value {
    node.rpc_ok("eep.list", json!({})).await
}

async fn agreement_state(node: &Node, agreement: &str) -> String {
    let view = node.rpc_ok("agreement.get", json!({ "quote_record_id": agreement })).await;
    view["commitments"]
        .as_array()
        .and_then(|c| c.iter().find(|x| x["commitment_id"] == "c1"))
        .and_then(|c| c["state"].as_str())
        .unwrap_or_default()
        .to_string()
}

#[tokio::test]
async fn the_counterparty_issuer_issues_to_the_writer() {
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let f = setup_mixed_fixture().await;
    publish_offering(&f.node_x).await;

    // X (the counterparty) gives the EEP; Y (the quote author) gives a lesson.
    let terms =
        quote_terms(eep_issue_commitment("counterparty", 20000), fulfilment("quote-author"));
    let quote = send_quote_with(
        &f.node_y,
        json!({ "enquiry_record_id": f.req_x, "expires_in_secs": 3600, "terms": terms }),
    )
    .await;
    accept_quote(&f.node_x, &f.conv_x, &quote).await;

    // The issuer's node reaches the formed agreement when it files Y's
    // countersigned half, and its pass signs version 1 and sends the card.
    assert!(
        wait_until(Duration::from_secs(120), || async {
            !eep_list(&f.node_x).await["issued"].as_array().unwrap_or(&vec![]).is_empty()
        })
        .await,
        "X issues an EEP"
    );
    // The holder-writer files the card and moves its commitment.
    assert!(
        wait_until(Duration::from_secs(120), || async {
            agreement_state(&f.node_y, &quote).await == "issued"
        })
        .await,
        "Y's eep-issue commitment reads issued"
    );
    let y_wallet = eep_list(&f.node_y).await;
    assert_eq!(y_wallet["held"][0]["state"], "live");

    // Y's acknowledgement reaches X, which stores it as `ackin:`; its wallet
    // then shows the acknowledgement as received.
    assert!(
        wait_until(Duration::from_secs(240), || async {
            let wallet = eep_list(&f.node_x).await;
            wallet["issued"][0]["acknowledgement"]["state"] == "received"
        })
        .await,
        "X stores Y's acknowledgement"
    );
}

#[tokio::test]
async fn the_writer_issuer_issues_to_the_counterparty() {
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let f = setup_mixed_fixture().await;
    publish_offering(&f.node_y).await;

    // Y (the quote author and writer) gives the EEP; X accepts it.
    let terms =
        quote_terms(eep_issue_commitment("quote-author", 20000), fulfilment("counterparty"));
    let quote = send_quote_with(
        &f.node_y,
        json!({ "enquiry_record_id": f.req_x, "expires_in_secs": 3600, "terms": terms }),
    )
    .await;
    accept_quote(&f.node_x, &f.conv_x, &quote).await;

    assert!(
        wait_until(Duration::from_secs(120), || async {
            agreement_state(&f.node_y, &quote).await == "issued"
        })
        .await,
        "the writer's eep-issue commitment reads issued"
    );
    assert!(
        wait_until(Duration::from_secs(120), || async {
            let wallet = eep_list(&f.node_x).await;
            !wallet["held"].as_array().unwrap_or(&vec![]).is_empty()
        })
        .await,
        "the counterparty holds the version"
    );
}
