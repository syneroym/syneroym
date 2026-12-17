//! The storefront and `shop.resolve`, in both builds.

use std::time::Duration;

use serde_json::{Value, json};
use syneroym_identity::{Identity, substrate};
use syneroym_roym_core::{
    backup::{Bundle, SectionDigest},
    disclosure::decode_base64url,
    services,
};
use syneroym_signed_record::{Envelope, RecordDraft};

pub(crate) use super::fixtures::{
    both_rpc, enrol_signing, ensure_synorg, env, full_offering_params, is_err, resign_bundle,
    set_and_get, uploaded, wall_now, want_params,
};
use super::{
    fixtures::named,
    helpers::{Harness, anon_wire_caller, harness, harness_with_system_clock},
};

/// `shop.resolve` has no route row, so it is called on `catalog` directly,
/// as another node reaches it.
async fn resolve_call(h: &Harness, params: Value) -> (Value, Value) {
    h.wire_invoke_as(services::CATALOG, &env("shop.resolve", params), anon_wire_caller()).await
}

fn code(value: &Value) -> &str {
    value["error"]["data"]["code"].as_str().unwrap_or("")
}

fn storefront_params(name: &str) -> Value {
    json!({
        "name": name,
        "lang": "en",
        "about": { "lang": "en", "text": "Fresh vegetables" },
        "shop_address": "did:key:zRoymcatalog",
    })
}

async fn save_storefront(h: &Harness, params: Value) -> String {
    let (w, n) = both_rpc(h, "storefront.set", params).await;
    assert!(w["result"]["record_id"].is_string(), "storefront.set wasm: {w}");
    assert_eq!(w, n);
    w["result"]["record_id"].as_str().unwrap().to_string()
}

async fn storefront_envelope(h: &Harness) -> Option<String> {
    let (w, n) = both_rpc(h, "storefront.get", json!({})).await;
    assert_eq!(w, n);
    w["result"]["envelope"].as_str().map(str::to_string)
}

async fn shop_bytes(h: &Harness, hash: &str) -> Result<Vec<u8>, Value> {
    let (w, n) = h
        .wire_invoke_as(
            services::CATALOG,
            &json!({ "method": "shop.image", "params": { "hash": hash, "offset": 0 } }),
            anon_wire_caller(),
        )
        .await;
    assert_eq!(w, n);
    if let Some(error) = w.get("error") {
        return Err(error.clone());
    }
    let text: String = serde_json::from_value(w["result"]["data"].clone()).unwrap();
    Ok(decode_base64url(&text).unwrap())
}

fn image_ref(hash: &str, thumb: &str) -> Value {
    json!({
        "hash": hash,
        "media_type": "image/jpeg",
        "width": 3,
        "height": 2,
        "bytes": 60,
        "thumb_hash": thumb,
    })
}

fn fake_image(n: u32) -> Value {
    image_ref(&format!("{n:064x}"), &format!("{:064x}", n + 1000))
}

fn reseal(bundle: &mut Bundle) {
    let digests: Vec<(String, SectionDigest)> = bundle
        .sections
        .iter()
        .filter_map(|(name, records)| {
            let declared = bundle.manifest.sections.get(name)?;
            Bundle::digest(declared.schema_version, records).ok().map(|d| (name.clone(), d))
        })
        .collect();
    for (name, digest) in digests {
        bundle.manifest.sections.insert(name, digest);
    }
}

/// A storefront signed by a fresh identity, for the checks that need another
/// person's record.
fn other_persons_storefront(name: &str) -> String {
    let key = Identity::generate().expect("a key");
    let issuer = substrate::derive_did_key(&key.public_key());
    let draft = RecordDraft {
        version: 1,
        record_type: "storefront".to_string(),
        subject: issuer.clone(),
        payload: json!({ "name": name, "lang": "en", "shop_address": "did:key:zOtherShop" }),
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut envelope, bytes) = Envelope::unsigned(draft, issuer, None, wall_now()).expect("env");
    let signature = z32::encode(&key.sign(&bytes).to_bytes());
    envelope.attach_signature(signature).expect("a signature");
    envelope.to_json().expect("json")
}

/// The owner's storefront signed at a record version this build does not know.
fn owner_storefront_of_version(h: &Harness, version: u32, name: &str) -> String {
    let draft = RecordDraft {
        version,
        record_type: "storefront".to_string(),
        subject: h.owner_did.clone(),
        payload: json!({ "name": name, "lang": "en", "shop_address": "did:key:zRoymcatalog" }),
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut envelope, bytes) =
        Envelope::unsigned(draft, h.owner_did.clone(), None, wall_now()).expect("env");
    let signature = z32::encode(&h.owner.sign(&bytes).to_bytes());
    envelope.attach_signature(signature).expect("a signature");
    envelope.to_json().expect("json")
}

#[tokio::test]
async fn a_storefront_set_and_get_round_trip() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let record_id = save_storefront(&h, storefront_params("बॉब के कुर्ते")).await;
    assert!(!record_id.is_empty());

    let envelope = storefront_envelope(&h).await.expect("a storefront");
    let value: Value = serde_json::from_str(&envelope).unwrap();
    assert_eq!(value["payload"]["name"], "बॉब के कुर्ते", "the name is stored as written");

    let (w, n) = both_rpc(&h, "storefront.verify", json!({ "envelope": envelope })).await;
    assert_eq!(w["result"]["verified"], true, "{w}");
    assert_eq!(w, n);
}

#[tokio::test]
async fn a_second_set_supersedes_the_first() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let first = save_storefront(&h, storefront_params("First name")).await;
    let second = save_storefront(&h, storefront_params("Second name")).await;
    assert_ne!(first, second);

    let (w, n) = both_rpc(&h, "storefront.get", json!({})).await;
    assert_eq!(w, n);
    assert_eq!(w["result"]["version_count"], 2);
    let envelope: Value = serde_json::from_str(w["result"]["envelope"].as_str().unwrap()).unwrap();
    assert_eq!(envelope["payload"]["name"], "Second name");
}

#[tokio::test]
async fn storefront_set_answers_each_refusal_code() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;

    let mut bad = storefront_params("");
    bad["name"] = json!("   ");
    let (w, n) = both_rpc(&h, "storefront.set", bad).await;
    assert_eq!(code(&w), "storefront-name");
    assert_eq!(w, n);

    let mut about = storefront_params("Shop");
    about["about"] = json!({ "lang": "hi", "text": "गलत भाषा" });
    let (w, n) = both_rpc(&h, "storefront.set", about).await;
    assert_eq!(code(&w), "storefront-about");
    assert_eq!(w, n);

    let mut collections = storefront_params("Shop");
    collections["collections"] = json!(
        (0..17)
            .map(|i| json!({ "name": { "lang": "en", "text": format!("S{i}") } }))
            .collect::<Vec<_>>()
    );
    let (w, n) = both_rpc(&h, "storefront.set", collections).await;
    assert_eq!(code(&w), "collections-too-many");
    assert_eq!(w, n);

    let mut shape = storefront_params("Shop");
    shape["collections"] = json!([{
        "name": { "lang": "en", "text": "Summer" },
        "intent_ids": ["not-an-id"],
    }]);
    let (w, n) = both_rpc(&h, "storefront.set", shape).await;
    assert_eq!(code(&w), "collection-shape");
    assert_eq!(w["error"]["data"]["collection"], 0);
    assert_eq!(w, n);

    let mut featured = storefront_params("Shop");
    featured["featured"] = json!((0..9).map(|i| format!("int_featured{i}")).collect::<Vec<_>>());
    let (w, n) = both_rpc(&h, "storefront.set", featured).await;
    assert_eq!(code(&w), "featured-shape");
    assert_eq!(w, n);
}

#[tokio::test]
async fn storefront_set_refuses_an_unknown_field() {
    let h = harness().await;
    let mut params = storefront_params("Shop");
    params["something_new"] = json!(1);
    let (w, n) = both_rpc(&h, "storefront.set", params).await;
    assert_eq!(w["error"]["code"], -32602);
    assert!(w["error"]["message"].as_str().unwrap().contains("unknown field"));
    assert_eq!(w, n);
}

#[tokio::test]
async fn storefront_get_refuses_an_unknown_field() {
    let h = harness().await;
    let (w, n) = both_rpc(&h, "storefront.get", json!({ "something_new": 1 })).await;
    assert_eq!(w["error"]["code"], -32602);
    assert!(w["error"]["message"].as_str().unwrap().contains("unknown field"));
    assert_eq!(w, n);
}

#[tokio::test]
async fn storefront_verify_refuses_an_unknown_field() {
    let h = harness().await;
    let (w, n) = both_rpc(&h, "storefront.verify", json!({ "envelope": "{}", "zz": 1 })).await;
    assert_eq!(w["error"]["code"], -32602);
    assert!(w["error"]["message"].as_str().unwrap().contains("unknown field"));
    assert_eq!(w, n);
}

#[tokio::test]
async fn nine_storefront_images_are_refused() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let mut params = storefront_params("Shop");
    params["images"] = json!((0..9).map(fake_image).collect::<Vec<_>>());
    let (w, n) = both_rpc(&h, "storefront.set", params).await;
    assert_eq!(code(&w), "images-too-many");
    assert_eq!(w, n);
}

#[tokio::test]
async fn an_unstored_storefront_image_is_refused() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let mut params = storefront_params("Shop");
    params["images"] = json!([fake_image(1)]);
    let (w, n) = both_rpc(&h, "storefront.set", params).await;
    assert_eq!(code(&w), "image-unknown");
    assert_eq!(w, n);
}

fn translated(text: &str) -> Value {
    let translations: Vec<Value> =
        ["hi", "fr", "de", "es"].iter().map(|lang| json!({ "lang": lang, "text": text })).collect();
    json!({ "lang": "en", "text": text, "translations": translations })
}

fn long_id(collection: usize, index: usize) -> String {
    format!("int_{collection:02x}{index:02x}{}", "e".repeat(72))
}

#[tokio::test]
async fn a_storefront_over_the_signed_limit_is_refused() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let mut params = storefront_params("Shop");
    params["name"] = json!("n".repeat(128));
    params["about"] = translated(&"a".repeat(2_048));
    params["images"] = json!(
        (0..8)
            .map(|i| json!({
                "hash": format!("{i:064x}"),
                "media_type": "image/jpeg",
                "width": 1,
                "height": 1,
                "bytes": 1,
                "thumb_hash": format!("{:064x}", i + 1000),
                "alt": "c".repeat(512),
                "lang": "en",
            }))
            .collect::<Vec<_>>()
    );
    params["collections"] =
        json!((0..16)
        .map(|collection| json!({
            "name": translated(&"b".repeat(64)),
            "intent_ids": (0..32).map(|index| long_id(collection, index)).collect::<Vec<_>>(),
        }))
        .collect::<Vec<_>>());
    params["featured"] =
        json!((0..8).map(|i| format!("int_ff{i:02x}{}", "f".repeat(72))).collect::<Vec<_>>());

    let (w, n) = both_rpc(&h, "storefront.set", params).await;
    assert_eq!(code(&w), "storefront-too-large");
    assert_eq!(w, n);
}

#[tokio::test]
async fn an_id_over_the_link_limit_is_refused() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let mut params = storefront_params("Shop");
    params["featured"] = json!([format!("int_{}", "a".repeat(77))]);
    let (w, n) = both_rpc(&h, "storefront.set", params).await;
    assert_eq!(code(&w), "featured-shape");
    assert_eq!(w, n);
}

#[tokio::test]
async fn a_collection_naming_an_unknown_offering_is_refused() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let mut params = storefront_params("Shop");
    params["featured"] = json!(["int_doesnotexist"]);
    let (w, n) = both_rpc(&h, "storefront.set", params).await;
    assert_eq!(code(&w), "storefront-intent-unknown");
    assert_eq!(w["error"]["data"]["intent_id"], "int_doesnotexist");
    assert_eq!(w, n);
}

#[tokio::test]
async fn a_want_id_in_a_collection_is_refused() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let (want_id, _, _) = set_and_get(&h, want_params("rice", "Rice", wall_now())).await;
    let mut params = storefront_params("Shop");
    params["featured"] = json!([want_id]);
    let (w, n) = both_rpc(&h, "storefront.set", params).await;
    assert_eq!(code(&w), "storefront-intent-unknown");
    assert_eq!(w, n);
}

#[tokio::test]
async fn a_draft_id_in_a_collection_is_refused() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let mut draft = full_offering_params("draft-offering", "Draft offering");
    draft["status"] = json!("draft");
    let (draft_id, _, _) = set_and_get(&h, draft).await;
    let mut params = storefront_params("Shop");
    params["featured"] = json!([draft_id]);
    let (w, n) = both_rpc(&h, "storefront.set", params).await;
    assert_eq!(code(&w), "storefront-intent-unknown");
    assert_eq!(w, n);
}

#[tokio::test]
async fn a_storefront_with_no_shop_address_is_refused() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let mut params = storefront_params("Shop");
    params.as_object_mut().unwrap().remove("shop_address");
    let (w, n) = both_rpc(&h, "storefront.set", params).await;
    assert_eq!(code(&w), "shop-address-required");
    assert_eq!(w, n);
}

#[tokio::test]
async fn the_profile_shop_address_is_copied_to_the_storefront() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    enrol_signing(&h, "profile").await;
    let (set, _) = both_rpc(
        &h,
        "profile.set",
        json!({
            "display_name": "Alice",
            "conversation_address": "did:key:zAliceConv",
            "shop_address": "did:key:zAliceShop",
            "lang": "en",
        }),
    )
    .await;
    assert!(set["result"]["record_id"].is_string(), "profile.set: {set}");

    let mut params = storefront_params("Shop");
    params.as_object_mut().unwrap().remove("shop_address");
    save_storefront(&h, params).await;
    let envelope = storefront_envelope(&h).await.unwrap();
    let value: Value = serde_json::from_str(&envelope).unwrap();
    assert_eq!(value["payload"]["shop_address"], "did:key:zAliceShop");
}

#[tokio::test]
async fn a_storefront_image_is_served_by_shop_image() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let image = super::fixtures::jpeg(3, 2);
    let reference = uploaded(&h, &image).await;
    let mut params = storefront_params("Shop");
    params["images"] = json!([named(&reference)]);
    save_storefront(&h, params).await;
    let bytes = shop_bytes(&h, reference["hash"].as_str().unwrap()).await.expect("served");
    assert_eq!(bytes, image);
}

#[tokio::test]
async fn a_removed_storefront_image_is_not_served() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let reference = uploaded(&h, &super::fixtures::jpeg(3, 2)).await;
    let mut params = storefront_params("Shop");
    params["images"] = json!([named(&reference)]);
    save_storefront(&h, params).await;
    assert!(shop_bytes(&h, reference["hash"].as_str().unwrap()).await.is_ok());

    save_storefront(&h, storefront_params("Shop")).await;
    assert!(shop_bytes(&h, reference["hash"].as_str().unwrap()).await.is_err());
}

#[tokio::test]
async fn a_hash_shared_with_an_offering_stays_until_both_drop_it() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let reference = uploaded(&h, &super::fixtures::jpeg(3, 2)).await;
    let hash = reference["hash"].as_str().unwrap().to_string();

    let mut offering = full_offering_params("shared-image-offering", "Shared image");
    offering["images"] = json!([named(&reference)]);
    set_and_get(&h, offering).await;

    let mut params = storefront_params("Shop");
    params["images"] = json!([named(&reference)]);
    save_storefront(&h, params).await;

    save_storefront(&h, storefront_params("Shop")).await;
    assert!(shop_bytes(&h, &hash).await.is_ok(), "the offering still names it");

    let mut dropped = full_offering_params("shared-image-offering", "Shared image");
    dropped["images"] = json!([]);
    set_and_get(&h, dropped).await;
    assert!(shop_bytes(&h, &hash).await.is_err(), "nothing names it now");
}

#[tokio::test]
async fn export_and_import_carry_the_storefront() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    save_storefront(&h, storefront_params("Stored name")).await;
    let (export, _) = both_rpc(&h, "catalog.export", json!({})).await;
    let bundle = export["result"].clone();

    save_storefront(&h, storefront_params("Changed name")).await;
    let (w, n) = both_rpc(&h, "catalog.import", json!({ "bundle": bundle })).await;
    assert!(!is_err(&w, -32602), "import: {w}");
    assert_eq!(w, n);

    let envelope = storefront_envelope(&h).await.unwrap();
    let value: Value = serde_json::from_str(&envelope).unwrap();
    assert_eq!(value["payload"]["name"], "Stored name");
}

#[tokio::test]
async fn an_imported_storefront_of_another_person_is_refused() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    save_storefront(&h, storefront_params("Mine")).await;
    let (export, _) = both_rpc(&h, "catalog.export", json!({})).await;
    let mut value = export["result"].clone();
    value["sections"]["storefronts"][0]["payload"]["envelope"] =
        json!(other_persons_storefront("Theirs"));
    let mut bundle: Bundle = serde_json::from_value(value).unwrap();
    reseal(&mut bundle);
    resign_bundle(&mut bundle, &h.owner, wall_now());

    let (w, n) = both_rpc(&h, "catalog.import", json!({ "bundle": bundle })).await;
    assert_eq!(w["error"]["code"], -32602, "another person's storefront is refused: {w}");
    assert_eq!(w, n);
}

#[tokio::test]
async fn an_imported_storefront_with_another_id_is_refused() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    save_storefront(&h, storefront_params("Mine")).await;
    let (export, _) = both_rpc(&h, "catalog.export", json!({})).await;
    let mut value = export["result"].clone();
    value["sections"]["storefronts"][0]["id"] = json!("x");
    let mut bundle: Bundle = serde_json::from_value(value).unwrap();
    reseal(&mut bundle);
    resign_bundle(&mut bundle, &h.owner, wall_now());

    let (w, n) = both_rpc(&h, "catalog.import", json!({ "bundle": bundle })).await;
    assert_eq!(w["error"]["code"], -32602, "another id is refused: {w}");
    assert_eq!(w, n);
}

#[tokio::test]
async fn a_bundle_with_two_storefronts_is_refused() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    save_storefront(&h, storefront_params("Mine")).await;
    let (export, _) = both_rpc(&h, "catalog.export", json!({})).await;
    let mut value = export["result"].clone();
    let rows = value["sections"]["storefronts"].as_array().unwrap().clone();
    value["sections"]["storefronts"] = json!([rows[0].clone(), rows[0].clone()]);
    let mut bundle: Bundle = serde_json::from_value(value).unwrap();
    reseal(&mut bundle);
    resign_bundle(&mut bundle, &h.owner, wall_now());

    let (w, n) = both_rpc(&h, "catalog.import", json!({ "bundle": bundle })).await;
    assert_eq!(w["error"]["code"], -32602, "two storefronts are refused: {w}");
    assert_eq!(w, n);
}

// ------------------------------------------------------------ shop.resolve

#[tokio::test]
async fn shop_resolve_serves_an_active_offering() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let (id, gw, _) = set_and_get(&h, full_offering_params("resolved-offering", "Resolved")).await;
    let link = format!("roym:{}/intent/{id}", h.owner_did);
    let (w, n) = resolve_call(&h, json!({ "link": link })).await;
    assert_eq!(w, n);
    assert_eq!(w["result"]["envelope"], gw["result"]["envelope"]);
}

#[tokio::test]
async fn shop_resolve_serves_the_storefront() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    save_storefront(&h, storefront_params("Shop name")).await;
    let envelope = storefront_envelope(&h).await.unwrap();
    let link = format!("roym:{}/storefront/main", h.owner_did);
    let (w, n) = resolve_call(&h, json!({ "link": link })).await;
    assert_eq!(w, n);
    assert_eq!(w["result"]["envelope"], envelope);
}

#[tokio::test]
async fn shop_resolve_serves_only_the_current_version() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let (id, first, _) = set_and_get(&h, full_offering_params("current-only", "First")).await;
    let (_, second, _) = set_and_get(&h, full_offering_params("current-only", "Second")).await;
    assert_ne!(first["result"]["envelope"], second["result"]["envelope"]);

    let link = format!("roym:{}/intent/{id}", h.owner_did);
    let (w, _) = resolve_call(&h, json!({ "link": link })).await;
    assert_eq!(w["result"]["envelope"], second["result"]["envelope"]);
}

#[tokio::test]
async fn shop_resolve_ignores_unknown_input_fields() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let (id, _, _) = set_and_get(&h, full_offering_params("unknown-input", "Unknown input")).await;
    let link = format!("roym:{}/intent/{id}", h.owner_did);
    let (w, n) = resolve_call(&h, json!({ "link": link, "zz": 1 })).await;
    assert!(w["result"]["envelope"].is_string(), "{w}");
    assert_eq!(w, n);
}

#[tokio::test]
async fn shop_resolve_answers_not_found_for_each_hidden_case() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;

    let mut draft = full_offering_params("hidden-draft", "Draft");
    draft["status"] = json!("draft");
    let (draft_id, _, _) = set_and_get(&h, draft).await;
    let (withdrawn_id, _, _) =
        set_and_get(&h, full_offering_params("hidden-withdrawn", "Withdrawn")).await;
    both_rpc(&h, "intent.withdraw", json!({ "intent_id": withdrawn_id })).await;
    let (want_id, _, _) = set_and_get(&h, want_params("rice", "Rice", wall_now())).await;
    save_storefront(&h, storefront_params("Shop")).await;

    let owner = h.owner_did.clone();
    let cases = [
        format!("roym:{owner}/intent/{draft_id}"),
        format!("roym:{owner}/intent/{withdrawn_id}"),
        format!("roym:{owner}/intent/{want_id}"),
        "roym:did:key:zSomeoneElse/intent/int_other".to_string(),
        format!("roym:{owner}/profile/main"),
        format!("roym:{owner}/storefront/other"),
        format!("roym:{owner}/intent/int_doesnotexist"),
    ];
    for link in cases {
        let (w, n) = resolve_call(&h, json!({ "link": link })).await;
        assert_eq!(w, n, "both builds agree for {link}");
        assert_eq!(code(&w), "record-not-found", "for {link}: {w}");
    }

    // A fresh node has no owner and no collections: the same answer.
    let fresh = harness().await;
    let (w, n) =
        resolve_call(&fresh, json!({ "link": "roym:did:key:zNobody/intent/int_any" })).await;
    assert_eq!(code(&w), "record-not-found");
    assert_eq!(w, n);

    // An enrolled owner with no offerings and no storefront: the missing
    // collection must not surface as `internal_error`.
    let bare = harness().await;
    enrol_signing(&bare, "catalog").await;
    let owner = bare.owner_did.clone();
    for link in [format!("roym:{owner}/intent/int_any"), format!("roym:{owner}/storefront/main")] {
        let (w, n) = resolve_call(&bare, json!({ "link": link })).await;
        assert_eq!(code(&w), "record-not-found", "for {link}: {w}");
        assert_eq!(w, n);
    }
}

// ----------------------------------------------------- directory shop name

async fn publish(h: &Harness, envelope: &str, storefront: Option<&str>) -> (Value, Value) {
    let mut params = json!({ "envelope": envelope });
    if let Some(storefront) = storefront {
        params["storefront"] = json!(storefront);
    }
    both_rpc(h, "exchange.publish", params).await
}

async fn publication_name(h: &Harness) -> Option<String> {
    let (w, n) = both_rpc(h, "exchange.publications", json!({})).await;
    assert_eq!(w, n);
    w["result"]["publications"][0]["shop_name"].as_str().map(str::to_string)
}

async fn search_hits(h: &Harness, text: &str) -> usize {
    let (w, n) = both_rpc(h, "exchange.search", json!({ "query": json!({ "text": text }) })).await;
    assert_eq!(w, n);
    w["result"]["results"].as_array().map_or(0, Vec::len)
}

#[tokio::test]
async fn publish_with_no_storefront_indexes_as_before() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    ensure_synorg(&h).await;
    let (_, gw, _) = set_and_get(&h, full_offering_params("plain-publish", "Plain publish")).await;
    let (w, _) = publish(&h, gw["result"]["envelope"].as_str().unwrap(), None).await;
    assert!(!is_err(&w, -32602), "{w}");
    assert_eq!(publication_name(&h).await, None);
    assert_eq!(search_hits(&h, "Plain publish").await, 1);
}

#[tokio::test]
async fn a_publish_with_no_storefront_keeps_the_shop_name() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    ensure_synorg(&h).await;
    save_storefront(&h, storefront_params("Kept name")).await;
    let storefront = storefront_envelope(&h).await.unwrap();
    let (_, gw, _) = set_and_get(&h, full_offering_params("kept-name", "Kept name offering")).await;
    let envelope = gw["result"]["envelope"].as_str().unwrap().to_string();

    publish(&h, &envelope, Some(&storefront)).await;
    assert_eq!(publication_name(&h).await.as_deref(), Some("Kept name"));

    publish(&h, &envelope, None).await;
    assert_eq!(publication_name(&h).await.as_deref(), Some("Kept name"));
    assert_eq!(search_hits(&h, "Kept name").await, 1);
}

#[tokio::test]
async fn an_older_storefront_does_not_replace_a_newer_name() {
    let h = harness_with_system_clock().await;
    enrol_signing(&h, "catalog").await;
    ensure_synorg(&h).await;
    save_storefront(&h, storefront_params("Old name")).await;
    let old = storefront_envelope(&h).await.unwrap();
    tokio::time::sleep(Duration::from_secs(1)).await;
    save_storefront(&h, storefront_params("New name")).await;
    let new = storefront_envelope(&h).await.unwrap();

    let (_, gw, _) = set_and_get(&h, full_offering_params("older-storefront", "Offering")).await;
    let envelope = gw["result"]["envelope"].as_str().unwrap().to_string();
    publish(&h, &envelope, Some(&new)).await;
    assert_eq!(publication_name(&h).await.as_deref(), Some("New name"));

    publish(&h, &envelope, Some(&old)).await;
    assert_eq!(publication_name(&h).await.as_deref(), Some("New name"));
}

#[tokio::test]
async fn a_republish_of_the_same_version_with_a_new_shop_name_is_not_rate_limited() {
    let h = harness_with_system_clock().await;
    enrol_signing(&h, "catalog").await;
    ensure_synorg(&h).await;
    both_rpc(&h, "exchange.set-limits", json!({ "window_secs": 86_400, "max_per_window": 1 }))
        .await;

    save_storefront(&h, storefront_params("First name")).await;
    let first = storefront_envelope(&h).await.unwrap();
    let (_, gw, _) = set_and_get(&h, full_offering_params("republish", "Republish")).await;
    let envelope = gw["result"]["envelope"].as_str().unwrap().to_string();
    let (w, _) = publish(&h, &envelope, Some(&first)).await;
    assert!(!is_err(&w, -32602), "{w}");

    tokio::time::sleep(Duration::from_secs(1)).await;
    save_storefront(&h, storefront_params("Second name")).await;
    let second = storefront_envelope(&h).await.unwrap();
    let (w, _) = publish(&h, &envelope, Some(&second)).await;
    assert!(!is_err(&w, -32602), "a same-version republish spends no budget: {w}");
    assert_eq!(publication_name(&h).await.as_deref(), Some("Second name"));
}

#[tokio::test]
async fn a_same_version_republish_without_a_newer_storefront_spends_the_budget() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    ensure_synorg(&h).await;
    both_rpc(&h, "exchange.set-limits", json!({ "window_secs": 86_400, "max_per_window": 1 }))
        .await;

    save_storefront(&h, storefront_params("Name")).await;
    let storefront = storefront_envelope(&h).await.unwrap();
    let (_, gw, _) =
        set_and_get(&h, full_offering_params("plain-republish", "Plain republish")).await;
    let envelope = gw["result"]["envelope"].as_str().unwrap().to_string();
    let (w, _) = publish(&h, &envelope, Some(&storefront)).await;
    assert!(!is_err(&w, -32602), "{w}");

    let (w, n) = publish(&h, &envelope, None).await;
    assert_eq!(w["error"]["data"]["admission"], "rate-limited", "{w}");
    assert_eq!(n["error"]["data"]["admission"], "rate-limited", "{n}");
}

#[tokio::test]
async fn a_storefront_this_build_cannot_read_does_not_block_the_publish() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    ensure_synorg(&h).await;
    save_storefront(&h, storefront_params("Kept name")).await;
    let stored = storefront_envelope(&h).await.unwrap();
    let (_, gw, _) =
        set_and_get(&h, full_offering_params("unreadable-storefront", "Offering")).await;
    let envelope = gw["result"]["envelope"].as_str().unwrap().to_string();
    publish(&h, &envelope, Some(&stored)).await;
    assert_eq!(publication_name(&h).await.as_deref(), Some("Kept name"));

    let newer = owner_storefront_of_version(&h, 2, "Version two");
    let (w, n) = publish(&h, &envelope, Some(&newer)).await;
    assert!(!is_err(&w, -32602), "a version this build cannot read must not block: {w}");
    assert_eq!(w, n);
    assert_eq!(publication_name(&h).await.as_deref(), Some("Kept name"));
}

#[tokio::test]
async fn a_new_version_still_spends_the_budget() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    ensure_synorg(&h).await;
    both_rpc(&h, "exchange.set-limits", json!({ "window_secs": 86_400, "max_per_window": 1 }))
        .await;

    let (_, gw, _) = set_and_get(&h, full_offering_params("spends-budget", "One")).await;
    publish(&h, gw["result"]["envelope"].as_str().unwrap(), None).await;

    let (_, gw, _) = set_and_get(&h, full_offering_params("spends-budget", "Two")).await;
    let (w, _) = publish(&h, gw["result"]["envelope"].as_str().unwrap(), None).await;
    assert_eq!(w["error"]["code"], -32602);
    assert_eq!(w["error"]["data"]["admission"], "rate-limited");
}

#[tokio::test]
async fn reindex_keeps_the_shop_name() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    ensure_synorg(&h).await;
    save_storefront(&h, storefront_params("Indexed name")).await;
    let storefront = storefront_envelope(&h).await.unwrap();
    let (_, gw, _) = set_and_get(&h, full_offering_params("reindexed", "Reindexed")).await;
    let envelope = gw["result"]["envelope"].as_str().unwrap().to_string();
    publish(&h, &envelope, Some(&storefront)).await;

    let (w, n) = both_rpc(&h, "exchange.reindex", json!({})).await;
    assert!(w["result"]["rebuilt"].is_number(), "{w}");
    assert_eq!(w, n);
    assert_eq!(publication_name(&h).await.as_deref(), Some("Indexed name"));
    assert_eq!(search_hits(&h, "Indexed name").await, 1);
}

#[tokio::test]
async fn a_storefront_of_another_person_is_refused_by_the_directory() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    ensure_synorg(&h).await;
    let (_, gw, _) = set_and_get(&h, full_offering_params("mismatched-shop", "Mismatched")).await;
    let envelope = gw["result"]["envelope"].as_str().unwrap().to_string();
    let other = other_persons_storefront("Their shop");
    let (w, n) = publish(&h, &envelope, Some(&other)).await;
    assert_eq!(code(&w), "storefront-mismatch");
    assert_eq!(w, n);
}
