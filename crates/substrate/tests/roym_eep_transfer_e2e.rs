#![allow(
    clippy::cognitive_complexity,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    dead_code
)]
//! EEP transfer across three real nodes: the holder endorses, the new holder
//! asks, and the issuer reissues without any person acting after the deal.

use std::time::Duration;

use serde_json::{Value, json};
use syneroym_roym_core::{record::Envelope, transaction::DEFAULT_DATA_USE_NOTICE};

mod common;

use common::{
    conversation_fixture::publish_master_anchor,
    roym::{
        RoymNode as Node, fast_conversation_role, roym_artifacts_present, wait_delivered,
        wait_until,
    },
    roym_flow::{
        MixedFixture, accept_quote, issue_eep_to_holder, publish_offering, send_quote_with,
        setup_mixed_fixture,
    },
};

async fn setup_issuer(registry: String) -> Node {
    let mut issuer = Node::boot(
        "node-i",
        tempfile::tempdir().unwrap().keep(),
        Some(registry),
        syneroym_identity::Identity::generate().unwrap(),
        fast_conversation_role(3600),
    )
    .await;
    issuer.full_bring_up().await;
    let conv = issuer.dids["conversation"].clone();
    issuer
        .rpc_ok(
            "profile.set",
            json!({ "display_name": "I", "conversation_address": conv, "lang": "en" }),
        )
        .await;
    publish_offering(&issuer).await;
    issuer
}

async fn tick_all(f: &MixedFixture, issuer: &Node) {
    let _ = f.node_x.rpc("transaction.drive", json!({})).await;
    let _ = f.node_y.rpc("transaction.drive", json!({})).await;
    let _ =
        f.node_x.rpc("transaction.sync", json!({ "conversation": f.conv_x, "full": true })).await;
    let _ =
        f.node_y.rpc("transaction.sync", json!({ "conversation": f.conv_y, "full": true })).await;
    let _ = f.node_x.rpc("obligation.drive", json!({})).await;
    let _ = f.node_y.rpc("obligation.drive", json!({})).await;
    let _ = issuer.rpc("obligation.drive", json!({})).await;
}

fn transfer_terms(
    eep_id: &str,
    version: u32,
    eep_record: &str,
    issuer_did: &str,
    version_envelope: &str,
    face_minor: i64,
) -> Value {
    json!({
        "currency": "EUR",
        "commitments": [{
            "giver": "quote-author",
            "resource_kind": "eep",
            "kind": "eep-transfer",
            "after": [],
            "description": { "lang": "en", "text": "Pass this EEP" },
            "declared_value_minor": face_minor,
            "eep": {
                "eep_id": eep_id,
                "version": version,
                "eep_record": eep_record,
                "issuer_did": issuer_did,
                "face_value_minor": face_minor,
                "version_envelope": version_envelope,
                "refusals": [],
            },
        }],
        "scope": { "lang": "en", "text": "Pass an EEP" },
        "cancellation_terms": { "lang": "en", "text": "Cancel 24h prior" },
        "refund_terms": { "lang": "en", "text": "Full refund if unsatisfactory" },
        "dispute_path": { "lang": "en", "text": "Talk first" },
    })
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

async fn issue_eep_to_holder_via_third(issuer: &Node, holder: &Node) -> (String, String) {
    let holder_conv_did = holder.dids["conversation"].clone();
    let holder_conv =
        holder.rpc_ok("conversation.open", json!({ "address": issuer.dids["conversation"] })).await;
    let conv_holder = holder_conv["conversation_id"].as_str().unwrap().to_string();
    let req = holder
        .rpc_ok(
            "enquiry.set",
            json!({
                "conversation": conv_holder,
                "description": { "lang": "en", "text": "Please give me an EEP" },
                "categories": ["music"],
                "data_use_notice": DEFAULT_DATA_USE_NOTICE,
            }),
        )
        .await;
    let msg = req["message_id"].as_str().unwrap();
    assert!(wait_delivered(holder, msg).await, "enquiry delivered to issuer");
    issuer.rpc_ok("transaction.sync", json!({ "conversation": issuer_conv_for(issuer, &holder_conv_did).await, "full": true })).await;
    let issuer_conv = issuer_conv_for(issuer, &holder_conv_did).await;
    let thread = issuer.rpc_ok("transaction.thread", json!({ "conversation": issuer_conv })).await;
    let req_rec =
        thread["cards"].as_array().unwrap().iter().find(|c| c["card_type"] == "enquiry").unwrap()
            ["record_id"]
            .as_str()
            .unwrap()
            .to_string();
    issue_eep_to_holder(issuer, holder, &req_rec, &conv_holder).await
}

async fn issuer_conv_for(node: &Node, peer_address: &str) -> String {
    let list = node.rpc_ok("conversation.list", json!({})).await;
    list["conversations"]
        .as_array()
        .and_then(|cs| cs.iter().find(|c| c["peer_address"] == peer_address))
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string()
}

#[tokio::test]
async fn three_nodes_pass_an_eep_and_the_new_holder_holds_it() {
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let f = setup_mixed_fixture().await;
    let issuer = setup_issuer(f.node_x.registry_url.clone()).await;
    let registry = f.node_x.registry_url.clone();
    publish_master_anchor(&f.node_x.owner_did(), &f.node_x.owner, &registry).await;
    publish_master_anchor(&f.node_y.owner_did(), &f.node_y.owner, &registry).await;
    publish_master_anchor(&issuer.owner_did(), &issuer.owner, &registry).await;

    // Issuer I gives an EEP to A (node_x).
    let (eep_id, eep_record) = issue_eep_to_holder_via_third(&issuer, &f.node_x).await;
    let got = f.node_x.rpc_ok("eep.get", json!({ "eep_id": eep_id })).await;
    let latest = &got["latest"];
    let version = latest["version"].as_u64().unwrap() as u32;
    let version_envelope = latest["envelope"].as_str().unwrap().to_string();
    let issuer_did = got["issuer_did"].as_str().map(str::to_string).unwrap_or_else(|| {
        let env = Envelope::from_json(&version_envelope).unwrap();
        env.payload["issuer_did"].as_str().unwrap().to_string()
    });

    // B (node_y) asks A for the EEP in their chat.
    let b_conv_did = f.node_y.dids["conversation"].clone();
    let opened = f.node_x.rpc_ok("conversation.open", json!({ "address": b_conv_did })).await;
    let conv_on_a = opened["conversation_id"].as_str().unwrap().to_string();
    let req = f
        .node_y
        .rpc_ok(
            "enquiry.set",
            json!({
                "conversation": f.conv_y,
                "description": { "lang": "en", "text": "Please pass me that EEP" },
                "categories": ["music"],
                "data_use_notice": DEFAULT_DATA_USE_NOTICE,
            }),
        )
        .await;
    let msg = req["message_id"].as_str().unwrap();
    assert!(wait_delivered(&f.node_y, msg).await, "B's enquiry delivered");
    let _ = conv_on_a;
    let conv_for_b = f.node_y.rpc_ok("conversation.list", json!({})).await;
    let _ = conv_for_b;
    // Sync the B->A chat on A. The fixture chat conv_x goes A->B; the new
    // enquiry is in the conversation A opened to B, which is conv_x on A.
    let _ = f
        .node_x
        .rpc_ok("transaction.sync", json!({ "conversation": f.conv_x, "full": true }))
        .await;
    let a_thread = f.node_x.rpc_ok("transaction.thread", json!({ "conversation": f.conv_x })).await;
    let req_on_a = a_thread["cards"]
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .find(|c| c["card_type"] == "enquiry")
        .unwrap()["record_id"]
        .as_str()
        .unwrap()
        .to_string();

    let terms =
        transfer_terms(&eep_id, version, &eep_record, &issuer_did, &version_envelope, 20000);
    let quote = send_quote_with(
        &f.node_x,
        json!({ "enquiry_record_id": req_on_a, "expires_in_secs": 3600, "terms": terms }),
    )
    .await;
    accept_quote(&f.node_y, &f.conv_y, &quote).await;

    let reissued = wait_until(Duration::from_secs(180), || {
        let f = &f;
        let issuer = &issuer;
        let quote2 = quote.clone();
        async move {
            tick_all(f, issuer).await;
            agreement_state(&f.node_x, &quote2).await == "reissued"
        }
    })
    .await;
    assert!(
        reissued,
        "A's transfer reads reissued; state={}",
        agreement_state(&f.node_x, &quote).await
    );

    let held = wait_until(Duration::from_secs(60), || async {
        let list = f.node_y.rpc_ok("eep.list", json!({})).await;
        list["held"].as_array().is_some_and(|items| {
            items.iter().any(|i| {
                i["eep_id"] == eep_id
                    && i["version"] == 2
                    && i["holder_did"] == f.node_y.owner_did()
            })
        })
    })
    .await;
    assert!(held, "B holds version 2");
}
