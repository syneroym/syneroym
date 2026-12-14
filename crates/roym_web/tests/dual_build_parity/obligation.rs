//! The obligation service's dual-build parity.

use serde_json::{Value, json};
use syneroym_roym_core::{dual_build, eep, record::Envelope, services};
use syneroym_rpc::{AuthLevel, CALL_RETRY_LATER_RPC_CODE, CallerContext};

use super::{
    fixtures::{both_rpc, enrol_signing, env, peer_did, sign_as_peer, wall_now, wire_invoke_with},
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

    // Both wallets now list one issued EEP, in the same state. The item
    // carries the envelope's record id and its cause kind, so the two lists
    // are the same only when the two builds signed the same payload.
    let (wasm, native) = both_rpc(&h, "eep.list", json!({})).await;
    assert_eq!(wasm, native);
    for build in [&wasm, &native] {
        assert_eq!(build["result"]["issued"][0]["state"], "live");
        assert_eq!(build["result"]["issued"][0]["revocation"], "unknown");
        assert_eq!(build["result"]["issued"][0]["face_value_minor"], 20_000);
        assert_eq!(build["result"]["issued"][0]["cause"], "issued");
        assert!(
            build["result"]["issued"][0]["record_id"]
                .as_str()
                .is_some_and(|id| id.starts_with("rec_"))
        );
    }
    assert_eq!(wasm["result"]["issued"][0]["eep_id"], native["result"]["issued"][0]["eep_id"]);
}

#[tokio::test]
async fn both_builds_receive_acknowledge_and_import_the_same_rows() {
    let h = harness().await;
    enrol_signing(&h, "obligation").await;
    let holder = peer_did();

    // Both builds issue their own copy for the peer, then one build's
    // bundle is imported into both, so both stores hold the same version.
    let params = issue_params(&holder);
    let (wasm_issue, native_issue) =
        h.local_invoke(services::OBLIGATION, &env("obligation.issue", params)).await;
    let wasm_envelope = wasm_issue["result"]["envelope"].as_str().expect("wasm envelope");
    assert!(native_issue["result"]["envelope"].is_string());
    let (wasm_export, _) =
        h.local_invoke(services::OBLIGATION, &env("obligation.export", json!({}))).await;
    let bundle = wasm_export["result"].clone();

    let import = env("obligation.import", json!({ "bundle": bundle }));
    let (wasm_import, native_import) = h.local_invoke(services::OBLIGATION, &import).await;
    assert_eq!(wasm_import, native_import, "import: {wasm_import} / {native_import}");

    // The peer acknowledges the imported version; both issuer stores take it.
    let version = Envelope::from_json(wasm_envelope).unwrap();
    let record_id = version.record_id().unwrap();
    let ack = sign_as_peer(
        "eep-acknowledgement",
        1,
        &record_id,
        json!({
            "acknowledges": record_id,
            "record_type": "eep",
            "eep_id": version.payload["eep_id"],
            "version": 1,
            "issuer_did": h.owner_did,
            "holder_did": holder,
        }),
        None,
        wall_now(),
    );
    let acknowledge =
        env("obligation.acknowledge", json!({ "acknowledgements": [ack], "versions": [] }));
    let (wasm_ack, native_ack) = h.local_invoke(services::OBLIGATION, &acknowledge).await;
    assert_eq!(wasm_ack, native_ack, "acknowledge: {wasm_ack} / {native_ack}");
    assert_eq!(wasm_ack["result"], json!({}));

    // A version this installation did not issue is received and queued in
    // both builds. The peer is the issuer and this node's owner is holder.
    let at = wall_now();
    let agreement = "rec_parity_received";
    let eep_id =
        eep::eep_id(&holder, &eep::Origin::Issued { agreement, commitment_id: "c1" }).unwrap();
    let expires_at = at + eep::MIN_EEP_LIFE_SECS;
    let received = sign_as_peer(
        "eep",
        1,
        &eep_id,
        json!({
            "eep_id": eep_id,
            "version": 1,
            "prior": null,
            "status": "live",
            "issuer_did": holder,
            "holder_did": h.owner_did,
            "issuer_address": "did:key:zPeerObligation",
            "currency": "INR",
            "face_value_minor": 20_000,
            "expires_at_secs": expires_at,
            "transferable": true,
            "cause": { "kind": "issued", "agreement": agreement, "commitment_id": "c1" },
        }),
        Some(expires_at),
        at,
    );
    let receive = env("obligation.receive", json!({ "envelope": received }));
    let (wasm_receive, native_receive) = h.local_invoke(services::OBLIGATION, &receive).await;
    assert_eq!(wasm_receive, native_receive, "receive: {wasm_receive} / {native_receive}");
    assert_eq!(wasm_receive["result"]["verified"], true);
    assert_eq!(wasm_receive["result"]["revocation"], "unknown");
}

fn parse_wire_refusal(resp: &Value) -> Value {
    let msg = resp["error"]["message"].as_str().expect("error message");
    let inner = if let Some(rest) = msg.strip_prefix("component returned error: ") {
        serde_json::from_str::<String>(rest).expect("quoted guest error JSON")
    } else if let Some(rest) = msg.strip_prefix("Internal error: ") {
        rest.to_string()
    } else if msg.starts_with('{') {
        msg.to_string()
    } else {
        panic!("unexpected wire refusal wrapper: {msg}");
    };
    serde_json::from_str(&inner).expect("inner JSON-RPC response")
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

    let (wasm, native) = super::fixtures::wire_invoke_with(
        &h,
        services::OBLIGATION,
        &env("obligation.holdings", json!({ "request": "r" })),
        h.caller(),
    )
    .await;
    assert_eq!(wasm["error"]["code"], -32603);
    assert_eq!(native["error"]["code"], -32603);
    let wasm_inner = parse_wire_refusal(&wasm);
    let native_inner = parse_wire_refusal(&native);
    assert_eq!(wasm_inner["error"]["code"], -32602);
    assert_eq!(wasm_inner["error"]["message"], "not-built");
    assert_eq!(wasm_inner, native_inner);

    // Malformed demand and split requests are wire refusals in both builds.
    for (method, params) in [
        ("obligation.demand", json!({ "demand": "junk", "version": "junk" })),
        ("obligation.split", json!({ "request": "junk", "version": "junk" })),
    ] {
        let (wasm, native) = super::fixtures::wire_invoke_with(
            &h,
            services::OBLIGATION,
            &env(method, params),
            h.caller(),
        )
        .await;
        assert_eq!(wasm["error"]["code"], -32603, "{method}");
        assert_eq!(native["error"]["code"], -32603, "{method}");
        let wasm_inner = parse_wire_refusal(&wasm);
        let native_inner = parse_wire_refusal(&native);
        assert_eq!(wasm_inner["error"]["message"], "eep-invalid", "{method}");
        assert_eq!(wasm_inner, native_inner, "{method}");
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
        assert_eq!(wasm["error"]["code"], -32603, "{method}");
        assert_eq!(native["error"]["code"], -32603, "{method}");
        let wasm_inner = parse_wire_refusal(&wasm);
        let native_inner = parse_wire_refusal(&native);
        assert_eq!(wasm_inner["error"]["code"], -32013, "{method}");
        assert_eq!(wasm_inner, native_inner, "{method}");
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

#[tokio::test]
async fn both_builds_return_the_retry_later_rpc_code_when_rate_limited() {
    assert_eq!(CALL_RETRY_LATER_RPC_CODE, dual_build::CALL_RETRY_LATER_RPC_CODE);
    let h = harness().await;
    let params = json!({ "acknowledgements": [], "versions": [] });
    let rate_caller =
        CallerContext::verified("did:key:zRateLimitParity", AuthLevel::Delegated, vec![]);
    for _ in 0..60 {
        let (wasm, native) = wire_invoke_with(
            &h,
            services::OBLIGATION,
            &env("obligation.acknowledge", params.clone()),
            rate_caller.clone(),
        )
        .await;
        assert!(wasm["result"].is_object(), "wasm: {wasm}");
        assert!(native["result"].is_object(), "native: {native}");
    }
    let (wasm, native) = wire_invoke_with(
        &h,
        services::OBLIGATION,
        &env("obligation.acknowledge", params),
        rate_caller,
    )
    .await;
    assert_eq!(wasm["error"]["code"], CALL_RETRY_LATER_RPC_CODE);
    assert_eq!(native["error"]["code"], CALL_RETRY_LATER_RPC_CODE);
    let wasm_inner = parse_wire_refusal(&wasm);
    let native_inner = parse_wire_refusal(&native);
    assert_eq!(wasm_inner["error"]["code"], CALL_RETRY_LATER_RPC_CODE);
    assert_eq!(wasm_inner["error"]["message"], "rate-limited");
    assert_eq!(wasm_inner, native_inner);
}
