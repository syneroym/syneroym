//! Parity tests for directory compatibility: newer node answers with
//! extra unknown keys, and a remote source running no SynOrg.

use serde_json::{Value, json};

use super::{
    fixtures::*,
    helpers::*,
    trust_harness::{claimed_issuer_did, offering_owner_did},
};

#[tokio::test]
async fn scenario_229_a_newer_node_answer_with_unknown_keys_is_read_parity() {
    let h = harness().await;

    let (aw, an) = both_rpc(&h, "directory.add-source", json!({ "did": "did:key:hNewer" })).await;
    assert_eq!(stripped(&aw), stripped(&an));
    add_trust(&h, "did:key:hNewer").await;
    let issuer = claimed_issuer_did("did:key:hTrustValid");

    let (pw, pn) = both_rpc(&h, "directory.probe-info", json!({ "did": "did:key:hNewer" })).await;
    assert_eq!(stripped(&pw), stripped(&pn));
    assert_eq!(pw["result"]["name"], "Newer Guild");
    assert!(pw["result"].get("extra").is_none(), "extra key must be dropped: {pw}");

    let (fw, fn_res) = both_rpc(&h, "directory.find", json!({})).await;
    let mut w = fw.clone();
    let mut n = fn_res.clone();
    w["result"]["run_id"] = json!("stripped_run_id");
    n["result"]["run_id"] = json!("stripped_run_id");
    assert_eq!(stripped(&w), stripped(&n));
    let outcomes = fw["result"]["outcomes"].as_array().unwrap();
    let outcome = outcomes.iter().find(|o| o["source"] == "did:key:hNewer").unwrap();
    assert_eq!(outcome["verified"], 1, "hit must be stored: {fw}");
    assert_eq!(outcome["error"], Value::Null, "error must be null: {fw}");

    let (cw, cn) = both_rpc(
        &h,
        "directory.check-status",
        json!({ "issuer_did": issuer, "member_did": offering_owner_did() }),
    )
    .await;
    assert_eq!(stripped(&cw), stripped(&cn));
    assert_eq!(cw["result"]["refreshed"], true, "check-status must be refreshed: {cw}");
    assert!(cw["result"].get("extra").is_none(), "extra key must be dropped: {cw}");

    enrol_signing(&h, "catalog").await;
    let (lw, ln) =
        both_rpc(&h, "intent.set", full_offering_params("newer-compat-offering", "Newer offering"))
            .await;
    assert_eq!(stripped(&lw), stripped(&ln));
    let intent_id = lw["result"]["intent_id"].as_str().unwrap();

    let (pub_w, pub_n) = both_rpc(
        &h,
        "directory.publish-to-source",
        json!({ "source": "did:key:hNewer", "intent_id": intent_id }),
    )
    .await;
    assert_eq!(stripped(&pub_w), stripped(&pub_n));
    assert_eq!(pub_w["result"]["intent_id"], intent_id);
    assert!(pub_w["result"]["record_id"].is_string());
    assert!(pub_w["result"].get("receipt").is_none(), "receipt key must be dropped: {pub_w}");
}

#[tokio::test]
async fn scenario_230_a_source_with_no_synorg_is_noted_and_probes_as_null_parity() {
    let h = harness().await;

    let (aw, an) =
        both_rpc(&h, "directory.add-source", json!({ "did": "did:key:hForeignWire2" })).await;
    assert_eq!(stripped(&aw), stripped(&an));
    assert!(
        aw["result"]["probe"].as_str().unwrap().contains("runs no directory"),
        "probe note expected: {aw}"
    );

    let (pw, pn) =
        both_rpc(&h, "directory.probe-info", json!({ "did": "did:key:hForeignWire2" })).await;
    assert_eq!(stripped(&pw), stripped(&pn));
    assert_eq!(pw["result"], Value::Null, "probe-info must answer null: {pw}");
}
