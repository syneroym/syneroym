//! Shared offerings for the browse-filter parity scenarios. One list drives
//! every query so the SQL reads and the evaluator see the same facts on both
//! builds.

use serde_json::{Value, json};
use syneroym_roym_core::{
    browse::{BrowseItem, BrowseQuery, FacetRow, Skip, Verdict, evaluate, facets},
    intent::IntentPayload,
    taxonomy::{self, Taxonomy},
};
use syneroym_signed_record::Envelope;

use super::{fixtures::*, helpers::*};

/// Categories every fixture offering may name. A member credential carries
/// them all, and an open exchange lists them in its settings.
pub(crate) const FILTER_CATEGORIES: &[&str] =
    &["agriculture", "clothing", "food", "gardening", "goods", "outdoor"];

const BERLIN_LAT_E6: i64 = 52_520_000;
const BERLIN_LON_E6: i64 = 13_405_000;

#[derive(Debug, Clone)]
pub(crate) struct FilterOffering {
    pub(crate) intent_id: String,
    pub(crate) envelope: String,
}

fn base_params(slug: &str, title: &str, summary: &str, categories: Vec<&str>) -> Value {
    json!({
        "slug": slug,
        "lang": "en",
        "title": title,
        "summary": summary,
        "categories": categories,
        "conversation_address": "did:key:zListingOwnerConv",
        "shop_address": did_for_service("catalog"),
        "relationship": { "open_to": "anyone" },
    })
}

fn circle_location(where_: &str) -> Value {
    json!({
        "where": where_,
        "service_area": [{
            "kind": "circle",
            "lat_e6": BERLIN_LAT_E6,
            "lon_e6": BERLIN_LON_E6,
            "radius_m": 10_000
        }],
        "address_disclosure": "on-agreement"
    })
}

fn remote_location() -> Value {
    json!({ "where": "remote", "address_disclosure": "on-agreement" })
}

fn fixed_price(currency: &str, amount_minor: i64) -> Value {
    json!({
        "currency": currency,
        "model": "fixed",
        "amount_minor": amount_minor,
        "tax_included": true
    })
}

fn categories_for(index: usize) -> Vec<&'static str> {
    match index % 6 {
        0 => vec!["clothing"],
        1 => vec!["gardening"],
        2 => vec!["food"],
        3 => vec!["clothing", "gardening"],
        4 => vec!["agriculture"],
        _ => vec!["outdoor"],
    }
}

fn attributes_for(index: usize, categories: &[&str]) -> Value {
    if categories.contains(&"clothing") {
        let fabric = if index.is_multiple_of(2) { "cotton" } else { "silk" };
        return json!([{ "code": "fabric", "value": fabric }]);
    }
    if categories.contains(&"food") {
        let diet = if index.is_multiple_of(2) { "veg" } else { "non-veg" };
        return json!([{ "code": "diet", "value": diet }]);
    }
    json!([])
}

fn accepts_for(index: usize) -> Value {
    match index % 4 {
        0 => json!([]),
        1 => json!([{ "kind": "currency", "methods": ["cash"], "payee": "Owner" }]),
        2 => json!([{ "kind": "eep" }]),
        _ => json!([{ "kind": "goods-or-service", "categories": ["goods"] }]),
    }
}

/// The thirty offering parameters, each with a fixed slug and feature set.
pub(crate) fn filter_offering_params() -> Vec<Value> {
    let mut out = Vec::with_capacity(30);
    for index in 0..30 {
        let slug = format!("filter-{index:02}");
        let categories = categories_for(index);
        let attributes = attributes_for(index, &categories);
        let mut params = if categories.contains(&"clothing") && index.is_multiple_of(2) {
            base_params(
                &slug,
                &format!("Garden kurta {index:02}"),
                &format!("Cotton garden kurta number {index}"),
                categories.clone(),
            )
        } else {
            base_params(
                &slug,
                &format!("Garden item {index:02}"),
                &format!("Helpful garden offer number {index}"),
                categories.clone(),
            )
        };
        params["attributes"] = attributes;

        let remote = matches!(index, 4 | 8 | 12 | 22);
        params["location"] = if remote { remote_location() } else { circle_location("at-giver") };

        match index {
            4 => {
                params["price"] = fixed_price("EUR", 3_000);
                params["accepts"] = json!([]);
            }
            12 => {
                params["accepts"] = json!([{ "kind": "eep" }]);
            }
            20 => {
                params["accepts"] = json!([]);
            }
            28 => {
                params["price"] = fixed_price("EUR", 3_000);
                params["accepts"] = json!([{ "kind": "goods-or-service", "categories": ["food"] }]);
            }
            _ if index % 5 == 0 => {
                if index % 10 == 0 {
                    params["accepts"] = json!([{ "kind": "eep" }]);
                } else {
                    params["accepts"] =
                        json!([{ "kind": "goods-or-service", "categories": ["gardening"] }]);
                }
            }
            _ => {
                let currency = if index % 7 == 0 { "INR" } else { "EUR" };
                params["price"] = fixed_price(currency, 1_000 + (index as i64) * 500);
                params["accepts"] = accepts_for(index);
            }
        }
        out.push(params);
    }
    out
}

/// An open exchange with a high publication budget and both signing
/// certificates enrolled, ready to take the fixture offerings.
pub(crate) async fn ensure_filter_exchange(h: &Harness) {
    set_membership_authority_with(h, "Guild", FILTER_CATEGORIES).await;
    let (info, _) = both_rpc(h, "membership.info", json!({})).await;
    let policy = json!({
        "mode": "open",
        "authorities": [{
            "address": info["result"]["address"],
            "issuer_did": info["result"]["issuer_did"],
            "label": info["result"]["name"],
        }],
    });
    let (w, n) = both_rpc(
        h,
        "exchange.set-settings",
        json!({
            "name": "Guild",
            "rules": "r",
            "area": [],
            "categories": FILTER_CATEGORIES,
            "support_contact": "s@example.org",
            "dispute_path": "d",
            "retention_secs": 2_592_000,
            "publication_limits": { "window_secs": 86400, "max_per_window": 200 },
            "policy": policy,
            "status_cache_secs": 900,
        }),
    )
    .await;
    assert!(w["result"].is_object(), "filter exchange settings wasm: {w}");
    assert!(n["result"].is_object(), "filter exchange settings native: {n}");
    let (lw, ln) =
        both_rpc(h, "intent.set-limits", json!({ "window_secs": 86400, "max_per_window": 200 }))
            .await;
    assert!(lw["result"].is_object(), "intent limits wasm: {lw}");
    assert!(ln["result"].is_object(), "intent limits native: {ln}");
    enrol_signing(h, "catalog").await;
}

/// Saves one offering on both builds and publishes it to the primary
/// exchange, returning the intent id and the envelope.
pub(crate) async fn save_and_publish_offering(h: &Harness, params: Value) -> (String, String) {
    let (sw, sn) = both_rpc(h, "intent.set", params).await;
    assert_eq!(stripped(&sw), stripped(&sn), "intent.set parity");
    let intent_id = sw["result"]["intent_id"]
        .as_str()
        .unwrap_or_else(|| panic!("intent.set failed: {sw}"))
        .to_string();
    let (gw, gn) = both_rpc(h, "intent.get", json!({ "intent_id": intent_id.clone() })).await;
    assert_eq!(stripped(&gw), stripped(&gn));
    let envelope = gw["result"]["envelope"]
        .as_str()
        .unwrap_or_else(|| panic!("intent.get failed: {gw}"))
        .to_string();
    let (pw, pn) = publish_signed_offering(h, &envelope).await;
    assert_eq!(stripped(&pw), stripped(&pn), "exchange.publish parity");
    assert!(pw["result"]["intent_id"].is_string(), "publishing {intent_id} failed wasm: {pw}");
    assert!(pn["result"]["intent_id"].is_string(), "publishing {intent_id} failed native: {pn}");
    (intent_id, envelope)
}

pub(crate) struct FilterFixture {
    pub(crate) offerings: Vec<FilterOffering>,
    pub(crate) wants: Vec<FilterOffering>,
}

fn filter_want_params() -> Vec<Value> {
    let now = wall_now();
    let gives = [
        json!([{ "kind": "goods-or-service", "categories": ["wheat"] }]),
        json!([{ "kind": "goods-or-service", "categories": ["grain"] }]),
        json!([{ "kind": "eep" }]),
    ];
    gives
        .into_iter()
        .enumerate()
        .map(|(index, gives)| {
            let mut params =
                want_params(&format!("filter-want-{index}"), &format!("Filter want {index}"), now);
            params["categories"] = json!(["food"]);
            params["want"]["gives"] = gives;
            params
        })
        .collect()
}

/// Seeds the fixture offerings and wants into the primary exchange.
pub(crate) async fn seed_filter_fixture(h: &Harness) -> FilterFixture {
    ensure_filter_exchange(h).await;
    let mut offerings = Vec::new();
    for params in filter_offering_params() {
        let (intent_id, envelope) = save_and_publish_offering(h, params).await;
        offerings.push(FilterOffering { intent_id, envelope });
    }
    let mut wants = Vec::new();
    for params in filter_want_params() {
        let (intent_id, envelope) = save_and_publish_offering(h, params).await;
        wants.push(FilterOffering { intent_id, envelope });
    }
    FilterFixture { offerings, wants }
}

/// Evaluates one query over fixture intents with the shared evaluator.
/// Returns the sorted matching intent ids and the other-currency count.
pub(crate) fn evaluate_fixture(
    query: &BrowseQuery,
    intents: &[FilterOffering],
    now_secs: u64,
) -> (Vec<String>, usize) {
    let taxonomy: &Taxonomy = taxonomy::base().expect("base taxonomy");
    let mut ids = Vec::new();
    let mut other_currency = 0usize;
    for intent in intents {
        let envelope = Envelope::from_json(&intent.envelope).expect("envelope");
        let payload: IntentPayload = serde_json::from_value(envelope.payload).expect("payload");
        let item = BrowseItem::from_payload(&payload, envelope.issued_at_secs);
        let areas = payload.areas();
        match evaluate(query, taxonomy, &item, &areas, Skip::Nothing, now_secs) {
            Verdict::Match { .. } => ids.push(intent.intent_id.clone()),
            Verdict::OtherCurrency => other_currency += 1,
            Verdict::NoMatch => {}
        }
    }
    ids.sort();
    (ids, other_currency)
}

/// The category facet the evaluator expects over the same offerings.
pub(crate) fn expected_category_facets(
    query: &BrowseQuery,
    intents: &[FilterOffering],
    now_secs: u64,
) -> Value {
    let taxonomy: &Taxonomy = taxonomy::base().expect("base taxonomy");
    let mut items = Vec::new();
    for intent in intents {
        let envelope = Envelope::from_json(&intent.envelope).expect("envelope");
        let payload: IntentPayload = serde_json::from_value(envelope.payload).expect("payload");
        let item = BrowseItem::from_payload(&payload, envelope.issued_at_secs);
        items.push((item, payload.areas()));
    }
    let rows: Vec<FacetRow<'_>> =
        items.iter().map(|(item, areas)| FacetRow { item, areas }).collect();
    serde_json::to_value(facets(query, taxonomy, &rows, now_secs).categories).unwrap()
}

/// One index row for a synthetically seeded search index, with a matching
/// publication row.
pub(crate) fn seeded_offer_row(
    intent_id: &str,
    record_id: &str,
    title: &str,
    category: &str,
    text: &str,
    now: u64,
) -> (Value, Value) {
    let issued = now.saturating_sub(100);
    let row = json!({
        "intent_id": intent_id,
        "record_id": record_id,
        "area_index": 0,
        "issuer": "did:key:zSeedIssuer",
        "status": "active",
        "issued_at_secs": issued,
        "received_at_secs": issued,
        "kind": "offer",
        "categories": format!("|{category}|"),
        "attr_tokens": "",
        "price_currency": "EUR",
        "price_min_minor": 2000,
        "price_max_minor": 2000,
        "remote": false,
        "return_tokens": "|currency|",
        "closes_at_secs": 4_000_000_000u64,
        "listed_from_secs": 0,
        "listed_until_secs": 4_000_000_000u64,
        "text": text,
        "browse": {
            "intent_id": intent_id,
            "issued_at_secs": issued,
            "kind": "offer",
            "status": "active",
            "categories": [category],
            "price": { "currency": "EUR", "amount_minor": 2000 },
            "attributes": [],
            "variants": [],
            "thumb_hash": null,
            "remote": false,
            "returns": [{ "kind": "currency" }]
        }
    });
    let publication = json!({
        "envelope": "{}",
        "record_id": record_id,
        "intent_id": intent_id,
        "issuer": "did:key:zSeedIssuer",
        "published_by": "did:key:zSeedIssuer",
        "issued_at_secs": issued,
        "received_at_secs": issued,
        "shop_name": title
    });
    (row, publication)
}
