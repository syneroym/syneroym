#![allow(
    clippy::cognitive_complexity,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    dead_code
)]
//! Split, holdings recovery after holder wipe, and restore catch-up over the
//! wire across two real substrate nodes.

use std::time::Duration;

use serde_json::{Value, json};
use syneroym_identity::{Identity, substrate};
use syneroym_sdk::SyneroymClient;
use tokio::time;

mod common;

use common::{
    conversation_fixture::publish_master_anchor,
    roym::{RoymNode as Node, fast_conversation_role, roym_artifacts_present, wait_until},
    roym_flow::{
        issue_eep_to_holder, open_request_conv, publish_offering, quote_author_conv_for,
        request_record_on_quote_author, setup_mixed_fixture,
    },
};

const OBLIGATION_INTERFACE: &str = "syneroym-roym:obligation/api@0.1.0";

fn section_row(bundle: &Value, section: &str, prefix: &str) -> Value {
    bundle["sections"][section]
        .as_array()
        .expect("bundle section array")
        .iter()
        .find(|row| row["id"].as_str().is_some_and(|id| id.starts_with(prefix)))
        .cloned()
        .unwrap_or_else(|| panic!("expected row starting {prefix} in {section}"))
}

#[tokio::test]
async fn two_nodes_split_round_trip() {
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let f = setup_mixed_fixture().await;
    publish_offering(&f.node_y).await;
    let (eep_id, _) = issue_eep_to_holder(&f.node_y, &f.node_x, &f.req_x, &f.conv_x).await;

    let req = f
        .node_x
        .rpc_ok(
            "split.request",
            json!({ "eep_id": eep_id, "version": 1, "parts": [8_000, 12_000] }),
        )
        .await;
    assert!(req["record_id"].as_str().is_some_and(|id| id.starts_with("rec_")));

    let ok = wait_until(Duration::from_secs(180), || async {
        let list = f.node_x.rpc_ok("eep.list", json!({})).await;
        let held = list["held"].as_array().cloned().unwrap_or_default();
        let parent = held.iter().find(|e| e["eep_id"] == eep_id);
        let live_parts =
            held.iter().filter(|e| e["cause"] == "split-part" && e["state"] == "live").count();
        parent.is_some_and(|p| p["state"] == "closed" && p["cause"] == "split") && live_parts == 2
    })
    .await;
    if !ok {
        let x_list = f.node_x.rpc_ok("eep.list", json!({})).await;
        let y_list = f.node_y.rpc_ok("eep.list", json!({})).await;
        let x_box = f
            .node_x
            .node
            .as_ref()
            .unwrap()
            .substrate_client
            .proxy_outbox(f.node_x.dids["obligation"].clone())
            .await;
        let y_box = f
            .node_y
            .node
            .as_ref()
            .unwrap()
            .substrate_client
            .proxy_outbox(f.node_y.dids["obligation"].clone())
            .await;
        panic!(
            "split round-trip \
             incomplete:\nx_list={x_list}\ny_list={y_list}\nx_box={x_box:?}\ny_box={y_box:?}"
        );
    }

    assert!(
        wait_until(Duration::from_secs(150), || async {
            let list = f.node_y.rpc_ok("eep.list", json!({})).await;
            let issued = list["issued"].as_array().cloned().unwrap_or_default();
            let acked_parts = issued
                .iter()
                .filter(|e| {
                    e["cause"] == "split-part" && e["acknowledgement"]["state"] == "received"
                })
                .count();
            acked_parts == 2
        })
        .await,
        "issuer receives acknowledgements for both split parts"
    );
}

#[tokio::test]
async fn two_nodes_holdings_restores_held_eeps_after_holder_wipe() {
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    // Boot issuer first so its shared HTTP registry stays alive across the
    // holder's restart after wipe.
    let dir_issuer = tempfile::tempdir().unwrap();
    let dir_holder = tempfile::tempdir().unwrap();
    let owner_issuer = Identity::generate().unwrap();
    let owner_holder = Identity::generate().unwrap();
    let issuer_did = substrate::derive_did_key(&owner_issuer.public_key());

    let mut issuer = Node::boot(
        "node-issuer",
        dir_issuer.path().to_path_buf(),
        None,
        owner_issuer,
        fast_conversation_role(3600),
    )
    .await;
    let shared_registry = issuer.registry_url.clone();
    issuer.full_bring_up().await;

    let mut holder = Node::boot(
        "node-holder",
        dir_holder.path().to_path_buf(),
        Some(shared_registry),
        owner_holder,
        fast_conversation_role(3600),
    )
    .await;
    holder.full_bring_up().await;

    let issuer_conv_did = issuer.dids["conversation"].clone();
    let holder_conv_did = holder.dids["conversation"].clone();
    issuer
        .rpc_ok(
            "profile.set",
            json!({ "display_name": "Issuer", "conversation_address": issuer_conv_did, "lang": "en" }),
        )
        .await;
    holder
        .rpc_ok(
            "profile.set",
            json!({ "display_name": "Holder", "conversation_address": holder_conv_did, "lang": "en" }),
        )
        .await;

    publish_offering(&issuer).await;
    let (conv_h, _) = open_request_conv(
        &holder,
        &issuer_conv_did,
        "Exchange skills and materials",
        &["gardening"],
    )
    .await;
    let conv_i = quote_author_conv_for(&issuer, &holder_conv_did).await;
    let req_h = request_record_on_quote_author(&issuer, &conv_i).await;
    let (eep_id, _) = issue_eep_to_holder(&issuer, &holder, &req_h, &conv_h).await;
    let issuer_address = issuer.dids["obligation"].clone();

    // Wipe the holder's obligation store, restart the node, and re-enrol
    // signing keys (since wiping obligation removes its delegation cert).
    holder.stop(Some("obligation")).await;
    holder.resume(None).await;
    holder.enrol_signing().await;
    let wiped_list = holder.rpc_ok("eep.list", json!({})).await;
    assert_eq!(wiped_list["held"], json!([]));

    let req = holder
        .rpc_ok(
            "holdings.request",
            json!({ "issuer_did": issuer_did, "issuer_address": issuer_address }),
        )
        .await;
    assert!(req["record_id"].as_str().is_some_and(|id| id.starts_with("rec_")));

    assert!(
        wait_until(Duration::from_secs(180), || async {
            let list = holder.rpc_ok("eep.list", json!({})).await;
            list["held"].as_array().is_some_and(|held| {
                held.iter().any(|e| e["eep_id"] == eep_id && e["state"] == "live")
            })
        })
        .await,
        "holder restores held EEP after holdings.request"
    );
}

#[tokio::test]
async fn two_nodes_catch_up_restores_issued_eep_when_issuer_imports_older_bundle() {
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let mut f = setup_mixed_fixture().await;
    publish_offering(&f.node_y).await;

    // 1. Export an older bundle before the EEP exists, then let 2s pass so the
    //    issued record sits strictly between backup_at and restored_at.
    let older_bundle = f.node_y.rpc_ok("obligation.export", json!({})).await;
    time::sleep(Duration::from_secs(2)).await;

    let (eep_id, _) = issue_eep_to_holder(&f.node_y, &f.node_x, &f.req_x, &f.conv_x).await;
    let holder_bundle = f.node_x.rpc_ok("obligation.export", json!({})).await;
    let version_env = section_row(&holder_bundle, "held", &format!("held:{eep_id}:1"))["payload"]
        ["envelope"]
        .as_str()
        .unwrap()
        .to_string();
    let ack_env = section_row(&holder_bundle, "held", "ack:")["payload"]["ack_envelope"]
        .as_str()
        .unwrap()
        .to_string();
    time::sleep(Duration::from_secs(2)).await;

    // 2. Issuer wipes obligation state and imports the older bundle, publishing the
    //    issuer owner's revocation anchor so Rule 4 gets a known answer.
    let issuer_obl = f.node_y.dids["obligation"].clone();
    let registry_url = f.node_x.node.as_ref().unwrap().registry_url().to_string();
    publish_master_anchor(&f.owner_y_did, &f.node_y.owner, &registry_url).await;
    f.node_y.stop(Some("obligation")).await;
    f.node_y.resume(None).await;
    f.node_y.rpc_ok("obligation.import", json!({ "bundle": older_bundle })).await;
    let before = f.node_y.rpc_ok("eep.list", json!({})).await;
    assert_eq!(before["issued"], json!([]));

    // 3. Holder sends its acknowledgement with the version envelope over QUIC.
    let frame = json!({
        "method": "obligation.acknowledge",
        "params": {
            "acknowledgements": [ack_env],
            "versions": [version_env],
        },
    })
    .to_string();
    let mut client =
        SyneroymClient::new_with_identity(issuer_obl, registry_url, Identity::generate().unwrap())
            .with_registry_dht(false);
    client.connect().await.expect("client connect to issuer");
    let ack_resp = client
        .request(OBLIGATION_INTERFACE, "invoke", json!([frame]))
        .await
        .expect("acknowledge over wire succeeds");
    let _ = client.shutdown().await;
    let body: Value =
        serde_json::from_str(ack_resp.result.as_str().expect("json payload")).unwrap();
    assert!(body.get("error").is_none(), "unexpected wire error: {body}");

    let after = f.node_y.rpc_ok("eep.list", json!({})).await;
    let issued = after["issued"].as_array().cloned().unwrap_or_default();
    assert_eq!(issued.len(), 1);
    assert_eq!(issued[0]["eep_id"], eep_id);
    assert_eq!(issued[0]["acknowledgement"]["state"], "received");
}
