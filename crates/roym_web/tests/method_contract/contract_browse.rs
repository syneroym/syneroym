//! Contract rows for `shop.browse`: the owner's browse over its own active
//! offerings, read by another node through the wire.

use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use syneroym_roym_core::{backup::Bundle, browse::SHOP_READ_LIMIT, record::Envelope, services};
use syneroym_rpc::AuthLevel;
use syneroym_signed_record::decode_base64url;

use super::{
    fixtures::{
        both_rpc, enrol_signing, env, full_offering_params, resign_bundle, set_and_get,
        want_params, wire_invoke_as,
    },
    helpers::{Harness, did_for_service, harness},
    image_fixtures::{jpeg, named, offering_with_images, uploaded},
};

async fn browse(h: &Harness, query: Value) -> (Value, Value) {
    wire_invoke_as(h, services::CATALOG, &env("shop.browse", query), AuthLevel::System).await
}

async fn browse_ok(h: &Harness, query: Value) -> Value {
    let (wasm, native) = browse(h, query).await;
    assert_eq!(wasm, native, "shop.browse parity");
    assert!(wasm["result"].is_object(), "shop.browse: {wasm}");
    wasm["result"].clone()
}

fn titles(answer: &Value) -> Vec<String> {
    answer["results"]
        .as_array()
        .map(|results| results.iter().filter_map(title).collect())
        .unwrap_or_default()
}

fn title(result: &Value) -> Option<String> {
    let envelope = Envelope::from_json(result["envelope"].as_str()?).ok()?;
    envelope.payload.get("title")?.as_str().map(str::to_string)
}

async fn save(h: &Harness, slug: &str, title: &str, categories: &[&str], status: &str) -> String {
    let mut params = full_offering_params(slug, title);
    params["categories"] = json!(categories);
    params["status"] = json!(status);
    let (id, _, _) = set_and_get(h, params).await;
    id
}

#[tokio::test]
async fn shop_browse_lists_only_current_active_offerings() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    save(&h, "active-kurta", "Active kurta", &["clothing"], "active").await;
    save(&h, "draft-kurta", "Draft kurta", &["clothing"], "draft").await;
    let gone = save(&h, "gone-kurta", "Gone kurta", &["clothing"], "active").await;
    let (w, n) = both_rpc(&h, "intent.withdraw", json!({ "intent_id": gone })).await;
    assert!(w["result"].is_object() && n["result"].is_object(), "{w} {n}");

    save(&h, "versioned", "Old title", &["clothing"], "active").await;
    let (versioned, _, _) = {
        let mut params = full_offering_params("versioned", "New title");
        params["categories"] = json!(["clothing"]);
        set_and_get(&h, params).await
    };
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    let want = want_params("rice-want", "Rice", now);
    let (w, n) = both_rpc(&h, "intent.set", want).await;
    assert!(w["result"].is_object() && n["result"].is_object(), "{w} {n}");

    let answer = browse_ok(&h, json!({ "category": "clothing", "page": { "size": 50 } })).await;
    let found = titles(&answer);
    assert!(found.contains(&"Active kurta".to_string()), "{found:?}");
    assert!(found.contains(&"New title".to_string()), "{found:?}");
    assert!(!found.contains(&"Draft kurta".to_string()), "{found:?}");
    assert!(!found.contains(&"Gone kurta".to_string()), "{found:?}");
    assert!(!found.contains(&"Old title".to_string()), "{found:?}");
    let ids: Vec<&str> = answer["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|result| result["intent_id"].as_str().unwrap())
        .collect();
    assert!(ids.contains(&versioned.as_str()), "{ids:?}");
    let (get, _) = both_rpc(&h, "intent.get", json!({ "intent_id": versioned })).await;
    let record_id = get["result"]["record_id"].as_str().unwrap();
    let result = answer["results"]
        .as_array()
        .unwrap()
        .iter()
        .find(|result| result["intent_id"] == versioned)
        .unwrap();
    assert_eq!(result["record_id"], record_id);
}

#[tokio::test]
async fn shop_browse_with_kind_want_answers_an_empty_page() {
    let h = harness().await;
    let answer = browse_ok(&h, json!({ "kind": "want" })).await;
    assert_eq!(answer["results"], json!([]));
    assert_eq!(answer["truncated"]["results"], false);
}

#[tokio::test]
async fn shop_browse_on_a_node_with_no_offerings_answers_an_empty_page() {
    let h = harness().await;
    let answer = browse_ok(&h, json!({})).await;
    assert_eq!(answer["results"], json!([]));
    assert_eq!(answer["facets"]["attributes"], json!([]));
    // The read created no collection on either build.
    let db = h
        .native_storage
        .open_service_db(&super::helpers::did_for_service("catalog"), &h.native_ks)
        .await
        .unwrap();
    assert!(!db.list_collections().await.unwrap().contains(&"intents".to_string()));
}

#[tokio::test]
async fn shop_browse_refuses_each_bad_field() {
    let h = harness().await;
    for (query, field) in [
        (json!({ "category": "Bad Code" }), "category"),
        (json!({ "text": "x".repeat(257) }), "text"),
        (json!({ "page": { "size": 0 } }), "page.size"),
        (json!({ "sort": "price-asc" }), "sort"),
        (json!({ "price": { "currency": "ZZZ" } }), "price"),
    ] {
        let (wasm, native) = browse(&h, query).await;
        assert_eq!(wasm, native, "shop.browse parity");
        assert_eq!(wasm["error"]["data"]["code"], "browse-query", "{wasm}");
        assert_eq!(wasm["error"]["data"]["field"], field, "{wasm}");
        assert_eq!(wasm["error"]["code"], -32602, "{wasm}");
    }
}

#[tokio::test]
async fn shop_browse_text_is_a_substring_of_title_or_summary() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let mut params = full_offering_params("text-search", "Cotton Kurta");
    params["summary"] = json!("Handloom weave from the hills.");
    params["translations"] = json!([
        { "lang": "hi", "title": "राम कुर्ता", "summary": "हाथ से बना" }
    ]);
    set_and_get(&h, params).await;

    let found = browse_ok(&h, json!({ "text": "HANDLOOM" })).await;
    assert!(titles(&found).contains(&"Cotton Kurta".to_string()), "{found}");
    let found = browse_ok(&h, json!({ "text": "राम" })).await;
    assert!(titles(&found).contains(&"Cotton Kurta".to_string()), "{found}");
    let missing = browse_ok(&h, json!({ "text": "silk" })).await;
    assert!(titles(&missing).is_empty(), "{missing}");
}

#[tokio::test]
async fn shop_browse_ignores_unknown_input_fields() {
    let h = harness().await;
    let answer = browse_ok(&h, json!({ "from_a_newer_node": true })).await;
    assert_eq!(answer["results"], json!([]));
}

#[tokio::test]
async fn shop_browse_with_thumbnails_carries_the_bytes() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let image = jpeg(3, 2);
    let reference = uploaded(&h, &image).await;
    let params = offering_with_images("thumb-browse", vec![named(&reference)]);
    set_and_get(&h, params).await;

    let without = browse_ok(&h, json!({})).await;
    let result = &without["results"][0];
    assert!(result["thumb"]["data"].is_null(), "{result}");
    let thumb_hash = reference["thumb_hash"].as_str().unwrap().to_string();

    let with = browse_ok(&h, json!({ "thumbnails": true })).await;
    let result = &with["results"][0];
    assert_eq!(result["thumb"]["source"], "shop");
    let data = result["thumb"]["data"].as_str().expect("the bytes are inline");
    let bytes = decode_base64url(data).unwrap();
    let hash = format!("{:x}", Sha256::digest(&bytes));
    assert_eq!(hash, thumb_hash);
}

async fn delete_image_row(h: &Harness, hash: &str) {
    for (storage, ks) in [(&h.wasm_storage, &h.wasm_ks), (&h.native_storage, &h.native_ks)] {
        let db = storage.open_service_db(&did_for_service("catalog"), ks).await.unwrap();
        db.delete("intent_images", hash, None).await.unwrap();
    }
}

#[tokio::test]
async fn shop_browse_with_an_unreadable_thumbnail_answers_without_data() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let reference = uploaded(&h, &jpeg(3, 2)).await;
    let params = offering_with_images("thumb-missing", vec![named(&reference)]);
    set_and_get(&h, params).await;
    let thumb_hash = reference["thumb_hash"].as_str().unwrap().to_string();
    delete_image_row(&h, &thumb_hash).await;

    let answer = browse_ok(&h, json!({ "thumbnails": true })).await;
    let result = &answer["results"][0];
    assert!(result["thumb"]["data"].is_null(), "{result}");
    assert_eq!(result["thumb"]["hash"], thumb_hash);
}

#[tokio::test]
async fn shop_browse_counts_another_currency_under_the_same_filters() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let mut inr = full_offering_params("inr-kurta", "Cotton kurta");
    inr["price"] =
        json!({ "currency": "INR", "model": "fixed", "amount_minor": 1200, "tax_included": true });
    set_and_get(&h, inr).await;
    let mut usd = full_offering_params("usd-scarf", "Silk scarf");
    usd["price"] =
        json!({ "currency": "USD", "model": "fixed", "amount_minor": 20, "tax_included": true });
    set_and_get(&h, usd).await;

    let with_text = browse_ok(&h, json!({ "price": { "currency": "INR" }, "text": "kurta" })).await;
    assert_eq!(with_text["skipped_currency"]["count"], 0, "{with_text}");
    let without_text = browse_ok(&h, json!({ "price": { "currency": "INR" } })).await;
    assert_eq!(without_text["skipped_currency"]["count"], 1, "{without_text}");
}

#[tokio::test]
async fn shop_browse_filters_by_area() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let mut params = full_offering_params("area-browse", "Two areas");
    params["location"]["service_area"] = json!([
        { "kind": "circle", "lat_e6": 10_000_000, "lon_e6": 10_000_000, "radius_m": 5_000 },
        { "kind": "circle", "lat_e6": 52_000_000, "lon_e6": 13_000_000, "radius_m": 5_000 }
    ]);
    set_and_get(&h, params).await;

    let near = json!({
        "area": { "kind": "circle", "lat_e6": 52_000_000, "lon_e6": 13_000_000, "radius_m": 5_000 }
    });
    let found = browse_ok(&h, near).await;
    assert_eq!(found["results"][0]["area_match"]["kind"], "geometric");
    assert_eq!(found["results"][0]["area_match"]["area_index"], 1);

    let far = json!({
        "area": { "kind": "circle", "lat_e6": 0, "lon_e6": 0, "radius_m": 5_000 }
    });
    assert!(titles(&browse_ok(&h, far).await).is_empty());
}

/// Removes one offering's browse row from both builds, so an import has to
/// rebuild it.
async fn delete_browse_row(h: &Harness, id: &str) {
    for (storage, ks) in [(&h.wasm_storage, &h.wasm_ks), (&h.native_storage, &h.native_ks)] {
        let db = storage.open_service_db(&did_for_service("catalog"), ks).await.unwrap();
        db.delete("intent_browse", id, None).await.unwrap();
    }
}

#[tokio::test]
async fn export_and_import_rebuild_the_browse_columns() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let id = save(&h, "imported-kurta", "Imported kurta", &["clothing"], "active").await;
    delete_browse_row(&h, &id).await;
    let (w, n) = both_rpc(&h, "catalog.export", json!({})).await;
    assert_eq!(w, n);
    let mut bundle: Bundle = serde_json::from_value(n["result"].clone()).unwrap();
    for record in bundle.sections.get_mut("intents").into_iter().flatten() {
        if let Some(payload) = record.get_mut("payload").and_then(Value::as_object_mut) {
            payload.insert("categories".to_string(), json!("|wrong|"));
            payload.insert("price_currency".to_string(), json!("USD"));
            payload.insert("price_min_minor".to_string(), json!(0));
            payload.insert("price_max_minor".to_string(), json!(0));
        }
    }
    let declared: Vec<(String, u32)> = bundle
        .manifest
        .sections
        .iter()
        .map(|(name, digest)| (name.clone(), digest.schema_version))
        .collect();
    for (name, schema_version) in declared {
        if let Some(records) = bundle.sections.get(&name) {
            bundle.manifest.sections.insert(name, Bundle::digest(schema_version, records).unwrap());
        }
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    resign_bundle(&mut bundle, &h.owner, now);
    let (iw, inn) = both_rpc(&h, "catalog.import", json!({ "bundle": bundle })).await;
    assert!(iw["result"].is_object() && inn["result"].is_object(), "{iw} {inn}");

    let found = browse_ok(&h, json!({ "category": "clothing" })).await;
    assert!(titles(&found).contains(&"Imported kurta".to_string()), "{found}");
    let wrong = browse_ok(&h, json!({ "category": "wrong" })).await;
    assert!(titles(&wrong).is_empty(), "{wrong}");
}

#[tokio::test]
async fn a_row_saved_before_the_browse_columns_still_loads() {
    use syneroym_data_db::host_store::RecordWriteValue;

    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let id = save(&h, "old-row", "Old row", &["clothing"], "active").await;
    for (storage, ks) in [(&h.wasm_storage, &h.wasm_ks), (&h.native_storage, &h.native_ks)] {
        let db = storage.open_service_db(&did_for_service("catalog"), ks).await.unwrap();
        let row = db.get("intents", &id, None).await.unwrap().value.unwrap();
        let mut value: Value = serde_json::from_slice(&row.payload).unwrap();
        if let Some(map) = value.as_object_mut() {
            for key in [
                "categories",
                "attr_tokens",
                "price_currency",
                "price_min_minor",
                "price_max_minor",
            ] {
                map.remove(key);
            }
        }
        let write =
            RecordWriteValue { id: id.clone(), payload: serde_json::to_vec(&value).unwrap() };
        db.put("intents", &write, "test", None).await.unwrap();
    }
    let (get, _) = both_rpc(&h, "intent.get", json!({ "intent_id": id })).await;
    assert!(get["result"]["envelope"].is_string(), "{get}");
    let answer = browse_ok(&h, json!({})).await;
    assert!(titles(&answer).contains(&"Old row".to_string()), "{answer}");
}

#[tokio::test]
async fn the_largest_query_compiles_and_answers() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    save(&h, "largest-query", "Largest query", &["clothing"], "active").await;
    let attributes: Vec<Value> = (0..16)
        .map(|i| {
            json!({
                "op": "in",
                "code": format!("a{i}"),
                "values": (0..32).map(|v| json!(v)).collect::<Vec<_>>()
            })
        })
        .collect();
    let query = json!({ "attributes": attributes });
    let started = Instant::now();
    let answer = browse_ok(&h, query).await;
    eprintln!("the largest shop query answered in {:?}", started.elapsed());
    assert_eq!(answer["results"], json!([]));
}

fn seeded_payload(index: usize, category: &str) -> Value {
    json!({
        "intent_id": format!("int_filler_{index:03}"),
        "kind": "offer",
        "slug": format!("filler-{index:03}"),
        "title": format!("Filler {index:03}"),
        "summary": "Seeded for the read-limit test.",
        "lang": "en",
        "categories": [category],
        "conversation_address": "did:key:zListingOwnerConv",
        "status": "active",
        "price": {
            "currency": "INR", "model": "fixed", "amount_minor": 1_000, "tax_included": true
        }
    })
}

fn seeded_row(payload: &Value, record_id: &str, category: &str) -> Value {
    let envelope = json!({
        "envelope_version": 1,
        "version": 1,
        "record_type": "intent",
        "issuer": "did:key:zOwner",
        "subject": payload["intent_id"],
        "issued_at_secs": 1_000,
        "payload": payload,
        "signature": "00"
    });
    json!({
        "envelope": envelope.to_string(),
        "record_id": record_id,
        "intent_id": payload["intent_id"],
        "kind": "offer",
        "status": "active",
        "slug": payload["slug"],
        "updated_at_secs": 1_000,
        "version_count": 1,
        "categories": format!("|{category}|"),
        "attr_tokens": "",
        "price_currency": "INR",
        "price_min_minor": 1_000,
        "price_max_minor": 1_000
    })
}

/// The browse projection a scan reads, built the way `intent.set` builds it.
fn seeded_browse_row(payload: &Value, record_id: &str, category: &str) -> Value {
    let title = payload["title"].as_str().unwrap_or_default().to_lowercase();
    let summary = payload["summary"].as_str().unwrap_or_default().to_lowercase();
    json!({
        "record_id": record_id,
        "intent_id": payload["intent_id"],
        "kind": "offer",
        "status": "active",
        "categories": format!("|{category}|"),
        "attr_tokens": "",
        "price_currency": "INR",
        "price_min_minor": 1_000,
        "price_max_minor": 1_000,
        "item": {
            "intent_id": payload["intent_id"],
            "issued_at_secs": 1_000,
            "kind": "offer",
            "status": "active",
            "categories": payload["categories"],
            "price": { "currency": "INR", "amount_minor": 1_000 },
            "attributes": [],
            "variants": [],
            "thumb_hash": null
        },
        "areas": [],
        "text": [title, summary]
    })
}

async fn seed_fillers(h: &Harness, count: usize) {
    use syneroym_data_db::host_store::{CollectionSchema, RecordWriteValue};
    for (storage, ks) in [(&h.wasm_storage, &h.wasm_ks), (&h.native_storage, &h.native_ks)] {
        let db = storage.open_service_db(&did_for_service("catalog"), ks).await.unwrap();
        for name in ["intents", "intent_browse"] {
            db.create_collection(&CollectionSchema {
                name: name.to_string(),
                indexes: vec![],
                text_fields: vec![],
            })
            .await
            .unwrap();
        }
        for index in 0..count {
            let payload = seeded_payload(index, "filler");
            let id = payload["intent_id"].as_str().unwrap().to_string();
            let record_id = format!("rec_{index:03}");
            let row = seeded_row(&payload, &record_id, "filler");
            let browse = seeded_browse_row(&payload, &record_id, "filler");
            for (collection, value) in [("intents", row), ("intent_browse", browse)] {
                let write = RecordWriteValue {
                    id: id.clone(),
                    payload: serde_json::to_vec(&value).unwrap(),
                };
                db.put(collection, &write, "test", None).await.unwrap();
            }
        }
        let payload = seeded_payload(count, "wanted");
        let id = payload["intent_id"].as_str().unwrap().to_string();
        let row = seeded_row(&payload, "rec_wanted", "wanted");
        let browse = seeded_browse_row(&payload, "rec_wanted", "wanted");
        for (collection, value) in [("intents", row), ("intent_browse", browse)] {
            let write =
                RecordWriteValue { id: id.clone(), payload: serde_json::to_vec(&value).unwrap() };
            db.put(collection, &write, "test", None).await.unwrap();
        }
    }
}

#[tokio::test]
async fn shop_browse_without_a_filter_stops_at_the_read_limit_and_says_so() {
    let h = harness().await;
    seed_fillers(&h, SHOP_READ_LIMIT + 50).await;
    let answer = browse_ok(&h, json!({ "page": { "size": 50 } })).await;
    assert_eq!(answer["truncated"]["results"], true, "{answer}");
    assert_eq!(answer["results"].as_array().unwrap().len(), 50);
    assert!(answer["next_cursor"].is_string(), "{answer}");
}

#[tokio::test]
async fn shop_browse_finds_an_offering_past_the_read_limit_by_category() {
    let h = harness().await;
    seed_fillers(&h, SHOP_READ_LIMIT + 50).await;
    let answer = browse_ok(&h, json!({ "category": "wanted" })).await;
    let found = titles(&answer);
    assert_eq!(found.len(), 1, "{answer}");
    assert!(found[0].starts_with("Filler "), "{found:?}");
    assert_eq!(answer["truncated"]["results"], false, "{answer}");
}
