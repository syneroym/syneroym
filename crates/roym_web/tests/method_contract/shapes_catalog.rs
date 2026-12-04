use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::json;
use syneroym_roym_core::{disclosure::encode_base64url, services};
use syneroym_signed_record::Envelope;

use super::{
    fixtures::{both_rpc, enrol_signing, env, full_offering_params, jpeg, want_params},
    helpers::{Harness, anon_wire_caller, harness, owner_did},
    shapes::{assert_shape, enrol_native_signing, rpc},
};

async fn catalog_admin_shapes(h: &Harness) {
    let ping = rpc(h, "intent.ping", json!({})).await;
    assert_shape("intent_ping", &ping);

    let lim = rpc(h, "intent.limits", json!({})).await;
    assert_shape("intent_limits", &lim);

    let set_lim =
        rpc(h, "intent.set-limits", json!({ "window_secs": 3600, "max_per_window": 10 })).await;
    assert_shape("intent_set_limits", &set_lim);

    let (unconf, inst, conf) = enrol_native_signing(h, "catalog").await;
    assert_shape("catalog_signing_status_unconfigured", &unconf);
    assert_shape("catalog_install_signing_certificate", &inst);
    assert_shape("catalog_signing_status", &conf);
}

/// One uploaded image, as the reference an offering names.
async fn saved_image(h: &Harness, alt: &str) -> serde_json::Value {
    let part = rpc(h, "intent.image-part", json!({ "data": encode_base64url(&jpeg(3, 2)) })).await;
    let thumb = rpc(h, "intent.image-part", json!({ "data": encode_base64url(&jpeg(2, 2)) })).await;
    let put = rpc(
        h,
        "intent.image-put",
        json!({ "parts": [part["part_hash"]], "thumb_part": thumb["part_hash"] }),
    )
    .await;
    json!({
        "hash": put["hash"],
        "media_type": put["media_type"],
        "width": put["width"],
        "height": put["height"],
        "bytes": put["bytes"],
        "thumb_hash": put["thumb_hash"],
        "alt": alt,
        "lang": "en",
    })
}

/// One image's three owner methods and the one shop read.
async fn image_shapes(h: &Harness) {
    let image = jpeg(3, 2);
    let part = rpc(h, "intent.image-part", json!({ "data": encode_base64url(&image) })).await;
    assert_shape("intent_image_part", &part);

    let thumb = rpc(h, "intent.image-part", json!({ "data": encode_base64url(&jpeg(2, 2)) })).await;
    let put = rpc(
        h,
        "intent.image-put",
        json!({ "parts": [part["part_hash"]], "thumb_part": thumb["part_hash"] }),
    )
    .await;
    assert_shape("intent_image_put", &put);

    let get = rpc(h, "intent.image-get", json!({ "hash": put["hash"], "offset": 0 })).await;
    assert_shape("intent_image_get", &get);

    let (served, _) = h
        .wire_invoke_as(
            services::CATALOG,
            &env("shop.image", json!({ "hash": put["hash"], "offset": 0 })),
            anon_wire_caller(),
        )
        .await;
    assert_shape("shop_image", &served["result"]);

    let mut params = full_offering_params("image-shape", "Image shape");
    params["images"] = json!([saved_image(h, "A cotton kurta").await]);
    let set = rpc(h, "intent.set", params).await;
    assert!(set["intent_id"].is_string(), "{set}");
}

async fn offering_shapes(h: &Harness) {
    let list_empty = rpc(h, "intent.list", json!({})).await;
    assert_shape("intent_list_empty", &list_empty);

    let get_missing = rpc(h, "intent.get", json!({ "intent_id": "nonexistent" })).await;
    assert_shape("intent_get_missing", &get_missing);

    let p1 = full_offering_params("lawn-mowing", "Lawn Mowing");
    let set_v1 = rpc(h, "intent.set", p1).await;
    assert_shape("intent_set_new", &set_v1);
    let intent_id = set_v1["intent_id"].as_str().unwrap().to_string();

    let p2 = full_offering_params("lawn-mowing", "Lawn Mowing Professional");
    let set_v2 = rpc(h, "intent.set", p2).await;
    assert_shape("intent_set_second_version", &set_v2);

    let get_found = rpc(h, "intent.get", json!({ "intent_id": intent_id })).await;
    assert_shape("intent_get_found", &get_found);
    let env_str = get_found["envelope"].as_str().unwrap().to_string();

    let hist = rpc(h, "intent.history", json!({ "intent_id": intent_id })).await;
    assert_shape("intent_history", &hist);

    let ver_good = rpc(h, "intent.verify", json!({ "envelope": env_str })).await;
    assert_shape("intent_verify_good", &ver_good);

    let mut tampered = env_str.clone();
    if let Some(pos) = tampered.find("Lawn Mowing") {
        tampered.replace_range(pos..pos + 4, "Tree");
    }
    let ver_tampered = rpc(h, "intent.verify", json!({ "envelope": tampered })).await;
    assert_shape("intent_verify_tampered", &ver_tampered);

    let mut p_active = full_offering_params("snow-clearing", "Snow Clearing");
    p_active["images"] = json!([saved_image(h, "snow-clearing-image").await]);
    rpc(h, "intent.set", p_active).await;

    let withdraw = rpc(h, "intent.withdraw", json!({ "intent_id": intent_id })).await;
    assert_shape("intent_withdraw", &withdraw);

    let list_rows = rpc(h, "intent.list", json!({})).await;
    assert_shape("intent_list_with_rows", &list_rows);
}

async fn want_shapes(h: &Harness) {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).expect("clock").as_secs();
    let set = rpc(h, "intent.set", want_params("want-shape", "Rice", now)).await;
    assert_shape("intent_set_want", &set);
    let intent_id = set["intent_id"].as_str().unwrap().to_string();

    let get = rpc(h, "intent.get", json!({ "intent_id": intent_id })).await;
    assert_shape("intent_get_want", &get);

    let list = rpc(h, "intent.list", json!({ "kind": "want" })).await;
    assert_shape("intent_list_wants", &list);
}

/// An offering with attribute values and two variants, read back.
async fn variant_shapes(h: &Harness) {
    let params = json!({
        "slug": "variant-shape",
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
    });
    let set = rpc(h, "intent.set", params).await;
    let intent_id = set["intent_id"].as_str().unwrap().to_string();
    let get = rpc(h, "intent.get", json!({ "intent_id": intent_id })).await;
    let envelope = Envelope::from_json(get["envelope"].as_str().unwrap()).unwrap();
    assert_shape("intent_get_variants", &envelope.payload);
}

/// The wire browse over the owner's active offerings.
async fn browse_shapes(h: &Harness) {
    enrol_signing(h, "catalog").await;
    let mut params = full_offering_params("browse-shape", "Cotton kurta");
    params["categories"] = json!(["clothing"]);
    params["attributes"] = json!([{ "code": "fabric", "value": "cotton" }]);
    let (wasm, native) = both_rpc(h, "intent.set", params).await;
    assert!(wasm["result"].is_object() && native["result"].is_object(), "{wasm} {native}");

    let (served, _) = h
        .wire_invoke_as(services::CATALOG, &env("shop.browse", json!({})), anon_wire_caller())
        .await;
    assert_eq!(served["result"]["results"].as_array().map(Vec::len), Some(1), "{served}");
    assert_shape("shop_browse", &served["result"]);
}

/// The storefront's three methods and the one wire read of a record link.
async fn storefront_shapes(h: &Harness) {
    let missing = rpc(h, "storefront.get", json!({})).await;
    assert_shape("storefront_get_missing", &missing);

    let set = rpc(
        h,
        "storefront.set",
        json!({
            "name": "Bob's kurtas",
            "lang": "en",
            "about": { "lang": "en", "text": "Handloom cotton" },
            "shop_address": "did:key:zRoymcatalog",
        }),
    )
    .await;
    assert_shape("storefront_set_new", &set);

    let get = rpc(h, "storefront.get", json!({})).await;
    assert_shape("storefront_get_found", &get);
    let envelope = get["envelope"].as_str().unwrap().to_string();

    let verify = rpc(h, "storefront.verify", json!({ "envelope": envelope })).await;
    assert_shape("storefront_verify_good", &verify);

    let offering =
        rpc(h, "intent.set", full_offering_params("resolve-shape", "Resolve shape")).await;
    let link = format!("roym:{}/intent/{}", owner_did(), offering["intent_id"].as_str().unwrap());
    let (served, _) = h
        .wire_invoke_as(
            services::CATALOG,
            &env("shop.resolve", json!({ "link": link })),
            anon_wire_caller(),
        )
        .await;
    assert_shape("shop_resolve_offering", &served["result"]);

    let storefront_link = format!("roym:{}/storefront/main", owner_did());
    let (served, _) = h
        .wire_invoke_as(
            services::CATALOG,
            &env("shop.resolve", json!({ "link": storefront_link })),
            anon_wire_caller(),
        )
        .await;
    assert_shape("shop_resolve_storefront", &served["result"]);
}

#[tokio::test]
async fn catalog_shapes() {
    let h = harness().await;
    catalog_admin_shapes(&h).await;
    offering_shapes(&h).await;
    image_shapes(&h).await;
    want_shapes(&h).await;
    variant_shapes(&h).await;
    storefront_shapes(&h).await;
    browse_shapes(&h).await;

    let exp = rpc(&h, "catalog.export", json!({})).await;
    assert_shape("catalog_export", &exp);

    let imp = rpc(&h, "catalog.import", json!({ "bundle": exp })).await;
    assert_shape("catalog_import", &imp);
}
