//! Dual-build parity for hard browse filters, relevance order, the exchange
//! wire slot and finding offerings for a want.

use serde_json::{Value, json};
use syneroym_data_db::host_store::{QueryOptions, RecordWriteValue};
use syneroym_roym_core::{browse::BrowseQuery, clock, services};

use super::{fixtures::*, fixtures_filters::*, fixtures_status::*, helpers::*};

async fn search_both(h: &Harness, query: Value) -> (Value, Value) {
    let (w, n) = both_rpc(h, "exchange.search", json!({ "query": query })).await;
    assert_eq!(stripped(&w), stripped(&n), "exchange.search parity");
    assert!(w["result"].is_object(), "exchange.search failed: {w}");
    (w, n)
}

fn sorted_result_ids(answer: &Value) -> Vec<String> {
    let mut ids: Vec<String> = answer["result"]["results"]
        .as_array()
        .expect("results array")
        .iter()
        .map(|row| row["intent_id"].as_str().expect("intent id").to_string())
        .collect();
    ids.sort();
    ids
}

async fn assert_queries_match_fixture(
    h: &Harness,
    queries: Vec<Value>,
    intents: &[FilterOffering],
    now: u64,
) {
    for mut query in queries {
        query["page"] = json!({ "size": 50 });
        let (w, _) = search_both(h, query.clone()).await;
        let parsed: BrowseQuery = serde_json::from_value(query.clone()).unwrap();
        let (expected_ids, expected_other_currency) = evaluate_fixture(&parsed, intents, now);
        assert_eq!(
            sorted_result_ids(&w),
            expected_ids,
            "results differ from the evaluator for query {query}: {w}"
        );
        if parsed.price.is_some() {
            assert_eq!(
                w["result"]["skipped_currency"]["count"].as_u64().unwrap() as usize,
                expected_other_currency,
                "other-currency count differs for {query}: {w}"
            );
        }
        if parsed.categories.is_some() {
            assert_eq!(
                w["result"]["facets"]["categories"],
                json!([]),
                "a categories query must carry no category facet: {w}"
            );
        } else {
            assert_eq!(
                w["result"]["facets"]["categories"],
                expected_category_facets(&parsed, intents, now),
                "category facet differs from the evaluator for {query}: {w}"
            );
        }
    }
}

#[tokio::test]
async fn scenario_333_filter_fields_match_the_evaluator_over_real_sqlite_parity() {
    let h = harness().await;
    let fixture = seed_filter_fixture(&h).await;
    let now = clock::now_secs();
    let offer_queries = vec![
        json!({ "price": { "currency": "EUR", "max_minor": 8_000 } }),
        json!({
            "price": { "currency": "EUR", "max_minor": 8_000 },
            "include_unpriced": true
        }),
        json!({
            "area": { "kind": "circle", "lat_e6": 52_520_000, "lon_e6": 13_405_000, "radius_m": 10_000 }
        }),
        json!({
            "area": { "kind": "circle", "lat_e6": 52_520_000, "lon_e6": 13_405_000, "radius_m": 10_000 },
            "include_remote": true
        }),
        json!({ "in_return": [{ "kind": "currency" }] }),
        json!({ "in_return": [{ "kind": "eep" }] }),
        json!({ "in_return": [{ "kind": "goods-or-service", "categories": ["clothing"] }] }),
        json!({ "in_return": [{ "kind": "goods-or-service", "categories": ["food"] }] }),
        json!({ "categories": ["clothing", "food"] }),
        json!({ "category": "goods" }),
        json!({
            "categories": ["clothing"],
            "price": { "currency": "EUR", "max_minor": 5_000 },
            "include_unpriced": true,
            "include_remote": true,
            "in_return": [{ "kind": "currency" }, { "kind": "eep" }],
            "area": { "kind": "circle", "lat_e6": 52_520_000, "lon_e6": 13_405_000, "radius_m": 10_000 }
        }),
    ];
    assert_queries_match_fixture(&h, offer_queries, &fixture.offerings, now).await;
    let want_queries = vec![
        json!({ "kind": "want", "in_return": [{ "kind": "goods-or-service", "categories": ["grain"] }] }),
        json!({ "kind": "want", "in_return": [{ "kind": "goods-or-service", "categories": ["wheat"] }] }),
        json!({ "kind": "want", "in_return": [{ "kind": "eep" }] }),
        json!({ "kind": "want", "in_return": [{ "kind": "currency" }] }),
    ];
    assert_queries_match_fixture(&h, want_queries, &fixture.wants, now).await;
}

#[tokio::test]
async fn scenario_334_a_words_in_a_wants_description_find_it_parity() {
    let h = harness().await;
    ensure_filter_exchange(&h).await;
    let now = wall_now();
    let mut params = want_params("description-word-want", "Need an item", now);
    params["categories"] = json!(["gardening"]);
    params["summary"] = json!("Short summary without the target word.");
    params["want"]["description"] =
        json!({ "lang": "en", "text": "Blue-green zeppelin lantern for evening work" });
    let (sw, sn) = both_rpc(&h, "intent.set", params).await;
    assert_eq!(stripped(&sw), stripped(&sn));
    let intent_id = sw["result"]["intent_id"].as_str().expect("want id").to_string();
    let (gw, _) = both_rpc(&h, "intent.get", json!({ "intent_id": intent_id })).await;
    let envelope = gw["result"]["envelope"].as_str().expect("want envelope").to_string();
    let (pw, pn) = publish_signed_offering(&h, &envelope).await;
    assert!(pw["result"]["intent_id"].is_string(), "{pw}");
    assert!(pn["result"]["intent_id"].is_string(), "{pn}");

    let (w, _) =
        search_both(&h, json!({ "kind": "want", "text": "zeppelin", "sort": "relevance" })).await;
    let hits = w["result"]["results"].as_array().unwrap();
    assert_eq!(hits.len(), 1, "{w}");
    assert_eq!(hits[0]["intent_id"], intent_id);

    let (miss, _) =
        search_both(&h, json!({ "kind": "want", "text": "colloquial", "sort": "relevance" })).await;
    assert_eq!(miss["result"]["results"], json!([]), "{miss}");
}

async fn wire_slots_rows(h: &Harness, wasm: bool) -> usize {
    service_row_count(h, wasm, "exchange", "wire_slots").await
}

async fn bump_slot_counter_to_limit(h: &Harness, limit: u64) {
    for wasm in [true, false] {
        let (storage, ks) =
            if wasm { (&h.wasm_storage, &h.wasm_ks) } else { (&h.native_storage, &h.native_ks) };
        let db = storage.open_service_db(&did_for_service("exchange"), ks).await.unwrap();
        let page = db
            .query(
                "wire_slots",
                &QueryOptions { filter: None, limit: Some(100), cursor: None },
                None,
            )
            .await
            .unwrap();
        let counter = page
            .value
            .records
            .iter()
            .find(|row| row.id.starts_with("count:slot:"))
            .unwrap_or_else(|| panic!("wasm={wasm}: no slot counter row"));
        let write = RecordWriteValue {
            id: counter.id.clone(),
            payload: serde_json::to_vec(&json!({ "n": limit })).unwrap(),
        };
        db.put("wire_slots", &write, "seed", None).await.unwrap();
    }
}

async fn put_old_slot_row(h: &Harness, id: &str) {
    for wasm in [true, false] {
        let (storage, ks) =
            if wasm { (&h.wasm_storage, &h.wasm_ks) } else { (&h.native_storage, &h.native_ks) };
        let db = storage.open_service_db(&did_for_service("exchange"), ks).await.unwrap();
        let write = RecordWriteValue {
            id: id.to_string(),
            payload: serde_json::to_vec(&json!({ "n": 1 })).unwrap(),
        };
        db.put("wire_slots", &write, "seed", None).await.unwrap();
    }
}

#[tokio::test]
async fn scenario_335_exchange_wire_slot_limit_counts_and_drive_prune_parity() {
    let h = harness().await;
    ensure_filter_exchange(&h).await;
    let (intent_id, _) = save_and_publish_offering(&h, filter_offering_params().remove(0)).await;
    assert_eq!(wire_slots_rows(&h, true).await, 2);
    assert_eq!(wire_slots_rows(&h, false).await, 2);

    // The node's own exchange as a find source goes through
    // `CallTarget::Service` and writes no slot row: the caller is `Internal`
    // or matches the exchange's own DID.
    let (info, _) = both_rpc(&h, "exchange.info", json!({})).await;
    let address = info["result"]["address"].as_str().expect("exchange address").to_string();
    let (aw, an) = both_rpc(&h, "exchange.add-source", json!({ "did": address })).await;
    assert_eq!(stripped(&aw), stripped(&an));
    let (fw, fn_res) = both_rpc(&h, "exchange.find", json!({ "query": {} })).await;
    assert_eq!(stripped(&fw), stripped(&fn_res));
    let hits = fw["result"]["hits"].as_array().unwrap();
    assert!(
        hits.iter().any(|hit| hit["intent_id"] == intent_id),
        "own exchange source returns the published offering: {fw}"
    );
    assert_eq!(wire_slots_rows(&h, true).await, 2);
    assert_eq!(wire_slots_rows(&h, false).await, 2);

    // Anonymous wire calls succeed and write no slot.
    let search = env("exchange.search", json!({ "query": {} }));
    for _ in 0..2 {
        let (w, n) = h.wire_invoke_as(services::EXCHANGE, &search, anon_wire_caller()).await;
        assert_eq!(stripped(&w), stripped(&n));
        assert!(w["result"].is_object(), "anonymous search: {w}");
    }
    assert_eq!(wire_slots_rows(&h, true).await, 2);
    assert_eq!(wire_slots_rows(&h, false).await, 2);

    // Moving the caller's counter to the limit makes the next verified call
    // rate-limited before any work, while an anonymous call still answers.
    bump_slot_counter_to_limit(&h, 600).await;
    let (rw, rn) = h.wire_invoke(services::EXCHANGE, &env("exchange.info", json!({}))).await;
    assert_eq!(stripped(&rw), stripped(&rn));
    assert_eq!(rw["error"]["code"], -32602, "{rw}");
    assert_eq!(rw["error"]["message"], "rate-limited", "{rw}");
    assert!(rw["error"].get("data").is_none(), "{rw}");
    let (aw2, an2) = h.wire_invoke_as(services::EXCHANGE, &search, anon_wire_caller()).await;
    assert_eq!(stripped(&aw2), stripped(&an2));
    assert!(aw2["result"].is_object(), "anonymous search past the verified limit: {aw2}");

    // The drive deletes counter rows of past hours on both builds.
    let now = clock::now_secs();
    let old_bucket = now / 3_600 - 2;
    let old_id = format!("count:slot:4095:{old_bucket}");
    put_old_slot_row(&h, &old_id).await;
    assert_eq!(wire_slots_rows(&h, true).await, 3);
    assert_eq!(wire_slots_rows(&h, false).await, 3);
    let (dw, _) = drive_wasm_timed(&h, "exchange").await;
    assert!(dw["result"].is_object(), "wasm drive: {dw}");
    let dn = drive_native_local(&h, "exchange").await;
    assert!(dn["result"].is_object(), "native drive: {dn}");
    assert_eq!(wire_slots_rows(&h, true).await, 2);
    assert_eq!(wire_slots_rows(&h, false).await, 2);
}

async fn seed_relevance_rows(h: &Harness, count_food: usize, count_high: usize, count_low: usize) {
    let now = clock::now_secs();
    let mut index_rows = Vec::new();
    let mut publication_rows = Vec::new();
    let mut push = |intent_id: &str, category: &str, text: &str| {
        let record_id = format!("rec_{intent_id}");
        let (row, publication) =
            seeded_offer_row(intent_id, &record_id, "Seed", category, text, now);
        index_rows.push((format!("{intent_id}#0"), serde_json::to_vec(&row).unwrap()));
        publication_rows.push((record_id, serde_json::to_vec(&publication).unwrap()));
    };
    for i in 0..count_food {
        push(&format!("int_food_{i:04}"), "food", "garden");
    }
    for i in 0..count_high {
        push(&format!("int_zz_high_{i:04}"), "clothing", "garden garden garden garden garden");
    }
    for i in 0..count_low {
        let mut text = String::from("garden");
        for word in 0..120 {
            text.push(' ');
            text.push_str(&format!("unrelated{word}"));
        }
        push(&format!("int_aa_low_{i:04}"), "clothing", &text);
    }
    for wasm in [true, false] {
        seed_service_rows(h, wasm, "exchange", "search_index", &index_rows).await;
        seed_service_rows(h, wasm, "exchange", "publications", &publication_rows).await;
    }
}

#[tokio::test]
async fn scenario_336_ranked_search_returns_the_best_two_hundred_parity() {
    let h = harness().await;
    ensure_filter_exchange(&h).await;
    let (warm, _) = both_rpc(&h, "exchange.search", json!({ "query": {} })).await;
    assert!(warm["result"].is_object(), "warm search: {warm}");
    seed_relevance_rows(&h, 200, 150, 150).await;

    let mut query = json!({
        "category": "clothing",
        "text": "garden",
        "sort": "relevance",
        "page": { "size": 50 }
    });
    let mut collected: Vec<String> = Vec::new();
    for page in 0..4 {
        let (w, _) = search_both(&h, query.clone()).await;
        let results = w["result"]["results"].as_array().unwrap();
        if page == 0 {
            assert_eq!(results.len(), 50, "{w}");
            assert_eq!(w["result"]["truncated"]["results"], true, "{w}");
            for row in results {
                let id = row["intent_id"].as_str().unwrap();
                assert!(
                    id.starts_with("int_zz_high_"),
                    "page one holds the best text matches: {id}"
                );
            }
        }
        collected.extend(results.iter().map(|row| row["intent_id"].as_str().unwrap().to_string()));
        match w["result"]["next_cursor"].as_str() {
            Some(cursor) => query["page"]["cursor"] = json!(cursor),
            None => break,
        }
    }
    assert_eq!(collected.len(), 200, "the read cut keeps 200 offerings");
    let high = collected.iter().filter(|id| id.starts_with("int_zz_high_")).count();
    let low = collected.iter().filter(|id| id.starts_with("int_aa_low_")).count();
    assert_eq!(high, 150, "all 150 strong matches survive the 200 cut");
    assert_eq!(low, 50, "only the best 50 of the weaker matches survive");
    assert!(
        collected.iter().all(|id| !id.starts_with("int_food_")),
        "a non-matching category never fills the ranked read"
    );

    let (nw, _) = search_both(&h, json!({ "sort": "relevance" })).await;
    let n_results = nw["result"]["results"].as_array().unwrap();
    assert_eq!(n_results.len(), 20, "the default page holds 20");
    assert_eq!(
        nw["result"]["truncated"]["results"], true,
        "the no-text relevance read reports its first-200-by-id cut: {nw}"
    );
    for row in n_results {
        let id = row["intent_id"].as_str().unwrap();
        assert!(id.starts_with("int_aa_low_"), "the no-text read keeps the first ids: {id}");
    }
}

#[tokio::test]
async fn scenario_336_all_new_fields_with_relevance_agree_on_both_builds() {
    let h = harness().await;
    let fixture = seed_filter_fixture(&h).await;
    let query = json!({
        "kind": "offer",
        "categories": ["clothing", "gardening"],
        "price": { "currency": "EUR", "max_minor": 6_000 },
        "include_unpriced": true,
        "include_remote": true,
        "in_return": [{ "kind": "currency" }, { "kind": "eep" }],
        "area": { "kind": "circle", "lat_e6": 52_520_000, "lon_e6": 13_405_000, "radius_m": 10_000 },
        "text": "garden kurta",
        "sort": "relevance",
        "page": { "size": 50 }
    });
    let (w, _) = search_both(&h, query.clone()).await;
    let results = w["result"]["results"].as_array().unwrap();
    assert!(!results.is_empty(), "{w}");
    assert_eq!(w["result"]["facets"]["categories"], json!([]), "{w}");

    let mut without_text = query;
    without_text.as_object_mut().unwrap().remove("text");
    let parsed: BrowseQuery = serde_json::from_value(without_text).unwrap();
    let (expected_ids, _) = evaluate_fixture(&parsed, &fixture.offerings, clock::now_secs());
    for row in results {
        let id = row["intent_id"].as_str().unwrap();
        assert!(
            expected_ids.contains(&id.to_string()),
            "a result failed a hard filter: {id} not in {expected_ids:?}: {w}"
        );
    }
    let first_title = results[0]["envelope"]
        .as_str()
        .and_then(|text| serde_json::from_str::<Value>(text).ok())
        .and_then(|env| env["payload"]["title"].as_str().map(str::to_string))
        .unwrap_or_default();
    assert!(
        first_title.to_lowercase().contains("kurta")
            || first_title.to_lowercase().contains("garden"),
        "unexpected first result title: {first_title}"
    );
}

#[tokio::test]
async fn scenario_337_find_for_want_refusals_and_fitting_result_parity() {
    let h = harness().await;
    ensure_filter_exchange(&h).await;

    let fit = json!({
        "slug": "find-want-fit",
        "lang": "en",
        "title": "Garden bench",
        "summary": "Sturdy garden bench.",
        "categories": ["clothing"],
        "conversation_address": "did:key:zListingOwnerConv",
        "shop_address": did_for_service("catalog"),
        "price": { "currency": "EUR", "model": "fixed", "amount_minor": 3_000, "tax_included": true },
        "accepts": [],
        "location": { "where": "remote", "address_disclosure": "on-agreement" }
    });
    let (fit_id, _) = save_and_publish_offering(&h, fit).await;
    let goods = json!({
        "slug": "find-want-goods",
        "lang": "en",
        "title": "Garden bench goods",
        "summary": "Takes only goods.",
        "categories": ["clothing"],
        "conversation_address": "did:key:zListingOwnerConv",
        "shop_address": did_for_service("catalog"),
        "price": { "currency": "EUR", "model": "fixed", "amount_minor": 3_000, "tax_included": true },
        "accepts": [{ "kind": "goods-or-service", "categories": ["food"] }],
        "location": { "where": "remote", "address_disclosure": "on-agreement" }
    });
    let (goods_id, _) = save_and_publish_offering(&h, goods).await;

    let now = wall_now();
    let mut want = want_params("find-want-source", "Garden bench", now);
    want["categories"] = json!(["clothing"]);
    want["want"]["description"] = json!({ "lang": "en", "text": "Need a garden bench" });
    want["want"]["gives"] = json!([
        { "kind": "currency", "methods": ["cash"] },
        { "kind": "eep" }
    ]);
    want["want"]["budget"] = json!({ "currency": "EUR", "max_minor": 50_000 });
    let (sw, sn) = both_rpc(&h, "intent.set", want.clone()).await;
    assert_eq!(stripped(&sw), stripped(&sn));
    let want_id = sw["result"]["intent_id"].as_str().expect("want id").to_string();

    let address = both_rpc(&h, "exchange.info", json!({})).await.0["result"]["address"]
        .as_str()
        .expect("exchange address")
        .to_string();
    let (aw, an) = both_rpc(&h, "exchange.add-source", json!({ "did": address })).await;
    assert_eq!(stripped(&aw), stripped(&an));

    let (fw, fn_res) =
        both_rpc(&h, "exchange.find-for-want", json!({ "intent_id": want_id })).await;
    assert_eq!(stripped(&fw), stripped(&fn_res));
    let hit_ids: Vec<&str> = fw["result"]["hits"]
        .as_array()
        .expect("hits array")
        .iter()
        .map(|hit| hit["intent_id"].as_str().unwrap())
        .collect();
    assert!(hit_ids.contains(&fit_id.as_str()), "fitting offering found: {fw}");
    assert!(!hit_ids.contains(&goods_id.as_str()), "goods-only offering excluded: {fw}");

    let (uw, un) =
        both_rpc(&h, "exchange.find-for-want", json!({ "intent_id": "int_missing" })).await;
    assert_eq!(stripped(&uw), stripped(&un));
    assert_eq!(uw["error"]["data"]["code"], "want-unknown", "{uw}");

    let (nw, nn) = both_rpc(&h, "exchange.find-for-want", json!({ "intent_id": fit_id })).await;
    assert_eq!(stripped(&nw), stripped(&nn));
    assert_eq!(nw["error"]["data"]["code"], "not-a-want", "{nw}");

    let (ww, wn) = both_rpc(&h, "intent.withdraw", json!({ "intent_id": want_id })).await;
    assert_eq!(stripped(&ww), stripped(&wn));
    let (cw, cn) = both_rpc(&h, "exchange.find-for-want", json!({ "intent_id": want_id })).await;
    assert_eq!(stripped(&cw), stripped(&cn));
    assert_eq!(cw["error"]["data"]["code"], "want-closed", "{cw}");
}
