//! A demand from end to end in both builds: the holder queues it, the issuer
//! stores it or answers it with a coded decline, and both stores agree on the
//! signed payloads.

use serde_json::{Value, json};
use syneroym_roym_core::{
    eep::{self, requests},
    record::{self, Envelope},
    services,
};

use super::{
    fixtures::{both_rpc, enrol_signing, env, peer_did, sign_as_peer, wall_now},
    helpers::harness,
};

fn offering_payload(intent_id: &str) -> Value {
    json!({
        "intent_id": intent_id,
        "kind": "offer",
        "slug": "guitar-lessons",
        "title": "Guitar lessons",
        "summary": "Weekly lessons",
        "lang": "en",
        "categories": ["music"],
        "conversation_address": "did:key:zPeerConversation",
        "shop_address": "did:key:zPeerCatalog",
        "status": "active",
        "price": { "currency": "INR", "model": "fixed", "amount_minor": 20_000, "tax_included": true },
        "accepts": [],
    })
}

/// A live EEP this node issues to the peer, imported into both stores.
fn issued_version(holder: &str) -> Value {
    json!({
        "agreement": "rec_parity_demand_agreement",
        "commitment_id": "c1",
        "holder_did": holder,
        "currency": "INR",
        "face_value_minor": 20_000,
        "expires_in_secs": eep::MIN_EEP_LIFE_SECS,
        "transferable": true,
    })
}

/// A peer-signed demand naming `version` and an offering that does not exist.
fn peer_demand(h: &str, version: &str, holder: &str) -> String {
    let at = wall_now();
    let answer_by = at + requests::REDEMPTION_NOTICE_SECS;
    let env = Envelope::from_json(version).expect("the version envelope");
    let version_record_id = env.record_id().expect("the version record id");
    let payload = env.payload;
    let intent_id = "int_parity_missing";
    sign_as_peer(
        record::RECORD_EEP_DEMAND,
        requests::EEP_DEMAND_VERSION,
        payload["eep_id"].as_str().expect("eep id"),
        json!({
            "eep_id": payload["eep_id"],
            "version": 1,
            "eep_record": version_record_id,
            "issuer_did": h,
            "intent_id": intent_id,
            "intent_record": "rec_parity_missing",
            "variant_id": null,
            "note": null,
            "conversation_address": "did:key:zPeerConversation",
            "reply_to": holder,
            "answer_by_secs": answer_by,
        }),
        Some(answer_by),
        at,
    )
}

/// A peer-signed EEP version that this node holds and may demand against.
fn held_version(h: &str) -> (String, String) {
    let at = wall_now();
    let eep_id = eep::eep_id(
        &peer_did(),
        &eep::Origin::Issued { agreement: "rec_parity_held_agreement", commitment_id: "c1" },
    )
    .unwrap();
    let expires_at = at + eep::MIN_EEP_LIFE_SECS;
    let env = sign_as_peer(
        record::RECORD_EEP,
        eep::EEP_VERSION,
        &eep_id,
        json!({
            "eep_id": eep_id,
            "version": 1,
            "prior": null,
            "status": "live",
            "issuer_did": peer_did(),
            "holder_did": h,
            "issuer_address": "did:key:zPeerObligation",
            "currency": "INR",
            "face_value_minor": 20_000,
            "expires_at_secs": expires_at,
            "transferable": true,
            "cause": { "kind": "issued", "agreement": "rec_parity_held_agreement", "commitment_id": "c1" },
        }),
        Some(expires_at),
        at,
    );
    (eep_id, env)
}

fn payload_of(text: &str) -> Value {
    Envelope::from_json(text).expect("an envelope").payload
}

fn row_with_prefix<'a>(section: &'a Value, prefix: &str) -> &'a Value {
    section
        .as_array()
        .expect("a section array")
        .iter()
        .find(|row| row["id"].as_str().is_some_and(|id| id.starts_with(prefix)))
        .unwrap_or_else(|| panic!("a row starting {prefix}: {section}"))
}

#[tokio::test]
async fn both_builds_send_and_handle_the_same_demand() {
    let h = harness().await;
    enrol_signing(&h, "obligation").await;

    // One issuer-signed version, shared through a bundle.
    let (wasm_issue, native_issue) = h
        .local_invoke(services::OBLIGATION, &env("obligation.issue", issued_version(&peer_did())))
        .await;
    assert!(wasm_issue["result"]["envelope"].is_string(), "{wasm_issue}");
    assert!(native_issue["result"]["envelope"].is_string(), "{native_issue}");
    let issued = wasm_issue["result"]["envelope"].as_str().unwrap().to_string();
    let (wasm_export, _) =
        h.local_invoke(services::OBLIGATION, &env("obligation.export", json!({}))).await;
    let bundle = wasm_export["result"].clone();
    let import = env("obligation.import", json!({ "bundle": bundle }));
    let (wasm_import, native_import) = h.local_invoke(services::OBLIGATION, &import).await;
    assert_eq!(wasm_import, native_import, "import: {wasm_import} / {native_import}");

    // The holder stores a peer-issued version and sends a demand against the
    // peer's offering. Both builds sign the same payload.
    let (eep_id, held) = held_version(&h.owner_did);
    let receive = env("obligation.receive", json!({ "envelope": held }));
    let (wasm_receive, native_receive) = h.local_invoke(services::OBLIGATION, &receive).await;
    assert_eq!(wasm_receive, native_receive, "receive: {wasm_receive} / {native_receive}");
    let intent_id = "int_parity_offering";
    let offering = sign_as_peer(
        record::RECORD_INTENT,
        1,
        intent_id,
        offering_payload(intent_id),
        None,
        wall_now(),
    );
    let send = env(
        "demand.send",
        json!({
            "eep_id": eep_id,
            "version": 1,
            "intent_envelope": offering,
            "variant_id": null,
            "note": { "lang": "en", "text": "Can I redeem this?" },
            "conversation_address": "did:key:zHolderConversation",
        }),
    );
    let (wasm_send, native_send) = h.local_invoke(services::OBLIGATION, &send).await;
    assert!(wasm_send["result"]["record_id"].is_string(), "wasm send: {wasm_send}");
    assert!(native_send["result"]["record_id"].is_string(), "native send: {native_send}");
    let wasm_get = h
        .local_invoke(
            services::OBLIGATION,
            &env("demand.get", json!({ "record_id": wasm_send["result"]["record_id"] })),
        )
        .await
        .0;
    let native_get = h
        .local_invoke(
            services::OBLIGATION,
            &env("demand.get", json!({ "record_id": native_send["result"]["record_id"] })),
        )
        .await
        .1;
    assert_eq!(wasm_get["result"]["state"], "sent");
    assert_eq!(native_get["result"]["state"], "sent");
    assert_eq!(
        payload_of(wasm_get["result"]["demand_envelope"].as_str().unwrap()),
        payload_of(native_get["result"]["demand_envelope"].as_str().unwrap())
    );
    assert_eq!(wasm_get["result"]["answer_by_secs"], native_get["result"]["answer_by_secs"]);

    // The issuer handles a peer's demand for the shared version. The offering
    // it names is gone, so the issuer signs one coded decline in both builds.
    let demand = peer_demand(&h.owner_did, &issued, &peer_did());
    let handled = env("obligation.demand", json!({ "demand": demand, "version": issued }));
    let (wasm_handled, native_handled) = h.local_invoke(services::OBLIGATION, &handled).await;
    assert_eq!(wasm_handled, native_handled, "demand: {wasm_handled} / {native_handled}");
    assert_eq!(wasm_handled["result"], json!({}));

    let (wasm_drive, native_drive) =
        h.local_invoke(services::OBLIGATION, &env("obligation.drive", json!({}))).await;
    assert_eq!(wasm_drive, native_drive, "drive: {wasm_drive} / {native_drive}");
    assert!(wasm_drive["result"].is_object(), "drive failed: {wasm_drive}");

    let (wasm_export, native_export) = both_rpc(&h, "obligation.export", json!({})).await;
    let wasm_decline = row_with_prefix(&wasm_export["result"]["sections"]["eeps"], "decline:");
    let native_decline = row_with_prefix(&native_export["result"]["sections"]["eeps"], "decline:");
    assert_eq!(wasm_decline["payload"]["coded"], true);
    assert_eq!(native_decline["payload"]["coded"], true);
    assert_eq!(wasm_decline["payload"]["state"], "sent");
    assert_eq!(native_decline["payload"]["state"], "sent");
    let wasm_payload =
        payload_of(wasm_decline["payload"]["envelope"].as_str().expect("a decline envelope"));
    let native_payload =
        payload_of(native_decline["payload"]["envelope"].as_str().expect("a decline envelope"));
    assert_eq!(wasm_payload, native_payload);
    assert_eq!(wasm_payload["code"], "offering-withdrawn");
    let demand_record_id = Envelope::from_json(&demand).unwrap().record_id().unwrap();
    assert_eq!(wasm_payload["answers"], demand_record_id);
}
