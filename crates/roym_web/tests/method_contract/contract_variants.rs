//! Attribute values and variants on `intent.set`, in both builds.

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use syneroym_roym_core::{
    backup::Bundle,
    intent::{self, IntentKind},
    record::RECORD_INTENT,
};
use syneroym_signed_record::{Envelope, RecordDraft};

use super::{
    fixtures::{both_rpc, enrol_signing, is_err, resign_bundle, set_and_get, want_params},
    helpers::{Harness, harness},
};

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).expect("clock").as_secs()
}

fn code(value: &Value) -> &str {
    value["error"]["data"]["code"].as_str().unwrap_or("")
}

fn attribute(value: &Value) -> &str {
    value["error"]["data"]["attribute"].as_str().unwrap_or("")
}

fn variant(value: &Value) -> &str {
    value["error"]["data"]["variant"].as_str().unwrap_or("")
}

/// A small valid offering with one attribute and two variants.
fn offering_params() -> Value {
    json!({
        "slug": "cotton-kurta",
        "lang": "en",
        "title": "Cotton kurta",
        "summary": "Handloom cotton.",
        "categories": ["clothing"],
        "conversation_address": "did:key:zListingOwnerConv",
        "shop_address": "did:key:zRoymcatalog",
        "price": { "currency": "EUR", "model": "fixed", "amount_minor": 1200, "tax_included": true },
        "accepts": [{ "kind": "currency", "methods": ["cash"], "payee": "A. Gardener" }],
        "attributes": [{ "code": "fabric", "value": "cotton" }],
        "variants": [
            {
                "variant_id": "size-m",
                "label": { "lang": "en", "text": "Size M" },
                "attributes": [{ "code": "size", "value": "m" }],
                "amount_minor": 1200
            },
            {
                "variant_id": "size-l",
                "label": { "lang": "en", "text": "Size L" },
                "attributes": [{ "code": "size", "value": "l" }],
                "amount_minor": 1300
            }
        ]
    })
}

fn variant_rows(params: &mut Value, variants: Value) {
    params["variants"] = variants;
}

fn one_variant(id: &str, label: &str, amount: i64) -> Value {
    json!({
        "variant_id": id,
        "label": { "lang": "en", "text": label },
        "amount_minor": amount,
    })
}

async fn set_both(h: &Harness, params: Value) -> (Value, Value) {
    both_rpc(h, "intent.set", params).await
}

#[tokio::test]
async fn intent_set_saves_attributes_and_variants() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let (id, gw, _gn) = set_and_get(&h, offering_params()).await;
    assert!(!id.is_empty());

    let envelope: Value =
        serde_json::from_str(gw["result"]["envelope"].as_str().expect("an envelope")).unwrap();
    assert_eq!(envelope["payload"]["attributes"], json!([{ "code": "fabric", "value": "cotton" }]));
    let variants = envelope["payload"]["variants"].as_array().expect("variants");
    assert_eq!(variants.len(), 2);
    assert_eq!(variants[0]["variant_id"], "size-m");
    assert_eq!(variants[0]["amount_minor"], 1200);
    assert_eq!(variants[1]["variant_id"], "size-l");
    assert_eq!(variants[1]["amount_minor"], 1300);
    assert_eq!(envelope["payload"]["price"]["amount_minor"], 1200);
}

#[tokio::test]
async fn intent_set_answers_each_new_refusal_code() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;

    // attribute-duplicate
    let mut duplicate = offering_params();
    duplicate["attributes"] =
        json!([{ "code": "fabric", "value": "cotton" }, { "code": "fabric", "value": "silk" }]);
    duplicate["variants"] = json!([]);
    let (w, n) = set_both(&h, duplicate).await;
    assert_eq!(code(&w), "attribute-duplicate");
    assert_eq!(attribute(&w), "fabric");
    assert_eq!(w, n);

    // attribute-value
    let mut wrong_type = offering_params();
    wrong_type["attributes"] = json!([{ "code": "fabric", "value": 42 }]);
    wrong_type["variants"] = json!([]);
    let (w, n) = set_both(&h, wrong_type).await;
    assert_eq!(code(&w), "attribute-value");
    assert_eq!(attribute(&w), "fabric");
    assert_eq!(w, n);

    // variants-too-many
    let mut too_many = offering_params();
    let rows: Vec<Value> = (0..33).map(|i| one_variant(&format!("v{i}"), "Size", 1200)).collect();
    variant_rows(&mut too_many, json!(rows));
    let (w, n) = set_both(&h, too_many).await;
    assert_eq!(code(&w), "variants-too-many");
    assert_eq!(w, n);

    // variant-id
    let mut bad_id = offering_params();
    variant_rows(&mut bad_id, json!([one_variant("Bad Id", "Size", 1200)]));
    let (w, n) = set_both(&h, bad_id).await;
    assert_eq!(code(&w), "variant-id");
    assert_eq!(variant(&w), "Bad Id");
    assert_eq!(w, n);

    // variant-label
    let mut bad_label = offering_params();
    variant_rows(&mut bad_label, json!([one_variant("size-m", "", 1200)]));
    let (w, n) = set_both(&h, bad_label).await;
    assert_eq!(code(&w), "variant-label");
    assert_eq!(variant(&w), "size-m");
    assert_eq!(w, n);

    // variant-label-languages
    let mut languages = offering_params();
    languages["translations"] = json!([{ "lang": "hi", "title": "सूती कुर्ता" }]);
    let (w, n) = set_both(&h, languages).await;
    assert_eq!(code(&w), "variant-label-languages");
    assert_eq!(variant(&w), "size-m");
    assert_eq!(w, n);

    // variant-price
    let mut price = offering_params();
    price["price"]["amount_minor"] = json!(1300);
    let (w, n) = set_both(&h, price).await;
    assert_eq!(code(&w), "variant-price");
    assert_eq!(w, n);
}

#[tokio::test]
async fn a_wrong_type_is_refused_on_save_with_its_attribute() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let mut params = offering_params();
    params["attributes"] = json!([{ "code": "fabric", "value": 42 }]);
    params["variants"] = json!([]);

    let (w, n) = set_both(&h, params).await;
    assert_eq!(w["error"]["code"], -32602);
    assert_eq!(code(&w), "attribute-value");
    assert_eq!(attribute(&w), "fabric");
    assert_eq!(w, n);
}

#[tokio::test]
async fn a_want_with_a_wrong_required_value_type_is_refused_on_save() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let now = now_secs();
    let mut want = want_params("typed-want", "Rice", now);
    want["want"]["required_attributes"] = json!([{ "code": "fabric", "value": 42 }]);

    let (w, n) = set_both(&h, want).await;
    assert_eq!(code(&w), "attribute-value");
    assert_eq!(attribute(&w), "fabric");
    assert_eq!(w, n);
}

#[tokio::test]
async fn thirty_two_variants_save() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;

    let mut many = offering_params();
    let rows: Vec<Value> = (0..32).map(|i| one_variant(&format!("v{i}"), "Size", 1200)).collect();
    variant_rows(&mut many, json!(rows));
    many["attributes"] = json!([]);
    let (w, n) = set_both(&h, many).await;
    assert!(w["result"]["intent_id"].is_string(), "{w}");
    assert_eq!(w, n);
}

#[tokio::test]
async fn seventeen_attributes_do_not() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;

    let mut seventeen = offering_params();
    let attributes: Vec<Value> =
        (0..17).map(|i| json!({ "code": format!("a{i}"), "value": "v" })).collect();
    seventeen["attributes"] = json!(attributes);
    seventeen["variants"] = json!([]);
    let (w, _) = set_both(&h, seventeen).await;
    assert_eq!(w["error"]["code"], -32602);
    assert!(
        w["error"]["message"].as_str().unwrap().contains("more than 16 attribute values"),
        "{w}"
    );
}

/// Signs one intent payload with the node owner's key, so a test can store a
/// record that `intent.set` itself would refuse.
fn sign_owner_intent(h: &Harness, payload: Value, now: u64) -> String {
    let intent_id = payload["intent_id"].as_str().expect("intent id").to_string();
    let draft = RecordDraft {
        version: intent::INTENT_VERSION,
        record_type: RECORD_INTENT.to_string(),
        subject: intent_id,
        payload,
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut envelope, bytes) =
        Envelope::unsigned(draft, h.owner_did.clone(), None, now).expect("unsigned");
    let signature = z32::encode(&h.owner.sign(&bytes).to_bytes());
    envelope.attach_signature(signature).expect("signature");
    envelope.to_json().expect("json")
}

fn hand_signed_payload(h: &Harness, slug: &str, attributes: Value) -> Value {
    let intent_id =
        intent::derive_intent_id(&h.owner_did, IntentKind::Offer, slug).expect("intent id");
    json!({
        "intent_id": intent_id,
        "kind": "offer",
        "slug": slug,
        "title": "Cotton kurta",
        "summary": "Handloom cotton.",
        "lang": "en",
        "conversation_address": "did:key:zListingOwnerConv",
        "shop_address": "did:key:zRoymcatalog",
        "status": "active",
        "attributes": attributes
    })
}

#[tokio::test]
async fn a_hand_signed_wrong_type_still_verifies() {
    let h = harness().await;
    let now = now_secs();
    let payload =
        hand_signed_payload(&h, "hand-signed", json!([{ "code": "fabric", "value": 42 }]));
    let envelope = sign_owner_intent(&h, payload, now);

    let (w, n) = both_rpc(&h, "intent.verify", json!({ "envelope": envelope })).await;
    assert_eq!(w["result"]["verified"], true, "{w}");
    assert_eq!(w, n);
}

#[tokio::test]
async fn withdraw_works_for_a_value_the_taxonomy_does_not_know() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let now = now_secs();

    let payload =
        hand_signed_payload(&h, "khadi-kurta", json!([{ "code": "fabric", "value": "khadi" }]));
    let intent_id = payload["intent_id"].as_str().unwrap().to_string();
    let envelope = sign_owner_intent(&h, payload, now);
    let record_id =
        Envelope::from_json(&envelope).expect("envelope").record_id().expect("record id");

    let (exported, _) = both_rpc(&h, "catalog.export", json!({})).await;
    let mut bundle: Bundle = serde_json::from_value(exported["result"].clone()).expect("a bundle");
    let schema = bundle.manifest.sections["intents"].schema_version;
    let rows = vec![json!({
        "id": intent_id,
        "payload": {
            "envelope": envelope,
            "record_id": record_id,
            "intent_id": intent_id,
            "kind": "offer",
            "slug": "khadi-kurta",
            "status": "active",
            "updated_at_secs": now,
            "version_count": 1,
            "image_hashes": []
        }
    })];
    let digest = Bundle::digest(schema, &rows).expect("a digest");
    bundle.sections.insert("intents".to_string(), rows);
    bundle.manifest.sections.insert("intents".to_string(), digest);
    resign_bundle(&mut bundle, &h.owner, now);

    let (imported, _) = both_rpc(&h, "catalog.import", json!({ "bundle": bundle })).await;
    assert!(imported["result"].is_object(), "{imported}");

    let (w, n) = both_rpc(&h, "intent.withdraw", json!({ "intent_id": intent_id })).await;
    assert!(w["result"].is_object(), "withdraw refused: {w}");
    assert_eq!(w, n);
    assert!(!is_err(&w, -32602));
}
