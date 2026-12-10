//! The obligation service's dual-build parity.

use serde_json::{Value, json};
use syneroym_roym_core::{record::Envelope, services};
use syneroym_rpc::AuthLevel;

use super::{
    fixtures::{both_rpc, enrol_signing, env, peer_did},
    helpers::harness,
};

fn issue_params(holder: &str) -> Value {
    json!({
        "agreement": "rec_parity_agreement",
        "commitment_id": "c1",
        "holder_did": holder,
        "currency": "INR",
        "face_value_minor": 20_000,
        "expires_in_secs": 7 * 24 * 60 * 60,
        "transferable": true,
    })
}

fn envelope_of(value: &Value) -> Envelope {
    Envelope::from_json(value["result"]["envelope"].as_str().expect("an envelope")).unwrap()
}

#[tokio::test]
async fn both_builds_answer_the_same_status_ping_and_empty_wallet() {
    let h = harness().await;
    let (w, n) = both_rpc(&h, "obligation.ping", json!({})).await;
    assert_eq!(w, n);
    let (w, n) = both_rpc(&h, "eep.list", json!({})).await;
    assert_eq!(w, n);
    assert_eq!(w["result"], json!({ "issued": [], "held": [] }));
}

#[tokio::test]
async fn both_builds_issue_the_same_payload_and_sign_nothing_on_a_repeat() {
    let h = harness().await;
    enrol_signing(&h, "obligation").await;
    let holder = peer_did();

    let params = issue_params(&holder);
    let (wasm, native) =
        h.local_invoke(services::OBLIGATION, &env("obligation.issue", params.clone())).await;
    assert!(wasm["result"].is_object(), "wasm issue: {wasm}");
    assert!(native["result"].is_object(), "native issue: {native}");

    // The two builds sign with their own service keys, so the envelopes
    // differ in bytes; the payload they sign must be identical.
    let w = envelope_of(&wasm);
    let n = envelope_of(&native);
    assert_eq!(w.payload, n.payload);
    assert_eq!(w.version, n.version);

    // A repeat returns the stored version in each build.
    let (wasm2, native2) =
        h.local_invoke(services::OBLIGATION, &env("obligation.issue", params)).await;
    assert_eq!(wasm2, wasm, "a repeat returns the stored envelope");
    assert_eq!(native2, native, "a repeat returns the stored envelope");

    // Both wallets now list one issued EEP, in the same state. The record
    // id differs because each build signed with its own service key.
    let (wasm, native) = both_rpc(&h, "eep.list", json!({})).await;
    assert_eq!(wasm, native);
    for build in [&wasm, &native] {
        assert_eq!(build["result"]["issued"][0]["state"], "live");
        assert_eq!(build["result"]["issued"][0]["revocation"], "unknown");
        assert_eq!(build["result"]["issued"][0]["face_value_minor"], 20_000);
    }
    assert_eq!(wasm["result"]["issued"][0]["eep_id"], native["result"]["issued"][0]["eep_id"]);
}

#[tokio::test]
async fn both_builds_refuse_the_same_off_node_calls() {
    let h = harness().await;
    for method in ["obligation.issue", "obligation.receive", "obligation.drive"] {
        let (wasm, native) = super::fixtures::wire_invoke_with(
            &h,
            services::OBLIGATION,
            &env(method, json!({})),
            h.caller(),
        )
        .await;
        assert_eq!(wasm, native, "{method} must refuse identically");
        assert_eq!(wasm["error"]["code"], -32013, "{method}");
    }
}

#[tokio::test]
async fn both_builds_answer_an_empty_acknowledgement_and_refuse_an_anonymous_wire_caller() {
    let h = harness().await;
    let params = json!({ "acknowledgements": [], "versions": [] });
    let (wasm, native) = super::fixtures::wire_invoke_with(
        &h,
        services::OBLIGATION,
        &env("obligation.acknowledge", params.clone()),
        h.caller(),
    )
    .await;
    assert_eq!(wasm, native);
    assert_eq!(wasm["result"], json!({}));

    for method in [
        "obligation.demand",
        "obligation.split",
        "obligation.acknowledge",
        "obligation.holdings",
        "obligation.deliver",
    ] {
        let (wasm, native) = super::fixtures::wire_invoke_as(
            &h,
            services::OBLIGATION,
            &env(method, params.clone()),
            AuthLevel::System,
        )
        .await;
        assert_eq!(wasm, native, "{method} must refuse identically");
        assert_eq!(wasm["error"]["code"], -32013, "{method}");
    }
}

#[tokio::test]
async fn both_builds_export_the_same_bundle_manifest() {
    let h = harness().await;
    enrol_signing(&h, "obligation").await;
    let (wasm, native) = both_rpc(&h, "obligation.export", json!({})).await;
    assert_eq!(wasm["result"]["manifest"], native["result"]["manifest"]);
    assert!(wasm["result"]["manifest_signature"].is_string());
    assert!(native["result"]["manifest_signature"].is_string());
    assert!(wasm["result"]["sections"]["meta"].is_array());
    assert_eq!(wasm["result"]["sections"]["meta"], native["result"]["sections"]["meta"]);
}
