#![allow(
    clippy::cognitive_complexity,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    dead_code
)]
//! Browse between two independent substrate nodes.
//!
//! Node A owns the shop. Node B reaches it through its own `directory`, the
//! same path the Hub uses, and checks that the answer fits the route. One
//! test measures the largest read, so the shop's read limit is a measured
//! number rather than a guess.
//!
//! Skips when the Roym wasm artifacts are absent (`mise run build:roym`).

use std::time::{Duration, Instant};

use serde_json::{Value, json};
use syneroym_roym_core::{browse::SHOP_READ_LIMIT, disclosure::encode_base64url};

mod common;

use common::roym::{RoymNode, boot_pair, roym_artifacts_present};

const HUB_ROUTE_LIMIT: usize = 1_048_576;

/// A JPEG the node's walk accepts, padded to `size` bytes with scan data.
fn jpeg(size: usize) -> Vec<u8> {
    let mut out = vec![0xFF, 0xD8];
    out.extend([0xFF, 0xE0, 0x00, 0x10]);
    out.extend(b"JFIF\0\x01\x01\x00\x00\x01\x00\x01\x00\x00");
    out.extend([0xFF, 0xC0, 0x00, 0x08, 8, 0x00, 0x02, 0x00, 0x02, 3]);
    out.extend([0xFF, 0xDA, 0x00, 0x08, 1, 1, 0, 0, 63, 0]);
    out.extend(std::iter::repeat_n(0x55, size - 42));
    out.extend([0xFF, 0xD9]);
    out
}

/// Uploads one image with a fixed thumbnail and answers the put result.
async fn upload(node: &RoymNode, image: &[u8]) -> Value {
    let part = node.rpc_ok("intent.image-part", json!({ "data": encode_base64url(image) })).await;
    let thumb =
        node.rpc_ok("intent.image-part", json!({ "data": encode_base64url(&jpeg(50)) })).await;
    node.rpc_ok(
        "intent.image-put",
        json!({ "parts": [part["part_hash"]], "thumb_part": thumb["part_hash"] }),
    )
    .await
}

/// The image references one large offering names, at the signed limit.
async fn image_refs(node: &RoymNode) -> Vec<Value> {
    let mut refs = Vec::with_capacity(8);
    for index in 0..8 {
        let put = upload(node, &jpeg(100 + index)).await;
        refs.push(json!({
            "hash": put["hash"],
            "media_type": put["media_type"],
            "width": put["width"],
            "height": put["height"],
            "bytes": put["bytes"],
            "thumb_hash": put["thumb_hash"],
            "alt": format!("Picture {index}"),
            "lang": "en",
        }));
    }
    refs
}

fn offering(node: &RoymNode, slug: &str, title: &str, category: &str) -> Value {
    json!({
        "slug": slug,
        "lang": "en",
        "title": title,
        "summary": "Handloom cotton.",
        "categories": [category],
        "conversation_address": node.dids["conversation"],
        "shop_address": node.dids["catalog"],
        "price": { "currency": "INR", "model": "fixed", "amount_minor": 120_000, "tax_included": true },
        "accepts": [{ "kind": "currency", "methods": ["cash"], "payee": "Bob" }],
        "attributes": [{ "code": "fabric", "value": "cotton" }],
        "variants": [
            {
                "variant_id": "m",
                "label": { "lang": "en", "text": "Size M" },
                "attributes": [{ "code": "size", "value": "m" }],
                "amount_minor": 120_000
            },
            {
                "variant_id": "l",
                "label": { "lang": "en", "text": "Size L" },
                "attributes": [{ "code": "size", "value": "l" }],
                "amount_minor": 130_000
            }
        ]
    })
}

async fn save(node: &RoymNode, slug: &str, title: &str, category: &str) -> String {
    let set = node.rpc_ok("intent.set", offering(node, slug, title, category)).await;
    set["intent_id"].as_str().expect("an intent id").to_string()
}

#[tokio::test]
async fn node_b_browses_node_a_shop_and_the_answer_fits_the_hub_route() {
    let _guard = common::serial_guard().await;
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let (node_a, node_b) = boot_pair().await;
    save(&node_a, "browse-kurta", "Cotton kurta", "clothing").await;
    save(&node_a, "browse-scarf", "Cotton scarf", "clothing").await;
    save(&node_a, "browse-bread", "Fresh bread", "food").await;

    let (answer, sent, answered) = node_b
        .rpc_sized(
            "directory.shop-call",
            json!({
                "shop_address": node_a.dids["catalog"],
                "method": "shop.browse",
                "input": { "category": "clothing", "page": { "size": 50 } }
            }),
        )
        .await;
    assert!(answer["result"]["results"].is_array(), "{answer}");
    let results = answer["result"]["results"].as_array().unwrap();
    assert_eq!(results.len(), 2, "{answer}");
    assert!(sent < HUB_ROUTE_LIMIT && answered < HUB_ROUTE_LIMIT, "{sent} / {answered}");
    let variants = &results[0]["variant_ids"];
    assert!(variants.is_array(), "{results:?}");
    let facets = answer["result"]["facets"]["attributes"].as_array().unwrap();
    assert!(facets.iter().any(|facet| facet["code"] == "fabric"), "{answer}");
}

/// One offering as large as the save limits allow: 32 variants with long
/// labels, 8 images, a long summary and 4 translations. A list of these
/// makes the read move as many bytes as the read limit permits.
fn large_offering(
    node: &RoymNode,
    index: usize,
    currency: &str,
    fabric: &str,
    images: &[Value],
) -> Value {
    let attributes: Vec<Value> = (0..8)
        .map(|attribute| json!({ "code": format!("a{attribute}"), "value": "y".repeat(128) }))
        .collect();
    let variants: Vec<Value> = (0..32)
        .map(|variant| {
            json!({
                "variant_id": format!("v{variant:02}"),
                "label": {
                    "lang": "en",
                    "text": format!("Size {variant:02}"),
                    "translations": [
                        { "lang": "hi", "text": "आकार" },
                        { "lang": "ta", "text": "அளவு" },
                        { "lang": "bn", "text": "আকার" },
                        { "lang": "mr", "text": "आकार" }
                    ]
                },
                "attributes": attributes.clone(),
                "amount_minor": 100_000 + i64::from(variant)
            })
        })
        .collect();
    json!({
        "slug": format!("large-{index:03}"),
        "lang": "en",
        "title": "Large offering",
        "summary": "x".repeat(2_000),
        "categories": ["clothing"],
        "conversation_address": node.dids["conversation"],
        "shop_address": node.dids["catalog"],
        "price": { "currency": currency, "model": "fixed", "amount_minor": 100_000, "tax_included": true },
        "accepts": [{ "kind": "currency", "methods": ["cash"], "payee": "Bob" }],
        "attributes": [{ "code": "fabric", "value": fabric }],
        "variants": variants,
        "images": images,
        "translations": [
            { "lang": "hi", "title": "बड़ी पेशकश", "summary": "x".repeat(2_000) },
            { "lang": "ta", "title": "பெரிய வாய்ப்பு", "summary": "x".repeat(2_000) },
            { "lang": "bn", "title": "বড় প্রস্তাব", "summary": "x".repeat(2_000) },
            { "lang": "mr", "title": "मोठी ऑफर", "summary": "x".repeat(2_000) }
        ]
    })
}

#[tokio::test]
async fn shop_browse_of_the_read_limit_of_large_offerings_answers_inside_the_call_limit() {
    let _guard = common::serial_guard().await;
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let (node_a, node_b) = boot_pair().await;
    let images = image_refs(&node_a).await;
    node_a
        .rpc_ok(
            "intent.set-limits",
            json!({ "window_secs": 3_600, "max_per_window": 2 * SHOP_READ_LIMIT as u32 + 60 }),
        )
        .await;
    for index in 0..SHOP_READ_LIMIT {
        node_a.rpc_ok("intent.set", large_offering(&node_a, index, "INR", "cotton", &images)).await;
    }
    // The facet read leaves out the attribute filter, so these rows are read
    // and judged there but never reach the result read. Without them every
    // facet row is a cache hit and the call is not the worst one.
    for index in 0..SHOP_READ_LIMIT {
        node_a
            .rpc_ok(
                "intent.set",
                large_offering(&node_a, SHOP_READ_LIMIT + index, "INR", "silk", &images),
            )
            .await;
    }
    // The other-currency count has its own read of at most 50 rows.
    for index in 0..50 {
        node_a
            .rpc_ok(
                "intent.set",
                large_offering(&node_a, 2 * SHOP_READ_LIMIT + index, "USD", "cotton", &images),
            )
            .await;
    }

    // The worst call: an attribute filter makes the facet read, and a price
    // filter makes the currency count read, so one call reads about 2 × the
    // result limit plus the count.
    let started = Instant::now();
    let (answer, _sent, answered) = node_b
        .rpc_sized(
            "directory.shop-call",
            json!({
                "shop_address": node_a.dids["catalog"],
                "method": "shop.browse",
                "input": {
                    "attributes": [{ "op": "eq", "code": "fabric", "value": "cotton" }],
                    "price": { "currency": "INR", "min_minor": 0 },
                    "page": { "size": 50 }
                }
            }),
        )
        .await;
    let elapsed = started.elapsed();
    eprintln!(
        "shop.browse worst call over {SHOP_READ_LIMIT} large offerings answered in {elapsed:?}, \
         {answered} bytes"
    );
    assert!(answer["result"]["results"].is_array(), "{answer}");
    assert!(answered < HUB_ROUTE_LIMIT, "{answered}");
    assert_eq!(answer["result"]["skipped_currency"]["count"], 50, "{answer}");
    assert!(elapsed <= Duration::from_secs(1), "the call took {elapsed:?}");
}
