//! Service tests for saving offerings and wants through `intent.set`, in
//! both builds.

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use super::{
    contract::post_rpc,
    fixtures::{enrol_signing, full_offering_params, want_params},
    helpers::harness,
};

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).expect("clock").as_secs()
}

fn code(value: &Value) -> &str {
    value["error"]["data"]["code"].as_str().unwrap_or("")
}

fn field(value: &Value) -> &str {
    value["error"]["data"]["field"].as_str().unwrap_or("")
}

/// A small valid offering, so one rule can be broken at a time.
fn offering() -> Value {
    json!({
        "slug": "hedge-trimming",
        "lang": "en",
        "title": "Hedge trimming",
        "summary": "Neat hedges.",
        "categories": ["gardening"],
        "conversation_address": "did:key:zListingOwnerConv",
        "price": { "currency": "EUR", "model": "fixed", "amount_minor": 3_500, "tax_included": true },
        "accepts": [{ "kind": "currency", "methods": ["cash"], "payee": "A. Gardener" }]
    })
}

#[tokio::test]
async fn intent_set_answers_each_refusal_code() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let now = now_secs();

    let mut price_on_a_want = want_params("want-1", "Rice", now);
    price_on_a_want["price"] =
        json!({ "currency": "INR", "model": "fixed", "amount_minor": 100, "tax_included": true });
    let (w, _) = post_rpc(&h, "intent.set", Some(price_on_a_want)).await;
    assert_eq!(code(&w), "field-not-for-kind");
    assert_eq!(field(&w), "price");

    let mut deal_terms_on_a_want = want_params("want-2", "Rice", now);
    deal_terms_on_a_want["deal_terms"] = json!({
        "cancellation_terms": { "lang": "en", "text": "None" },
        "refund_terms": { "lang": "en", "text": "None" },
        "dispute_path": { "lang": "en", "text": "Write" },
        "quote_valid_secs": 3_600
    });
    let (w, _) = post_rpc(&h, "intent.set", Some(deal_terms_on_a_want)).await;
    assert_eq!(code(&w), "field-not-for-kind");
    assert_eq!(field(&w), "deal_terms");

    let mut too_many = offering();
    too_many["accepts"] = json!([
        { "kind": "currency", "payee": "A" },
        { "kind": "eep" },
        { "kind": "currency", "payee": "B" },
        { "kind": "eep" }
    ]);
    let (w, _) = post_rpc(&h, "intent.set", Some(too_many)).await;
    assert_eq!(code(&w), "accepts-too-many");

    let mut duplicate = offering();
    duplicate["accepts"] = json!([{ "kind": "eep" }, { "kind": "eep" }]);
    let (w, _) = post_rpc(&h, "intent.set", Some(duplicate)).await;
    assert_eq!(code(&w), "accepts-duplicate-kind");

    let mut no_price = offering();
    no_price.as_object_mut().unwrap().remove("price");
    let (w, _) = post_rpc(&h, "intent.set", Some(no_price)).await;
    assert_eq!(code(&w), "price-required");

    let mut no_categories = offering();
    no_categories["accepts"] = json!([{ "kind": "goods-or-service", "categories": [] }]);
    let (w, _) = post_rpc(&h, "intent.set", Some(no_categories)).await;
    assert_eq!(code(&w), "accepts-categories");

    let mut no_want = want_params("want-3", "Rice", now);
    no_want.as_object_mut().unwrap().remove("want");
    let (w, _) = post_rpc(&h, "intent.set", Some(no_want)).await;
    assert_eq!(code(&w), "want-required");

    let mut empty_description = want_params("want-4", "Rice", now);
    empty_description["want"]["description"]["text"] = json!("   ");
    let (w, _) = post_rpc(&h, "intent.set", Some(empty_description)).await;
    assert_eq!(code(&w), "want-description");

    let mut no_want_categories = want_params("want-5", "Rice", now);
    no_want_categories["categories"] = json!([]);
    let (w, _) = post_rpc(&h, "intent.set", Some(no_want_categories)).await;
    assert_eq!(code(&w), "want-categories");

    let mut no_gives = want_params("want-6", "Rice", now);
    no_gives["want"]["gives"] = json!([]);
    let (w, _) = post_rpc(&h, "intent.set", Some(no_gives)).await;
    assert_eq!(code(&w), "want-gives");

    let mut box_area = want_params("want-7", "Rice", now);
    box_area["want"]["area"] = json!({
        "kind": "bbox",
        "min_lat_e6": 0, "min_lon_e6": 0, "max_lat_e6": 10_000, "max_lon_e6": 10_000
    });
    let (w, _) = post_rpc(&h, "intent.set", Some(box_area)).await;
    assert_eq!(code(&w), "want-area");

    let mut past_close = want_params("want-8", "Rice", now);
    past_close["want"]["closes_at_secs"] = json!(1);
    let (w, _) = post_rpc(&h, "intent.set", Some(past_close)).await;
    assert_eq!(code(&w), "want-close-time");

    let mut backwards = want_params("want-9", "Rice", now);
    backwards["want"]["window"] = json!({ "earliest_secs": 2_000, "latest_secs": 1_000 });
    let (w, _) = post_rpc(&h, "intent.set", Some(backwards)).await;
    assert_eq!(code(&w), "want-window");

    let mut zero_budget = want_params("want-10", "Rice", now);
    zero_budget["want"]["budget"] = json!({ "currency": "INR", "max_minor": 0 });
    let (w, _) = post_rpc(&h, "intent.set", Some(zero_budget)).await;
    assert_eq!(code(&w), "want-budget");

    let mut bad_translation = full_offering_params("translated-list", "Translated list");
    bad_translation["service"]["includes"] = json!(["one"]);
    bad_translation["translations"] = json!([{
        "lang": "hi",
        "title": "अनुवाद",
        "includes": []
    }]);
    let (w, _) = post_rpc(&h, "intent.set", Some(bad_translation)).await;
    assert_eq!(code(&w), "service-list-translation");
}

#[tokio::test]
async fn a_want_with_as_listed_input_is_refused_before_defaults() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let now = now_secs();

    for (name, value) in
        [("acceptance", json!("instant")), ("not_limited", json!(true)), ("instant_cap", json!(7))]
    {
        let mut want = want_params(&format!("want-{name}"), "Rice", now);
        want[name] = value;
        let (w, _) = post_rpc(&h, "intent.set", Some(want)).await;
        assert_eq!(code(&w), "field-not-for-kind", "{name}");
        assert_eq!(field(&w), name);
    }
}

#[tokio::test]
async fn one_identity_saves_an_offering_and_a_want() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let now = now_secs();

    let (offer, _) = post_rpc(&h, "intent.set", Some(offering())).await;
    let offer_id = offer["result"]["intent_id"].as_str().unwrap().to_string();
    let (want, _) =
        post_rpc(&h, "intent.set", Some(want_params("one-identity", "Rice", now))).await;
    let want_id = want["result"]["intent_id"].as_str().unwrap().to_string();
    assert_ne!(offer_id, want_id, "the kind is part of the id");

    let (got_offer, _) = post_rpc(&h, "intent.get", Some(json!({ "intent_id": offer_id }))).await;
    assert_eq!(got_offer["result"]["kind"], "offer");
    let (got_want, _) = post_rpc(&h, "intent.get", Some(json!({ "intent_id": want_id }))).await;
    assert_eq!(got_want["result"]["kind"], "want");
}

#[tokio::test]
async fn intent_list_lists_offerings_unless_asked() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let now = now_secs();

    let (offer, _) = post_rpc(&h, "intent.set", Some(offering())).await;
    let offer_id = offer["result"]["intent_id"].as_str().unwrap().to_string();
    let (want, _) = post_rpc(&h, "intent.set", Some(want_params("listed-want", "Rice", now))).await;
    let want_id = want["result"]["intent_id"].as_str().unwrap().to_string();

    let (default, _) = post_rpc(&h, "intent.list", Some(json!({}))).await;
    let ids: Vec<&str> = default["result"]["intents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["intent_id"].as_str().unwrap())
        .collect();
    assert!(ids.contains(&offer_id.as_str()));
    assert!(!ids.contains(&want_id.as_str()), "a want is not listed by default");

    let (wants, _) = post_rpc(&h, "intent.list", Some(json!({ "kind": "want" }))).await;
    let ids: Vec<&str> = wants["result"]["intents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["intent_id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, vec![want_id.as_str()]);
}

#[tokio::test]
async fn a_want_does_not_count_against_the_publication_limit() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let now = now_secs();
    let (_, _) = post_rpc(
        &h,
        "intent.set-limits",
        Some(json!({ "window_secs": 3_600, "max_per_window": 20 })),
    )
    .await;

    for i in 0..21 {
        let (saved, _) =
            post_rpc(&h, "intent.set", Some(want_params(&format!("limit-want-{i}"), "Rice", now)))
                .await;
        assert!(saved.get("result").is_some(), "want {i} is saved: {saved}");
    }
    let (offer, _) = post_rpc(&h, "intent.set", Some(offering())).await;
    assert!(offer.get("result").is_some(), "the offering still saves: {offer}");
}

#[tokio::test]
async fn translated_service_lists_round_trip() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;

    let mut params = offering();
    params["service"] = json!({
        "duration_secs": 3_600,
        "includes": ["clippings removed", "ladders"],
        "excludes": [],
        "prerequisites": []
    });
    params["translations"] = json!([{
        "lang": "hi",
        "title": "झाड़ी काटना",
        "includes": ["कतरन हटाई", "सीढ़ियाँ"]
    }]);
    let (saved, _) = post_rpc(&h, "intent.set", Some(params)).await;
    let id = saved["result"]["intent_id"].as_str().unwrap();
    let (got, _) = post_rpc(&h, "intent.get", Some(json!({ "intent_id": id }))).await;
    let envelope: Value =
        serde_json::from_str(got["result"]["envelope"].as_str().unwrap()).expect("envelope");
    let includes = &envelope["payload"]["translations"][0]["includes"];
    assert_eq!(includes, &json!(["कतरन हटाई", "सीढ़ियाँ"]));
}

#[tokio::test]
async fn full_service_lists_in_five_languages_are_too_large() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;

    let item = "x".repeat(128);
    let list: Vec<String> = (0..32).map(|_| item.clone()).collect();
    let translated_list = json!(list.clone());
    let translations = ["hi", "fr", "de", "es"]
        .into_iter()
        .map(|lang| {
            json!({
                "lang": lang,
                "title": "t".repeat(160),
                "summary": "s".repeat(2048),
                "includes": translated_list,
                "excludes": translated_list,
                "prerequisites": translated_list,
            })
        })
        .collect::<Vec<_>>();
    let mut params = offering();
    params["title"] = json!("t".repeat(160));
    params["summary"] = json!("s".repeat(2048));
    params["service"] = json!({
        "duration_secs": 3_600,
        "includes": list.clone(),
        "excludes": list.clone(),
        "prerequisites": list,
    });
    params["translations"] = json!(translations);

    let (w, _) = post_rpc(&h, "intent.set", Some(params)).await;
    assert_eq!(code(&w), "intent-too-large");
    assert!(w["error"]["data"]["bytes"].as_u64().unwrap() > 65_536);
    assert_eq!(w["error"]["data"]["max"], 65_536);
}
