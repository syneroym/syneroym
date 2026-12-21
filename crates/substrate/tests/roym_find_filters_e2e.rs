#![allow(
    clippy::cognitive_complexity,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    dead_code
)]
//! Two independent substrate nodes: a seller publishes three offerings to
//! its exchange and a wanter finds the ones its want fits, then searches
//! with words in relevance order.

use std::time::{SystemTime, UNIX_EPOCH};

use rustls::crypto::aws_lc_rs;
use serde_json::{Value, json};

mod common;

use common::{
    roym::{RoymNode as Node, boot_pair, roym_artifacts_present},
    roym_exchange::establish_synorg,
    roym_want::want_params,
};

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).expect("clock").as_secs()
}

fn offering_params(
    seller: &Node,
    slug: &str,
    title: &str,
    summary: &str,
    location: Value,
    price: Option<Value>,
    accepts: Value,
) -> Value {
    let mut params = json!({
        "slug": slug,
        "lang": "en",
        "title": title,
        "summary": summary,
        "categories": ["groceries"],
        "conversation_address": seller.dids["conversation"],
        "shop_address": seller.dids["catalog"],
        "accepts": accepts,
        "location": location,
    });
    if let Some(price) = price {
        params["price"] = price;
    }
    params
}

async fn publish(seller: &Node, params: Value) -> String {
    let set = seller.rpc_ok("intent.set", params).await;
    let intent_id = set["intent_id"].as_str().expect("intent id").to_string();
    let got = seller.rpc_ok("intent.get", json!({ "intent_id": intent_id })).await;
    let envelope = got["envelope"].as_str().expect("envelope").to_string();
    seller.rpc_ok("exchange.publish", json!({ "envelope": envelope })).await;
    intent_id
}

async fn setup_seller_and_wanter() -> (Node, Node, Vec<String>) {
    // The first node hosts the shared registry, so the second reaches the
    // exchange through it.
    let (seller, wanter) = boot_pair().await;
    establish_synorg(
        &seller,
        "Find Filters Guild",
        "Be honest.",
        &["groceries"],
        "help@example.org",
        "Write first.",
        30 * 24 * 3600,
        json!({ "window_secs": 24 * 3600, "max_per_window": 20 }),
    )
    .await;
    let expires_at_secs = now_secs() + 30 * 24 * 3600;
    seller
        .rpc_ok(
            "credential.issue",
            json!({
                "member_did": seller.owner_did(),
                "categories": ["groceries"],
                "expires_at_secs": expires_at_secs,
            }),
        )
        .await;
    let remote = json!({ "where": "remote", "address_disclosure": "on-agreement" });
    let named = json!({
        "where": "at-giver",
        "service_area": [{ "kind": "named", "label": "Near the market" }],
        "address_disclosure": "on-agreement"
    });
    let eur = json!({
        "currency": "EUR",
        "model": "fixed",
        "amount_minor": 3_000,
        "tax_included": true
    });
    let fit_remote = publish(
        &seller,
        offering_params(
            &seller,
            "garden-furniture-delivery",
            "Garden furniture delivery",
            "Garden table and garden chairs for your garden.",
            remote,
            Some(eur.clone()),
            json!([]),
        ),
    )
    .await;
    let fit_unpriced = publish(
        &seller,
        offering_params(
            &seller,
            "garden-light-installation",
            "Garden light installation",
            "Solar garden lamp fitted at home.",
            named.clone(),
            None,
            json!([{ "kind": "eep" }]),
        ),
    )
    .await;
    let goods_only = publish(
        &seller,
        offering_params(
            &seller,
            "garden-plumbing-service",
            "Garden plumbing service",
            "Garden pipe repair for goods only.",
            named,
            Some(eur),
            json!([{ "kind": "goods-or-service", "categories": ["groceries"] }]),
        ),
    )
    .await;
    (seller, wanter, vec![fit_remote, fit_unpriced, goods_only])
}

async fn publish_want(wanter: &Node) -> String {
    let now = now_secs();
    let conv = wanter.dids["conversation"].clone();
    let mut want = want_params("find-filters-want", &conv, now);
    want["categories"] = json!(["groceries"]);
    want["title"] = json!("Garden bench");
    want["want"]["description"] = json!({ "lang": "en", "text": "Need a garden bench" });
    want["want"]["gives"] = json!([
        { "kind": "currency", "methods": ["cash"] },
        { "kind": "eep" }
    ]);
    want["want"]["budget"] = json!({ "currency": "EUR", "max_minor": 50_000 });
    wanter.rpc_ok("intent.set", want).await["intent_id"].as_str().expect("want id").to_string()
}

#[tokio::test]
async fn find_for_want_and_relevance_order_across_two_nodes() {
    let _guard = common::serial_guard().await;
    let _ = aws_lc_rs::default_provider().install_default();
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let (seller, wanter, ids) = setup_seller_and_wanter().await;
    let fit_remote = ids[0].as_str();
    let fit_unpriced = ids[1].as_str();
    let goods_only = ids[2].as_str();
    let want_id = publish_want(&wanter).await;

    let exchange_did = seller.dids["exchange"].clone();
    wanter
        .rpc_ok(
            "exchange.add-source",
            json!({ "did": exchange_did, "label": "Find Filters Guild" }),
        )
        .await;
    let found = wanter.rpc_ok("exchange.find-for-want", json!({ "intent_id": want_id })).await;
    let hit_ids: Vec<&str> = found["hits"]
        .as_array()
        .expect("hits array")
        .iter()
        .map(|hit| hit["intent_id"].as_str().expect("hit id"))
        .collect();
    assert!(hit_ids.contains(&fit_remote), "remote priced offering found: {found}");
    assert!(hit_ids.contains(&fit_unpriced), "unpriced EEP offering found: {found}");
    assert!(!hit_ids.contains(&goods_only), "goods-only offering excluded: {found}");

    let searched = wanter
        .rpc_ok("exchange.find", json!({ "query": { "text": "garden", "sort": "relevance" } }))
        .await;
    let ordered: Vec<&str> = searched["hits"]
        .as_array()
        .expect("hits array")
        .iter()
        .map(|hit| hit["intent_id"].as_str().expect("hit id"))
        .collect();
    assert_eq!(ordered.len(), 3, "all three offerings match the text search: {searched}");
    assert_eq!(ordered.first().copied(), Some(fit_remote), "better text match first");
    assert!(ordered.contains(&fit_unpriced));
    assert!(ordered.contains(&goods_only));
}
