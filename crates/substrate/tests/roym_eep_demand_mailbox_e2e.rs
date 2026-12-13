#![allow(
    clippy::cognitive_complexity,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    dead_code
)]
//! A demand to an issuer behind a mailbox, and the issuer dropping that
//! mailbox: the deposit proof keeps a third party's time, and a direct
//! delivery afterwards is read as "received, no proof".

use std::time::Duration;

use common::{
    roym::{RoymNode as Node, fast_conversation_role, roym_artifacts_present, wait_until},
    roym_flow::{
        issue_eep_to_holder, offering_envelope, publish_offering, send_demand,
        setup_mixed_fixture_with_issuer_mailbox, setup_mixed_fixture_with_short_mailbox,
    },
};
use serde_json::{Value, json};
use syneroym_identity::Identity;

mod common;

async fn boot_verifier(registry_url: &str) -> Node {
    let dir = tempfile::tempdir().unwrap().keep();
    Node::boot_ready(
        "verifier",
        dir,
        Some(registry_url.to_string()),
        Identity::generate().unwrap(),
        fast_conversation_role(3600),
    )
    .await
}

async fn demand_get(node: &Node, record_id: &str) -> Value {
    node.rpc_ok("demand.get", json!({ "record_id": record_id })).await
}

/// Waits until the holder keeps a deposit proof, and checks the evidence the
/// deposit gives on its own.
async fn wait_for_deposit(node: &Node, record_id: &str) -> Value {
    assert!(
        wait_until(Duration::from_secs(180), || async {
            let got = demand_get(node, record_id).await;
            got["evidence"]["stored_proof"] == true && !got["proofs"].as_array().unwrap().is_empty()
        })
        .await,
        "the holder keeps a deposit proof: {:?}",
        demand_get(node, record_id).await
    );
    let deposited = demand_get(node, record_id).await;
    assert_eq!(deposited["evidence"]["stored_proof"], true);
    assert_eq!(deposited["evidence"]["never_through"], false);
    assert_eq!(deposited["evidence"]["direct_delivered"], false);
    deposited
}

/// A fourth identity checks the kept proof against the demand and the version.
async fn check_proof(verifier: &Node, deposited: &Value, proof: &str) -> Value {
    verifier
        .rpc_ok(
            "evidence.verify",
            json!({
                "row": "demand",
                "record": deposited["demand_envelope"],
                "proof": proof,
                "binding": deposited["version_envelope"],
            }),
        )
        .await
}

async fn wait_for_received(issuer: &Node, record_id: &str) {
    assert!(
        wait_until(Duration::from_secs(180), || async {
            let list = issuer.rpc_ok("demand.list", json!({})).await;
            list["received"]
                .as_array()
                .is_some_and(|rows| rows.iter().any(|r| r["record_id"] == record_id))
        })
        .await,
        "the issuer collects the demand from its mailbox"
    );
}

async fn decline_and_wait(issuer: &Node, holder: &Node, record_id: &str) {
    issuer
        .rpc_ok(
            "demand.decline",
            json!({
                "record_id": record_id,
                "reason": { "lang": "en", "text": "Not this week" },
            }),
        )
        .await;
    assert!(
        wait_until(Duration::from_secs(180), || async {
            demand_get(holder, record_id).await["state"] == "declined"
        })
        .await,
        "the holder reads the decline"
    );
}

async fn wait_for_no_route(node: &Node, record_id: &str) {
    assert!(
        wait_until(Duration::from_secs(90), || async {
            let got = demand_get(node, record_id).await;
            got["evidence"]["never_through"] == true && got["proofs"].as_array().unwrap().is_empty()
        })
        .await,
        "the holder keeps the demand with no delivery and no proof"
    );
}

async fn wait_for_direct(node: &Node, record_id: &str) -> Value {
    assert!(
        wait_until(Duration::from_secs(180), || async {
            demand_get(node, record_id).await["state"] == "delivered"
        })
        .await,
        "the issuer receives the demand directly: {:?}",
        demand_get(node, record_id).await
    );
    demand_get(node, record_id).await
}

#[tokio::test]
async fn a_demand_waits_in_the_mailbox_and_survives_the_issuer_dropping_it() {
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let (mut f, mailbox) = setup_mixed_fixture_with_issuer_mailbox().await;
    let verifier = boot_verifier(&f.node_x.registry_url).await;
    let intent_id = publish_offering(&f.node_y).await;
    let (eep_id, _) = issue_eep_to_holder(&f.node_y, &f.node_x, &f.req_x, &f.conv_x).await;
    let offering = offering_envelope(&f.node_y, &intent_id).await;
    let mailbox_did = mailbox.did();

    // The issuer is offline. The holder deposits the demand in its mailbox.
    f.node_y.stop(None).await;
    let demand = send_demand(&f.node_x, &eep_id, &offering).await;
    let demand_id = demand["record_id"].as_str().unwrap().to_string();
    let deposited = wait_for_deposit(&f.node_x, &demand_id).await;
    assert_eq!(deposited["issuer_mailbox"], mailbox_did);

    // A fourth identity checks the proof and learns the stored time.
    let proof = deposited["proofs"][0].as_str().unwrap().to_string();
    let checked = check_proof(&verifier, &deposited, &proof).await;
    assert_eq!(checked["mailbox"], mailbox_did);
    assert!(checked["stored_at_secs"].as_u64().unwrap() > 0);
    assert_eq!(checked["sender_key"], "good");

    // The issuer comes back, collects the demand, and declines it.
    f.node_y.resume(Some(fast_conversation_role(3600))).await;
    wait_for_received(&f.node_y, &demand_id).await;
    decline_and_wait(&f.node_y, &f.node_x, &demand_id).await;

    // The issuer redeploys without a mailbox. The old proof still verifies:
    // it carries the record that named the mailbox.
    f.node_y.stop(None).await;
    f.node_y.mailbox_node_did = None;
    f.node_y.resume(Some(fast_conversation_role(3600))).await;
    let rechecked = check_proof(&verifier, &deposited, &proof).await;
    assert_eq!(rechecked["mailbox"], mailbox_did);

    // With no mailbox and the issuer away, a new demand never gets through.
    f.node_y.stop(None).await;
    let second = send_demand(&f.node_x, &eep_id, &offering).await;
    let second_id = second["record_id"].as_str().unwrap().to_string();
    wait_for_no_route(&f.node_x, &second_id).await;

    // The issuer comes back. The demand arrives directly, so the holder has
    // no third-party time for it.
    f.node_y.resume(Some(fast_conversation_role(3600))).await;
    let direct = wait_for_direct(&f.node_x, &second_id).await;
    assert_eq!(direct["evidence"]["direct_delivered"], true);
    assert_eq!(direct["evidence"]["stored_proof"], false);
    assert_eq!(direct["evidence"]["delivered_receipt"], false);

    mailbox.teardown().await;
    f.node_x.teardown().await;
    f.node_y.teardown().await;
    verifier.teardown().await;
}

#[tokio::test]
async fn a_demand_waiting_in_a_dropped_mailbox_is_retried_directly() {
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    const MAILBOX_TTL_SECS: u64 = 6;
    let (mut f, mailbox) = setup_mixed_fixture_with_short_mailbox(MAILBOX_TTL_SECS).await;
    let verifier = boot_verifier(&f.node_x.registry_url).await;
    let intent_id = publish_offering(&f.node_y).await;
    let (eep_id, _) = issue_eep_to_holder(&f.node_y, &f.node_x, &f.req_x, &f.conv_x).await;
    let offering = offering_envelope(&f.node_y, &intent_id).await;
    let mailbox_did = mailbox.did();

    // The issuer is offline. The holder deposits the demand in its mailbox.
    f.node_y.stop(None).await;
    let demand = send_demand(&f.node_x, &eep_id, &offering).await;
    let demand_id = demand["record_id"].as_str().unwrap().to_string();
    let deposited = wait_for_deposit(&f.node_x, &demand_id).await;
    assert_eq!(deposited["issuer_mailbox"], mailbox_did);
    let proof = deposited["proofs"][0].as_str().unwrap().to_string();
    let checked = check_proof(&verifier, &deposited, &proof).await;
    assert_eq!(checked["mailbox"], mailbox_did);

    // The issuer's record drops the mailbox while the node stays offline. The
    // waiting deposit expires, and the holder keeps its proof.
    f.node_y.mailbox_node_did = None;
    f.node_y.republish_registry().await;
    assert!(
        wait_until(Duration::from_secs(MAILBOX_TTL_SECS * 6), || async {
            let got = demand_get(&f.node_x, &demand_id).await;
            got["evidence"]["stored_proof"] == true && got["evidence"]["direct_delivered"] == false
        })
        .await,
        "the holder keeps the stored proof while the issuer stays away: {:?}",
        demand_get(&f.node_x, &demand_id).await
    );

    // The issuer comes back without a mailbox, so the same demand arrives
    // directly and still carries its stored proof.
    f.node_y.resume(None).await;
    assert!(
        wait_until(Duration::from_secs(240), || async {
            let got = demand_get(&f.node_x, &demand_id).await;
            got["evidence"]["direct_delivered"] == true && got["evidence"]["stored_proof"] == true
        })
        .await,
        "the retried demand goes direct and keeps its proof: {:?}",
        demand_get(&f.node_x, &demand_id).await
    );

    mailbox.teardown().await;
    f.node_x.teardown().await;
    f.node_y.teardown().await;
    verifier.teardown().await;
}
