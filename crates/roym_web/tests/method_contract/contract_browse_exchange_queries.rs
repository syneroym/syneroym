//! Contract rows for `exchange.search` filtering, facets, issuer evidence
//! deduping, moderation filtering, area filtering, read limits, and query
//! speed.

use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use syneroym_data_db::host_store::RecordWriteValue;
use syneroym_roym_core::{
    browse::{EXCHANGE_READ_LIMIT, MAX_ATTRIBUTE_FILTERS, MAX_IN_VALUES, MAX_PAGE_SIZE},
    intent::{INTENT_VERSION, IntentKind, derive_intent_id},
    record::{Envelope, RECORD_INTENT},
};
use syneroym_signed_record::RecordDraft;

use super::{
    fixtures::{
        both_rpc, drive_exchange, enrol_signing, ensure_synorg, exchange_set_settings,
        full_offering_params, peer_did, set_and_get, set_membership_authority_with, sign_as_peer,
        wall_now, want_params,
    },
    helpers::{Harness, did_for_service, harness, owner_did},
    trust_fixtures::{
        fixture_credential_expires_at_secs, issue_credential, stranger_did, stranger_identity,
    },
};

async fn publish(h: &Harness, env: &str) {
    let (pw, pn) = both_rpc(h, "exchange.publish", json!({ "envelope": env })).await;
    assert_eq!(pw, pn);
    assert!(pw["result"]["record_id"].is_string(), "{pw}");
}

async fn setup_clothing_synorg(h: &Harness, extra_members: &[&str]) {
    ensure_synorg(h).await;
    let cats = json!(["clothing", "gardening", "outdoor", "tools"]);
    set_membership_authority_with(
        h,
        "Clothing Guild",
        &["clothing", "gardening", "outdoor", "tools"],
    )
    .await;
    exchange_set_settings(
        h,
        json!({
            "name": "Clothing Guild",
            "rules": "r",
            "area": [],
            "categories": cats,
            "support_contact": "s@example.org",
            "dispute_path": "d",
            "retention_secs": 2_592_000,
            "publication_limits": { "window_secs": 86400, "max_per_window": 100 }
        }),
    )
    .await;
    let exp = fixture_credential_expires_at_secs();
    for member in std::iter::once(owner_did().as_str()).chain(extra_members.iter().copied()) {
        both_rpc(
            h,
            "credential.issue",
            json!({ "member_did": member, "categories": cats, "expires_at_secs": exp }),
        )
        .await;
    }
    enrol_signing(h, "catalog").await;
}

async fn save_and_publish_clothing(
    h: &Harness,
    slug: &str,
    title: &str,
    fabric: &str,
    amount_minor: u64,
    currency: &str,
) -> String {
    let mut params = full_offering_params(slug, title);
    params["categories"] = json!(["clothing"]);
    params["attributes"] = json!([{ "code": "fabric", "value": fabric }]);
    params["price"] = json!({
        "currency": currency,
        "model": "fixed",
        "amount_minor": amount_minor,
        "tax_included": true
    });
    params["variants"] = json!([
        {
            "variant_id": "m",
            "label": { "lang": "en", "text": "Size M" },
            "attributes": [{ "code": "size", "value": "m" }],
            "amount_minor": amount_minor
        },
        {
            "variant_id": "l",
            "label": { "lang": "en", "text": "Size L" },
            "attributes": [{ "code": "size", "value": "l" }],
            "amount_minor": amount_minor + 100
        }
    ]);
    let (id, gw, _) = set_and_get(h, params).await;
    let env = gw["result"]["envelope"].as_str().unwrap().to_string();
    publish(h, &env).await;
    id
}

fn titles(answer: &Value) -> Vec<String> {
    answer["results"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|r| {
            let env = Envelope::from_json(r["envelope"].as_str()?).ok()?;
            env.payload.get("title")?.as_str().map(str::to_string)
        })
        .collect()
}

fn facet_count(answer: &Value, attr_code: &str, val_code: &str) -> u64 {
    answer["facets"]["attributes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|attr| attr["code"] == attr_code)
        .and_then(|attr| attr["values"].as_array())
        .and_then(|vals| vals.iter().find(|v| v["code"] == val_code))
        .and_then(|v| v["count"].as_u64())
        .unwrap_or(0)
}

#[tokio::test]
async fn exchange_browse_filters_by_price_and_counts_other_currencies() {
    let h = harness().await;
    setup_clothing_synorg(&h, &[]).await;
    save_and_publish_clothing(&h, "eur-cheap", "Cheap EUR", "cotton", 2_500, "EUR").await;
    save_and_publish_clothing(&h, "eur-pricey", "Pricey EUR", "cotton", 9_000, "EUR").await;
    save_and_publish_clothing(&h, "inr-one", "INR Kurta", "cotton", 120_000, "INR").await;

    let (bw, bn) = both_rpc(
        &h,
        "exchange.search",
        json!({ "query": json!({
            "category": "clothing",
            "price": { "currency": "EUR", "max_minor": 4_000 }
        }) }),
    )
    .await;
    assert_eq!(bw, bn);
    let r = &bw["result"];
    assert_eq!(titles(r), vec!["Cheap EUR"]);
    assert_eq!(r["skipped_currency"], json!({ "count": 1, "at_least": false }), "{r}");
}

#[tokio::test]
async fn exchange_browse_facets_count_without_their_own_filter() {
    let h = harness().await;
    setup_clothing_synorg(&h, &[]).await;
    save_and_publish_clothing(&h, "fac-cotton", "Cotton Kurta", "cotton", 3_000, "EUR").await;
    save_and_publish_clothing(&h, "fac-silk", "Silk Kurta", "silk", 4_000, "EUR").await;

    let (bw, bn) = both_rpc(
        &h,
        "exchange.search",
        json!({ "query": json!({
            "category": "clothing",
            "attributes": [{ "op": "eq", "code": "fabric", "value": "cotton" }]
        }) }),
    )
    .await;
    assert_eq!(bw, bn);
    let r = &bw["result"];
    assert_eq!(titles(r), vec!["Cotton Kurta"]);
    assert_eq!(facet_count(r, "fabric", "cotton"), 1, "{r}");
    assert_eq!(facet_count(r, "fabric", "silk"), 1, "{r}");
    assert_eq!(facet_count(r, "size", "m"), 1, "{r}");
    assert_eq!(facet_count(r, "size", "l"), 1, "{r}");
}

#[tokio::test]
async fn exchange_browse_sends_each_issuers_evidence_once() {
    let h = harness().await;
    let peer = peer_did();
    setup_clothing_synorg(&h, &[&peer]).await;

    save_and_publish_clothing(&h, "iss-own-1", "Owner One", "cotton", 2_000, "EUR").await;
    save_and_publish_clothing(&h, "iss-own-2", "Owner Two", "cotton", 2_200, "EUR").await;

    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    let peer_id = derive_intent_id(&peer, IntentKind::Offer, "iss-peer-1").unwrap();
    let mut payload = full_offering_params("iss-peer-1", "Peer One");
    payload["intent_id"] = json!(peer_id);
    payload["kind"] = json!("offer");
    payload["status"] = json!("active");
    payload["categories"] = json!(["clothing"]);
    let peer_env = sign_as_peer(RECORD_INTENT, INTENT_VERSION, &peer_id, payload, None, now);
    publish(&h, &peer_env).await;

    let (bw, bn) =
        both_rpc(&h, "exchange.search", json!({ "query": json!({ "category": "clothing" }) }))
            .await;
    assert_eq!(bw, bn);
    let r = &bw["result"];
    assert_eq!(r["results"].as_array().unwrap().len(), 3, "{r}");
    let memberships = r["memberships"].as_array().unwrap();
    assert_eq!(memberships.len(), 2, "each member's pair must be sent once: {r}");
    let members: Vec<&str> = memberships.iter().filter_map(|p| p["member_did"].as_str()).collect();
    assert!(members.contains(&owner_did().as_str()));
    assert!(members.contains(&peer.as_str()));
    assert!(memberships.iter().all(|p| p["issuer_did"] == json!(owner_did())), "{r}");
}

#[tokio::test]
async fn exchange_browse_leaves_out_a_suspended_member() {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    let stranger = stranger_did();
    issue_credential(&h, &stranger).await;

    let (_, gw, _) = set_and_get(&h, full_offering_params("keep-owner", "Visible Owner")).await;
    publish(&h, gw["result"]["envelope"].as_str().unwrap()).await;

    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    let stranger_id = derive_intent_id(&stranger, IntentKind::Offer, "hide-stranger").unwrap();
    let mut payload = full_offering_params("hide-stranger", "Suspended Stranger");
    payload["intent_id"] = json!(stranger_id);
    payload["kind"] = json!("offer");
    payload["status"] = json!("active");
    let key = stranger_identity();
    let draft = RecordDraft {
        version: INTENT_VERSION,
        record_type: RECORD_INTENT.to_string(),
        subject: stranger_id,
        payload,
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut env, bytes) = Envelope::unsigned(draft, stranger.clone(), None, now).unwrap();
    env.attach_signature(z32::encode(&key.sign(&bytes).to_bytes())).unwrap();
    publish(&h, &env.to_json().unwrap()).await;

    both_rpc(
        &h,
        "member.suspend",
        json!({ "member_did": stranger, "rule": "conduct", "reason": "test" }),
    )
    .await;
    drive_exchange(&h).await;

    let (bw, bn) =
        both_rpc(&h, "exchange.search", json!({ "query": json!({ "category": "gardening" }) }))
            .await;
    assert_eq!(bw, bn);
    let r = &bw["result"];
    assert_eq!(titles(r), vec!["Visible Owner"]);
    let memberships = r.get("memberships").and_then(|v| v.as_array());
    assert!(
        memberships.is_none_or(|list| list.iter().all(|p| p["member_did"] != json!(stranger))),
        "{r}"
    );
}

#[tokio::test]
async fn exchange_browse_with_kind_want_answers_a_saved_want() {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    let (_, gw, _) = set_and_get(&h, full_offering_params("not-a-want", "Active Offer")).await;
    publish(&h, gw["result"]["envelope"].as_str().unwrap()).await;
    let mut params = want_params("a-saved-want", "Rice", wall_now());
    params["categories"] = json!(["gardening"]);
    let (_want_id, ww, _) = set_and_get(&h, params).await;
    publish(&h, ww["result"]["envelope"].as_str().unwrap()).await;

    let (bw, bn) =
        both_rpc(&h, "exchange.search", json!({ "query": json!({ "kind": "want" }) })).await;
    assert_eq!(bw, bn);
    let results = bw["result"]["results"].as_array().unwrap();
    assert_eq!(results.len(), 1, "{bw}");
    assert_eq!(results[0]["intent_id"], json!(_want_id), "{bw}");
    assert_eq!(bw["result"]["truncated"]["results"], false);

    let (ow, on) = both_rpc(&h, "exchange.search", json!({ "query": json!({}) })).await;
    assert_eq!(ow, on);
    assert_eq!(ow["result"]["results"].as_array().map(Vec::len), Some(1), "{ow}");
}

#[tokio::test]
async fn exchange_browse_filters_by_area() {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;

    for (slug, label) in [("area-blr", "Bengaluru"), ("area-bom", "Mumbai")] {
        let mut params = full_offering_params(slug, label);
        params["location"]["service_area"] = json!([{ "kind": "named", "label": label }]);
        let (_, gw, _) = set_and_get(&h, params).await;
        publish(&h, gw["result"]["envelope"].as_str().unwrap()).await;
    }

    let mut two_areas = full_offering_params("area-both", "Two Areas");
    two_areas["location"]["service_area"] = json!([
        { "kind": "named", "label": "Mumbai" },
        { "kind": "named", "label": "Bengaluru" }
    ]);
    let (_, gw, _) = set_and_get(&h, two_areas).await;
    publish(&h, gw["result"]["envelope"].as_str().unwrap()).await;

    let (bw, bn) = both_rpc(
        &h,
        "exchange.search",
        json!({ "query": json!({ "area": { "kind": "named", "label": "bengaluru" } }) }),
    )
    .await;
    assert_eq!(bw, bn);
    let results = bw["result"]["results"].as_array().unwrap();
    let mut got_titles = titles(&bw["result"]);
    got_titles.sort();
    assert_eq!(got_titles, vec!["Bengaluru", "Two Areas"]);
    let two_res = results
        .iter()
        .find(|r| r["envelope"].as_str().unwrap_or_default().contains("Two Areas"))
        .unwrap();
    assert_eq!(two_res["area_match"], json!({ "kind": "named", "label": "bengaluru" }));
}

async fn seed_exchange_clones(
    h: &Harness,
    template_intent_id: &str,
    template_record_id: &str,
    areas_per_offering: usize,
    offerings_count: usize,
) {
    let dir_did = did_for_service("exchange");
    let native_db = h.native_storage.open_service_db(&dir_did, &h.native_ks).await.unwrap();
    let pub_row =
        native_db.get("publications", template_record_id, None).await.unwrap().value.unwrap();
    let pub_template: Value = serde_json::from_slice(&pub_row.payload).unwrap();
    let mut idx_templates = Vec::with_capacity(areas_per_offering);
    for a in 0..areas_per_offering {
        let key = format!("{template_intent_id}#{a}");
        let row = native_db.get("search_index", &key, None).await.unwrap().value.unwrap();
        idx_templates.push(serde_json::from_slice::<Value>(&row.payload).unwrap());
    }

    for (storage, ks) in [(&h.wasm_storage, &h.wasm_ks), (&h.native_storage, &h.native_ks)] {
        let db = storage.open_service_db(&dir_did, ks).await.unwrap();
        for i in 0..offerings_count {
            let id = format!("int_seed_{i:04}");
            let rec = format!("rec_seed_{i:04}");
            let mut pub_val = pub_template.clone();
            pub_val["intent_id"] = json!(id);
            pub_val["record_id"] = json!(rec);
            let write = RecordWriteValue {
                id: rec.clone(),
                payload: serde_json::to_vec(&pub_val).unwrap(),
            };
            db.put("publications", &write, "test", None).await.unwrap();

            for (a, tmpl) in idx_templates.iter().enumerate() {
                let mut idx_val = tmpl.clone();
                idx_val["intent_id"] = json!(id);
                idx_val["record_id"] = json!(rec);
                idx_val["browse"]["intent_id"] = json!(id);
                let write = RecordWriteValue {
                    id: format!("{id}#{a}"),
                    payload: serde_json::to_vec(&idx_val).unwrap(),
                };
                db.put("search_index", &write, "test", None).await.unwrap();
            }
        }
    }
}

#[tokio::test]
async fn exchange_browse_stops_at_the_read_limit_and_says_so() {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    let (id, gw, _) = set_and_get(&h, full_offering_params("limit-seed", "Limit Seed")).await;
    let (pw, _) =
        both_rpc(&h, "exchange.publish", json!({ "envelope": gw["result"]["envelope"] })).await;
    let rec_id = pw["result"]["record_id"].as_str().unwrap().to_string();

    seed_exchange_clones(&h, &id, &rec_id, 1, EXCHANGE_READ_LIMIT + 20).await;

    let (bw, bn) =
        both_rpc(&h, "exchange.search", json!({ "query": json!({ "page": { "size": 50 } }) }))
            .await;
    assert_eq!(bw, bn);
    let r = &bw["result"];
    assert_eq!(r["truncated"]["results"], true, "{r}");
    assert_eq!(r["results"].as_array().unwrap().len(), 50);
    assert!(r["next_cursor"].is_string(), "{r}");
}

#[tokio::test]
async fn exchange_browse_stops_at_the_row_limit_with_multi_area_offerings() {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    let mut params = full_offering_params("multi-area-seed", "Multi Area Seed");
    let areas: Vec<Value> =
        (0..8).map(|i| json!({ "kind": "named", "label": format!("Zone-{i}") })).collect();
    params["location"]["service_area"] = json!(areas);
    let (id, gw, _) = set_and_get(&h, params).await;
    let (pw, _) =
        both_rpc(&h, "exchange.publish", json!({ "envelope": gw["result"]["envelope"] })).await;
    let rec_id = pw["result"]["record_id"].as_str().unwrap().to_string();

    // 105 offerings * 8 areas = 840 rows (> 800 row ceiling, < 200 distinct limit).
    seed_exchange_clones(&h, &id, &rec_id, 8, 105).await;

    let (bw, bn) = both_rpc(&h, "exchange.search", json!({ "query": json!({}) })).await;
    assert_eq!(bw, bn);
    assert_eq!(bw["result"]["truncated"]["results"], true, "840 rows must hit the 800 row cap");
}

#[tokio::test]
async fn the_largest_query_compiles_and_answers() {
    let h = harness().await;
    setup_clothing_synorg(&h, &[]).await;
    save_and_publish_clothing(&h, "largest-q", "Cotton Kurta", "cotton", 3_000, "EUR").await;

    let in_vals: Vec<Value> = (0..MAX_IN_VALUES).map(|i| json!(format!("val-{i}"))).collect();
    let mut attrs: Vec<Value> = (0..MAX_ATTRIBUTE_FILTERS - 1)
        .map(|i| json!({ "op": "in", "code": format!("attr-{i}"), "values": in_vals }))
        .collect();
    attrs.push(json!({ "op": "eq", "code": "fabric", "value": "cotton" }));

    let large_query = json!({
        "category": "clothing",
        "attributes": attrs,
        "price": { "currency": "EUR", "min_minor": 100, "max_minor": 10_000 },
        "area": { "kind": "bbox", "min_lat_e6": -10_000_000, "max_lat_e6": 10_000_000, "min_lon_e6": -10_000_000, "max_lon_e6": 10_000_000 },
        "text": "kurta",
        "sort": "newest",
        "page": { "size": MAX_PAGE_SIZE }
    });

    let t = Instant::now();
    let (bw, bn) = both_rpc(&h, "exchange.search", json!({ "query": large_query })).await;
    let elapsed_ms = t.elapsed().as_millis();
    assert_eq!(bw, bn);
    assert!(bw["result"].is_object(), "{bw}");
    eprintln!("largest exchange.search query (wasm+native): {elapsed_ms} ms");

    // Measure one result and typical MembershipEvidence bytes cleanly.
    let (plain_w, _) =
        both_rpc(&h, "exchange.search", json!({ "query": json!({ "category": "clothing" }) }))
            .await;
    let r = &plain_w["result"];
    let one_result_bytes = serde_json::to_vec(&r["results"][0]).unwrap().len();
    let one_issuer_bytes = serde_json::to_vec(&r["memberships"]).unwrap().len();
    eprintln!(
        "typical BrowseResult without thumb: {one_result_bytes} bytes; 1 issuer evidence: \
         {one_issuer_bytes} bytes"
    );
}
