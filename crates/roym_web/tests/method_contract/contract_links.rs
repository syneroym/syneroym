//! Links on an offering, in both builds: what every verifier checks, and the
//! extra checks the owner's node runs before it signs.

use serde_json::{Value, json};
use syneroym_identity::{Identity, substrate};
use syneroym_roym_core::{
    intent::{self, IntentKind, IntentPayload},
    services,
};
use syneroym_signed_record::{Envelope, RecordDraft};

use super::{
    fixtures::{both_rpc, enrol_signing, env, full_offering_params, set_and_get},
    helpers::{Harness, anon_wire_caller, harness},
};

fn code(value: &Value) -> &str {
    value["error"]["data"]["code"].as_str().unwrap_or("")
}

fn data<'a>(value: &'a Value, key: &str) -> &'a str {
    value["error"]["data"][key].as_str().unwrap_or("")
}

fn own_link(h: &Harness, id: &str) -> String {
    format!("roym:{}/intent/{id}", h.owner_did)
}

fn other_link() -> String {
    "roym:did:key:zOtherOwner/intent/int_other-offering".to_string()
}

fn link(relation: &str, target: &str, hint: Option<&str>) -> Value {
    let mut value = json!({ "relation": relation, "link": target });
    if let Some(hint) = hint {
        value["shop_address"] = json!(hint);
    }
    value
}

async fn save_simple(h: &Harness, slug: &str, status: Option<&str>) -> String {
    let mut params = full_offering_params(slug, &format!("Offering {slug}"));
    if let Some(status) = status {
        params["status"] = json!(status);
    }
    let (id, _, _) = set_and_get(h, params).await;
    id
}

#[tokio::test]
async fn intent_set_takes_links() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let target = save_simple(&h, "linked-target", None).await;

    let mut params = full_offering_params("linking-offering", "Linking offering");
    params["links"] = json!([link("accessory", &own_link(&h, &target), None)]);
    let (id, gw, gn) = set_and_get(&h, params).await;
    assert_eq!(gw, gn);
    let envelope: Value = serde_json::from_str(gw["result"]["envelope"].as_str().unwrap()).unwrap();
    assert_eq!(envelope["payload"]["links"][0]["relation"], "accessory");
    assert_eq!(envelope["payload"]["intent_id"], json!(id));
}

#[tokio::test]
async fn an_offering_with_an_own_link_and_another_persons_link_saves() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let target = save_simple(&h, "mixed-target", None).await;

    let mut params = full_offering_params("mixed-links", "Mixed links");
    params["links"] = json!([
        link("related", &own_link(&h, &target), None),
        link("alternative", &other_link(), Some("did:key:zOtherShop")),
    ]);
    let (_, gw, gn) = set_and_get(&h, params).await;
    assert_eq!(gw, gn, "both builds save an own link and another person's link");
}

#[tokio::test]
async fn an_unknown_relation_is_refused_on_save() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let mut params = full_offering_params("bad-relation", "Bad relation");
    params["links"] = json!([link("sponsored", &other_link(), Some("did:key:zOtherShop"))]);
    let (w, n) = both_rpc(&h, "intent.set", params).await;
    assert_eq!(code(&w), "link-relation");
    assert_eq!(data(&w, "relation"), "sponsored");
    assert_eq!(w, n);
}

#[tokio::test]
async fn a_link_to_a_storefront_is_refused_on_save() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let mut params = full_offering_params("bad-target-kind", "Bad target kind");
    params["links"] =
        json!([link("related", &format!("roym:{}/storefront/main", h.owner_did), None)]);
    let (w, n) = both_rpc(&h, "intent.set", params).await;
    assert_eq!(code(&w), "link-target");
    assert_eq!(w, n);
}

#[tokio::test]
async fn a_link_to_itself_is_refused() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let id = save_simple(&h, "self-link", None).await;
    let mut params = full_offering_params("self-link", "Self link");
    params["links"] = json!([link("related", &own_link(&h, &id), None)]);
    let (w, n) = both_rpc(&h, "intent.set", params).await;
    assert_eq!(code(&w), "link-target");
    assert_eq!(w, n);
}

#[tokio::test]
async fn another_persons_link_needs_a_hint() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let mut params = full_offering_params("no-hint", "No hint");
    params["links"] = json!([link("related", &other_link(), None)]);
    let (w, n) = both_rpc(&h, "intent.set", params).await;
    assert_eq!(code(&w), "link-hint-required");
    assert_eq!(w, n);
}

#[tokio::test]
async fn a_link_to_an_unknown_own_offering_is_refused() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let mut params = full_offering_params("unknown-target", "Unknown target");
    params["links"] = json!([link("related", &own_link(&h, "int_doesnotexist"), None)]);
    let (w, n) = both_rpc(&h, "intent.set", params).await;
    assert_eq!(code(&w), "link-unknown");
    assert_eq!(w, n);
}

#[tokio::test]
async fn an_active_offering_cannot_link_to_a_draft() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let draft = save_simple(&h, "still-draft", Some("draft")).await;
    let mut params = full_offering_params("active-to-draft", "Active to draft");
    params["links"] = json!([link("related", &own_link(&h, &draft), None)]);
    let (w, n) = both_rpc(&h, "intent.set", params).await;
    assert_eq!(code(&w), "link-unknown");
    assert_eq!(w, n);
}

#[tokio::test]
async fn a_draft_may_link_to_a_draft() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let draft = save_simple(&h, "draft-target", Some("draft")).await;
    let mut params = full_offering_params("draft-linker", "Draft linker");
    params["status"] = json!("draft");
    params["links"] = json!([link("related", &own_link(&h, &draft), None)]);
    let (_, gw, gn) = set_and_get(&h, params).await;
    assert_eq!(gw, gn, "a draft may link to a draft");
}

#[tokio::test]
async fn a_malformed_link_is_refused_by_name() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let mut params = full_offering_params("malformed-link", "Malformed link");
    params["links"] = json!([link("related", "not-a-link", None)]);
    let (w, n) = both_rpc(&h, "intent.set", params).await;
    assert_eq!(code(&w), "link-shape");
    assert_eq!(data(&w, "link"), "not-a-link");
    assert_eq!(w, n);
}

#[tokio::test]
async fn shop_resolve_refuses_a_text_that_is_not_a_link() {
    let h = harness().await;
    let (w, n) = h
        .wire_invoke_as(
            services::CATALOG,
            &env("shop.resolve", json!({ "link": "not-a-link" })),
            anon_wire_caller(),
        )
        .await;
    assert_eq!(code(&w), "link-shape");
    assert_eq!(data(&w, "link"), "not-a-link");
    assert_eq!(w, n);
}

#[tokio::test]
async fn withdraw_does_not_run_the_link_checks() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let target = save_simple(&h, "withdrawn-target", None).await;
    let mut params = full_offering_params("withdraw-linker", "Withdraw linker");
    params["links"] = json!([link("related", &own_link(&h, &target), None)]);
    let (id, gw, _) = set_and_get(&h, params).await;
    assert!(gw["result"]["record_id"].is_string());

    // The target is withdrawn first: a link check on withdraw would now
    // refuse to take the linking offering down.
    let (w, n) = both_rpc(&h, "intent.withdraw", json!({ "intent_id": target })).await;
    assert!(w["result"]["record_id"].is_string(), "target withdraw: {w}");
    assert_eq!(w, n);
    let (w, n) = both_rpc(&h, "intent.withdraw", json!({ "intent_id": id })).await;
    assert!(w["result"]["record_id"].is_string(), "linker withdraw: {w}");
    assert_eq!(w, n);
}

/// Signs a payload under its own fresh issuer, so a hand-made record can be
/// checked by `intent.verify` without the node's signing key.
fn sign_own(payload: &IntentPayload) -> String {
    let key = Identity::generate().expect("a key");
    let issuer = substrate::derive_did_key(&key.public_key());
    let mut payload = payload.clone();
    payload.intent_id =
        intent::derive_intent_id(&issuer, payload.kind, &payload.slug).expect("an id");
    let draft = RecordDraft {
        version: intent::INTENT_VERSION,
        record_type: syneroym_roym_core::record::RECORD_INTENT.to_string(),
        subject: payload.intent_id.clone(),
        payload: serde_json::to_value(&payload).expect("a payload"),
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut envelope, bytes) = Envelope::unsigned(draft, issuer, None, 1000).expect("envelope");
    let signature = z32::encode(&key.sign(&bytes).to_bytes());
    envelope.attach_signature(signature).expect("a signature");
    envelope.to_json().expect("json")
}

#[tokio::test]
async fn a_hand_signed_unknown_relation_still_verifies() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let params = full_offering_params("hand-signed-link", "Hand-signed link");
    let (_, gw, _) = set_and_get(&h, params).await;
    let envelope: Value =
        serde_json::from_str(gw["result"]["envelope"].as_str().expect("an envelope")).unwrap();
    let mut payload: IntentPayload =
        serde_json::from_value(envelope["payload"].clone()).expect("a payload");
    payload.links = vec![intent::links::IntentLink {
        relation: "sponsored".to_string(),
        link: other_link(),
        shop_address: Some("did:key:zOtherShop".to_string()),
    }];
    assert_eq!(payload.kind, IntentKind::Offer);
    let hand_signed = sign_own(&payload);

    let (w, n) = both_rpc(&h, "intent.verify", json!({ "envelope": hand_signed })).await;
    assert_eq!(w["result"]["verified"], true, "a newer relation still verifies: {w}");
    assert_eq!(w, n);
}
