//! Shape fixtures for the obligation reads the Hub calls.

use serde_json::{Value, json};
use syneroym_roym_core::{
    eep,
    record::{self, Envelope},
    services,
};

use super::{
    fixtures::{enrol_signing, env, peer_did, sign_as_peer, wall_now},
    helpers::{Harness, harness},
    shapes::{assert_shape, rpc},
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

async fn held_version(h: &Harness) -> String {
    let at = wall_now();
    let eep_id = eep::eep_id(
        &peer_did(),
        &eep::Origin::Issued { agreement: "rec_shape_agreement", commitment_id: "c1" },
    )
    .unwrap();
    let expires_at = at + eep::MIN_EEP_LIFE_SECS;
    let envelope = sign_as_peer(
        record::RECORD_EEP,
        eep::EEP_VERSION,
        &eep_id,
        json!({
            "eep_id": eep_id,
            "version": 1,
            "prior": null,
            "status": "live",
            "issuer_did": peer_did(),
            "holder_did": h.owner_did,
            "issuer_address": "did:key:zPeerObligation",
            "currency": "INR",
            "face_value_minor": 20_000,
            "expires_at_secs": expires_at,
            "transferable": true,
            "cause": { "kind": "issued", "agreement": "rec_shape_agreement", "commitment_id": "c1" },
        }),
        Some(expires_at),
        at,
    );
    let (_, native) = h
        .local_invoke(
            services::OBLIGATION,
            &env("obligation.receive", json!({ "envelope": envelope })),
        )
        .await;
    assert_eq!(native["result"]["verified"], true, "receive: {native}");
    eep_id
}

#[tokio::test]
async fn obligation_read_shapes() {
    let h = harness().await;
    enrol_signing(&h, "obligation").await;
    let eep_id = held_version(&h).await;

    let intent_id = "int_shape_offer";
    let offering = sign_as_peer(
        record::RECORD_INTENT,
        1,
        intent_id,
        offering_payload(intent_id),
        None,
        wall_now(),
    );
    let (_, native) = h
        .local_invoke(
            services::OBLIGATION,
            &env(
                "demand.send",
                json!({
                    "eep_id": eep_id,
                    "version": 1,
                    "intent_envelope": offering,
                    "variant_id": null,
                    "note": null,
                    "conversation_address": "did:key:zHolderConversation",
                }),
            ),
        )
        .await;
    let demand_id = native["result"]["record_id"].as_str().expect("a demand id").to_string();

    let list = rpc(&h, "eep.list", json!({})).await;
    assert_shape("eep_list", &list);

    let demands = rpc(&h, "demand.list", json!({})).await;
    assert_shape("demand_list", &demands);

    let get = rpc(&h, "demand.get", json!({ "record_id": demand_id })).await;
    assert_shape("demand_get", &get);
    let _ = Envelope::from_json(get["demand_envelope"].as_str().expect("an envelope"))
        .expect("the demand envelope parses");
}
