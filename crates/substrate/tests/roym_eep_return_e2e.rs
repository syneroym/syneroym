#![allow(
    clippy::cognitive_complexity,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    dead_code
)]
//! EEP redemption across two independent substrate nodes: the holder gives
//! an `eep-return`, the issuer delivers and then closes the version.

use std::time::Duration;

use serde_json::{Value, json};
use syneroym_roym_core::transaction::DEFAULT_DATA_USE_NOTICE;

mod common;

use common::{
    roym::{RoymNode as Node, roym_artifacts_present, wait_delivered, wait_until},
    roym_flow::{
        MixedFixture, accept_quote, open_request_conv, send_quote_with, setup_mixed_fixture,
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

fn eep_return_commitment_for(
    giver: &str,
    eep_id: &str,
    eep_record: &str,
    face_minor: i64,
) -> Value {
    json!({
        "giver": giver,
        "resource_kind": "eep",
        "kind": "eep-return",
        "after": [],
        "description": { "lang": "en", "text": "Return the EEP" },
        "declared_value_minor": face_minor,
        "eep": {
            "eep_id": eep_id,
            "version": 1,
            "eep_record": eep_record,
            "face_value_minor": face_minor,
        }
    })
}

fn eep_return_commitment(eep_id: &str, eep_record: &str, face_minor: i64) -> Value {
    eep_return_commitment_for("counterparty", eep_id, eep_record, face_minor)
}

fn fulfilment(giver: &str, text: &str) -> Value {
    json!({
        "giver": giver,
        "resource_kind": "goods-or-service",
        "kind": "fulfilment",
        "after": [],
        "description": { "lang": "en", "text": text },
        "declared_value_minor": 20000,
    })
}

fn quote_terms(commitments: Vec<Value>, scope: &str) -> Value {
    json!({
        "currency": "EUR",
        "commitments": commitments,
        "scope": { "lang": "en", "text": scope },
        "cancellation_terms": { "lang": "en", "text": "Cancel 24h prior" },
        "refund_terms": { "lang": "en", "text": "Full refund if unsatisfactory" },
        "dispute_path": { "lang": "en", "text": "Talk first" }
    })
}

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

fn item_state(list: &Value, side: &str, eep_id: &str) -> String {
    list[side]
        .as_array()
        .and_then(|items| items.iter().find(|i| i["eep_id"] == eep_id))
        .and_then(|i| i["state"].as_str())
        .unwrap_or_default()
        .to_string()
}

fn item_cause(list: &Value, side: &str, eep_id: &str) -> String {
    list[side]
        .as_array()
        .and_then(|items| items.iter().find(|i| i["eep_id"] == eep_id))
        .and_then(|i| i["cause"].as_str())
        .unwrap_or_default()
        .to_string()
}

async fn agreement_state(node: &Node, agreement: &str, commitment_id: &str) -> String {
    let view = node.rpc_ok("agreement.get", json!({ "quote_record_id": agreement })).await;
    view["commitments"]
        .as_array()
        .and_then(|c| c.iter().find(|x| x["commitment_id"] == commitment_id))
        .and_then(|c| c["state"].as_str())
        .unwrap_or_default()
        .to_string()
}

/// A new enquiry in the existing conversation, delivered to the quote author.
async fn new_enquiry(f: &MixedFixture, text: &str) -> String {
    let req = f
        .node_x
        .rpc_ok(
            "enquiry.set",
            json!({
                "conversation": f.conv_x,
                "description": { "lang": "en", "text": text },
                "categories": ["music"],
                "data_use_notice": DEFAULT_DATA_USE_NOTICE,
            }),
        )
        .await;
    let msg = req["message_id"].as_str().unwrap();
    assert!(wait_delivered(&f.node_x, msg).await, "the second enquiry is delivered");
    f.node_y.rpc_ok("transaction.sync", json!({ "conversation": f.conv_y })).await;
    req["record_id"].as_str().unwrap().to_string()
}

/// Y issues an EEP to X in a first deal, and answers the version X holds.
async fn issue_to_holder(f: &MixedFixture) -> (String, String) {
    let terms = quote_terms(
        vec![
            eep_issue_commitment("quote-author", 20000),
            fulfilment("counterparty", "Guitar lesson"),
        ],
        "Lesson paid with an EEP",
    );
    let quote = send_quote_with(
        &f.node_y,
        json!({ "enquiry_record_id": f.req_x, "expires_in_secs": 3600, "terms": terms }),
    )
    .await;
    accept_quote(&f.node_x, &f.conv_x, &quote).await;

    let found = wait_until(Duration::from_secs(120), || async {
        !eep_list(&f.node_x).await["held"].as_array().unwrap_or(&vec![]).is_empty()
    })
    .await;
    assert!(found, "X holds the EEP");
    let held = eep_list(&f.node_x).await;
    let item = &held["held"][0];
    (item["eep_id"].as_str().unwrap().to_string(), item["record_id"].as_str().unwrap().to_string())
}

/// Y quotes the return, and X accepts.
async fn quote_redemption(f: &MixedFixture, eep_id: &str, eep_record: &str) -> String {
    let enquiry = new_enquiry(f, "I want your lesson, and I pay with your promise").await;
    let terms = quote_terms(
        vec![
            eep_return_commitment(eep_id, eep_record, 20000),
            fulfilment("quote-author", "Guitar lesson"),
        ],
        "Redeem the EEP for a lesson",
    );
    send_quote_with(
        &f.node_y,
        json!({ "enquiry_record_id": enquiry, "expires_in_secs": 3600, "terms": terms }),
    )
    .await
}

/// Y quotes the return, X accepts, and the pair forms.
async fn form_redemption(f: &MixedFixture, eep_id: &str, eep_record: &str) -> String {
    let quote = quote_redemption(f, eep_id, eep_record).await;
    accept_quote(&f.node_x, &f.conv_x, &quote).await;

    // The writer files the acceptance, runs its decision and countersigns.
    let formed = wait_until(Duration::from_secs(120), || async {
        f.node_y.rpc_ok("transaction.sync", json!({ "conversation": f.conv_y })).await;
        let view = f.node_y.rpc("agreement.get", json!({ "quote_record_id": quote })).await;
        view["result"]["pair"]["state"] == "complete"
    })
    .await;
    assert!(formed, "Y forms the redemption agreement");
    quote
}

fn held_from(list: &Value, issuer_did: &str) -> Option<(String, String)> {
    list["held"].as_array()?.iter().find(|item| item["issuer_did"] == issuer_did).and_then(|item| {
        Some((item["eep_id"].as_str()?.to_string(), item["record_id"].as_str()?.to_string()))
    })
}

/// One issuer forms an `eep-issue` deal with `holder`, and answers the version
/// the holder now holds.
async fn issue_eep_between(
    author: &Node,
    holder: &Node,
    holder_conv: &str,
    enquiry: &str,
) -> (String, String) {
    let terms = quote_terms(
        vec![
            eep_issue_commitment("quote-author", 20000),
            fulfilment("counterparty", "Guitar lesson"),
        ],
        "Lesson paid with an EEP",
    );
    let quote = send_quote_with(
        author,
        json!({ "enquiry_record_id": enquiry, "expires_in_secs": 3600, "terms": terms }),
    )
    .await;
    accept_quote(holder, holder_conv, &quote).await;
    let issuer = author.owner_did();
    let found = wait_until(Duration::from_secs(120), || async {
        held_from(&eep_list(holder).await, &issuer).is_some()
    })
    .await;
    assert!(found, "the holder receives the EEP");
    held_from(&eep_list(holder).await, &issuer).unwrap()
}

async fn agreement_view(node: &Node, agreement: &str) -> Value {
    node.rpc("agreement.get", json!({ "quote_record_id": agreement })).await
}

async fn wait_for_pair(node: &Node, conversation: &str, agreement: &str) -> bool {
    wait_until(Duration::from_secs(120), || async {
        node.rpc_ok("transaction.sync", json!({ "conversation": conversation })).await;
        agreement_view(node, agreement).await["result"]["pair"]["state"] == "complete"
    })
    .await
}

#[tokio::test]
async fn two_nodes_set_off_two_eeps_in_one_step() {
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let f = setup_mixed_fixture().await;
    publish_offering(&f.node_y).await;
    publish_offering(&f.node_x).await;

    // Y issues one EEP to X, and X issues one to Y.
    let (y_eep, y_record) = issue_to_holder(&f).await;
    let (conv_y2, req_y) = open_request_conv(
        &f.node_y,
        &f.node_x.dids["conversation"],
        "I want your lesson",
        &["music"],
    )
    .await;
    f.node_x.rpc_ok("transaction.sync", json!({ "conversation": f.conv_x })).await;
    let (x_eep, x_record) = issue_eep_between(&f.node_x, &f.node_y, &conv_y2, &req_y).await;

    // Y writes one agreement that returns both promises. G is empty for both.
    let enquiry = new_enquiry(&f, "Let us set off our promises").await;
    let terms = quote_terms(
        vec![
            eep_return_commitment_for("quote-author", &x_eep, &x_record, 20000),
            eep_return_commitment_for("counterparty", &y_eep, &y_record, 20000),
        ],
        "Set off two promises",
    );
    let quote = send_quote_with(
        &f.node_y,
        json!({ "enquiry_record_id": enquiry, "expires_in_secs": 3600, "terms": terms }),
    )
    .await;
    accept_quote(&f.node_x, &f.conv_x, &quote).await;

    let closed = wait_until(Duration::from_secs(180), || async {
        let y = eep_list(&f.node_y).await;
        let x = eep_list(&f.node_x).await;
        item_state(&y, "issued", &y_eep) == "closed"
            && item_state(&y, "held", &x_eep) == "closed"
            && item_state(&x, "issued", &x_eep) == "closed"
            && item_state(&x, "held", &y_eep) == "closed"
    })
    .await;
    assert!(closed, "both promises close in one step");
}

#[tokio::test]
async fn two_nodes_race_two_deals_for_one_eep() {
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let f = setup_mixed_fixture().await;
    publish_offering(&f.node_y).await;
    let (eep_id, eep_record) = issue_to_holder(&f).await;

    // The first redemption claims the version and leaves its lesson open.
    let _first = form_redemption(&f, &eep_id, &eep_record).await;

    // A second redemption of the same version cannot take it.
    let second = quote_redemption(&f, &eep_id, &eep_record).await;
    accept_quote(&f.node_x, &f.conv_x, &second).await;
    let refused = wait_until(Duration::from_secs(180), || async {
        f.node_x.rpc_ok("transaction.sync", json!({ "conversation": f.conv_x })).await;
        let view = agreement_view(&f.node_x, &second).await;
        view["result"]["state"] == "not-formed" && view["result"]["state_reason"] == "eep-claimed"
    })
    .await;
    assert!(refused, "the second redemption ends not-formed with eep-claimed");
}

#[tokio::test]
async fn two_nodes_refuse_a_cancel_of_a_one_way_set_off() {
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let f = setup_mixed_fixture().await;
    publish_offering(&f.node_x).await;

    // X issues an EEP to Y, so the counterparty is the issuer of the EEP the
    // writer returns.
    let (conv_y2, req_y) = open_request_conv(
        &f.node_y,
        &f.node_x.dids["conversation"],
        "I want your lesson",
        &["music"],
    )
    .await;
    f.node_x.rpc_ok("transaction.sync", json!({ "conversation": f.conv_x })).await;
    let (eep_x, rec_x) = issue_eep_between(&f.node_x, &f.node_y, &conv_y2, &req_y).await;

    let enquiry = new_enquiry(&f, "Set off your promise").await;
    let terms = quote_terms(
        vec![eep_return_commitment_for("quote-author", &eep_x, &rec_x, 20000)],
        "Set off one promise",
    );
    let quote = send_quote_with(
        &f.node_y,
        json!({ "enquiry_record_id": enquiry, "expires_in_secs": 3600, "terms": terms }),
    )
    .await;
    accept_quote(&f.node_x, &f.conv_x, &quote).await;
    assert!(wait_for_pair(&f.node_y, &f.conv_y, &quote).await, "the set-off forms");

    // X, the counterparty issuer, resolves. Before Y files its closing card,
    // the writer tries to cancel.
    f.node_x.rpc_ok("transaction.sync", json!({ "conversation": f.conv_x })).await;
    let cancel = f
        .node_y
        .rpc("agreement.cancel", json!({ "agreement": quote, "reason": "cannot-deliver" }))
        .await;
    assert_eq!(
        cancel["error"]["message"], "eep-return-to-counterparty",
        "the writer cannot cancel a one-way set-off: {cancel}"
    );
}

#[tokio::test]
async fn two_nodes_redeem_and_close_the_eep() {
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let f = setup_mixed_fixture().await;
    publish_offering(&f.node_y).await;
    let (eep_id, eep_record) = issue_to_holder(&f).await;
    let quote = form_redemption(&f, &eep_id, &eep_record).await;

    // The issuer gives the lesson, and the holder confirms it.
    let y_half = f
        .node_y
        .rpc_ok("fulfilment.sign", json!({ "agreement": quote, "commitment_id": "c2" }))
        .await;
    let y_msg = y_half["message_id"].as_str().unwrap();
    assert!(wait_delivered(&f.node_y, y_msg).await, "Y's giver half is delivered");
    f.node_x.rpc_ok("transaction.sync", json!({ "conversation": f.conv_x })).await;
    let x_half = f
        .node_x
        .rpc_ok("fulfilment.sign", json!({ "agreement": quote, "commitment_id": "c2" }))
        .await;
    let x_msg = x_half["message_id"].as_str().unwrap();
    assert!(wait_delivered(&f.node_x, x_msg).await, "X's receiver half is delivered");
    f.node_y.rpc_ok("transaction.sync", json!({ "conversation": f.conv_y })).await;

    let closed = wait_until(Duration::from_secs(180), || async {
        let y = eep_list(&f.node_y).await;
        let x = eep_list(&f.node_x).await;
        item_state(&y, "issued", &eep_id) == "closed" && item_state(&x, "held", &eep_id) == "closed"
    })
    .await;
    assert!(closed, "both wallets show the EEP closed");
    let y = eep_list(&f.node_y).await;
    assert_eq!(item_cause(&y, "issued", &eep_id), "returned");
    assert_eq!(agreement_state(&f.node_y, &quote, "c1").await, "closed");
}
