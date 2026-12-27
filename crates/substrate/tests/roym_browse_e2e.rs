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

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use syneroym_identity::{Identity, substrate::derive_did_key};
use syneroym_roym_core::{
    browse::SHOP_READ_LIMIT,
    disclosure::{decode_base64url, encode_base64url},
    exchange::DEFAULT_SOURCE_TIMEOUT_MS,
    image,
    intent::{INTENT_VERSION, IntentKind, derive_intent_id},
    record::RECORD_INTENT,
};
use syneroym_signed_record::{Envelope, RecordDraft};

mod common;

use common::{
    roym::{RoymNode, boot_node, boot_pair, roym_artifacts_present},
    roym_exchange::establish_synorg,
};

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
        "deal_terms": {
            "cancellation_terms": { "lang": "en", "text": "Free until a day before" },
            "refund_terms": { "lang": "en", "text": "Full refund" },
            "dispute_path": { "lang": "en", "text": "Write first" },
            "quote_valid_secs": 3600
        },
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
            "exchange.shop-call",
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

#[tokio::test]
async fn shop_browse_reads_a_collection_with_intent_ids() {
    let _guard = common::serial_guard().await;
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let (node_a, node_b) = boot_pair().await;
    let first = save(&node_a, "collection-kurta", "Cotton kurta", "clothing").await;
    let second = save(&node_a, "collection-scarf", "Cotton scarf", "clothing").await;
    save(&node_a, "collection-bread", "Fresh bread", "food").await;

    let (answer, sent, answered) = node_b
        .rpc_sized(
            "exchange.shop-browse",
            json!({
                "shop_address": node_a.dids["catalog"],
                "query": {
                    "intent_ids": [first, second],
                    "thumbnails": true,
                    "page": { "size": 2 }
                }
            }),
        )
        .await;
    assert!(answer["result"]["answer"]["results"].is_array(), "{answer}");
    let results = answer["result"]["answer"]["results"].as_array().unwrap();
    assert_eq!(results.len(), 2, "{answer}");
    for result in results {
        let id = result["intent_id"].as_str().unwrap();
        assert!(id == first || id == second, "{id}");
    }
    let checks = answer["result"]["checks"].as_array().unwrap();
    assert_eq!(checks.len(), 2, "{answer}");
    let envelope_issuer = results[0]["envelope"]
        .as_str()
        .and_then(|text| serde_json::from_str::<Value>(text).ok())
        .and_then(|envelope| envelope["issuer"].as_str().map(str::to_string))
        .expect("the signed envelope names its issuer");
    for check in checks {
        assert_eq!(check["verified"], true, "{check}");
        assert_eq!(check["issuer"], envelope_issuer, "{check}");
        assert_eq!(check["can_agree_as_listed"], true, "{check}");
    }
    assert!(sent < HUB_ROUTE_LIMIT && answered < HUB_ROUTE_LIMIT, "{sent} / {answered}");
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
            "exchange.shop-call",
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
        "shop.browse worst call (result, facet and currency reads) answered in {elapsed:?}, \
         {answered} bytes"
    );
    assert!(answer["result"]["results"].is_array(), "{answer}");
    assert!(answered < HUB_ROUTE_LIMIT, "{answered}");
    assert_eq!(answer["result"]["skipped_currency"]["count"], 50, "{answer}");
    // The caller gives up after this long. A slow machine takes over half of it.
    let call_limit = Duration::from_millis(u64::from(DEFAULT_SOURCE_TIMEOUT_MS));
    assert!(elapsed <= call_limit, "the call took {elapsed:?}");
}

async fn setup_clothing_directory(dir_node: &RoymNode, max_per_window: u32) {
    establish_synorg(
        dir_node,
        "Browse Guild",
        "r",
        &["clothing"],
        "s@example.org",
        "d",
        2_592_000,
        json!({ "window_secs": 86400, "max_per_window": max_per_window }),
    )
    .await;
}

/// Publishes after a suspension was lifted, polling until the wake's drive
/// has refreshed the exchange's status cache for this member.
async fn publish_after_lift(node: &RoymNode, envelope: &str) {
    for _ in 0..20 {
        let resp = node.rpc("exchange.publish", json!({ "envelope": envelope })).await;
        if resp.get("error").is_none() {
            return;
        }
        let not_admitted = resp["error"]["data"]["admission"] == "not-admitted";
        assert!(not_admitted, "exchange.publish failed unexpectedly: {resp}");
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    panic!("exchange.publish stayed not-admitted after the lift");
}

async fn issue_clothing_credential(dir_node: &RoymNode, member_did: &str) {
    let exp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() + 365 * 24 * 3600;
    dir_node
        .rpc_ok(
            "credential.issue",
            json!({
                "member_did": member_did,
                "categories": ["clothing"],
                "expires_at_secs": exp,
            }),
        )
        .await;
}

#[tokio::test]
async fn the_directory_answers_with_the_thumbnail_while_the_owner_is_stopped() {
    let _guard = common::serial_guard().await;
    if !roym_artifacts_present() {
        return;
    }
    let dir_node = boot_node("dir", None).await;
    let buyer = boot_node("buyer", Some(dir_node.registry_url.clone())).await;
    let mut shop = boot_node("shop", Some(dir_node.registry_url.clone())).await;

    setup_clothing_directory(&dir_node, 20).await;
    let shop_owner = derive_did_key(&shop.owner.public_key());
    issue_clothing_credential(&dir_node, &shop_owner).await;

    let thumb_bytes = jpeg(50);
    let expected_thumb_hash = image::sha256_hex(&thumb_bytes);
    let reference = upload(&shop, &jpeg(200)).await;
    let saved = shop
        .rpc_ok(
            "intent.set",
            json!({
                "slug": "dir-cached-thumb",
                "title": "Silk Scarf",
                "summary": "Handwoven scarf.",
                "lang": "en",
                "categories": ["clothing"],
                "conversation_address": shop.dids["conversation"],
                "shop_address": shop.dids["catalog"],
                "images": [{
                    "hash": reference["hash"],
                    "media_type": reference["media_type"],
                    "width": reference["width"],
                    "height": reference["height"],
                    "bytes": reference["bytes"],
                    "thumb_hash": expected_thumb_hash,
                    "alt": "Silk scarf",
                    "lang": "en"
                }]
            }),
        )
        .await;
    let intent_id = saved["intent_id"].as_str().unwrap().to_string();
    shop.rpc_ok("exchange.add-source", json!({ "did": dir_node.dids["exchange"] })).await;
    shop.rpc_ok(
        "exchange.publish-to-source",
        json!({ "source": dir_node.dids["exchange"], "intent_id": intent_id }),
    )
    .await;

    // Stop the owner node completely so only the directory holds the thumbnail.
    shop.stop(None).await;

    let authority = dir_node.rpc_ok("membership.info", json!({})).await;
    let authority_address = authority["address"].as_str().unwrap().to_string();
    buyer.rpc_ok("exchange.add-source", json!({ "did": dir_node.dids["exchange"] })).await;
    buyer
        .rpc_ok(
            "trust.add",
            json!({ "address": authority_address, "issuer_did": dir_node.owner_did() }),
        )
        .await;
    let reply = buyer
        .rpc_ok(
            "exchange.browse-source",
            json!({
                "source": dir_node.dids["exchange"],
                "query": { "category": "clothing", "thumbnails": true }
            }),
        )
        .await;

    let answer = &reply["answer"];
    assert_eq!(answer["results"].as_array().unwrap().len(), 1, "{reply}");
    let thumb = &answer["results"][0]["thumb"];
    assert_eq!(thumb["source"], "exchange", "{reply}");
    let decoded = decode_base64url(thumb["data"].as_str().unwrap()).unwrap();
    assert_eq!(image::sha256_hex(&decoded), expected_thumb_hash);
    assert_eq!(reply["checks"][0]["verified"], true, "{reply}");
    assert_eq!(reply["checks"][0]["thumb_ok"], true, "{reply}");
    assert_eq!(reply["checks"][0]["membership"]["kind"], "verdict", "{reply}");
    assert_eq!(reply["checks"][0]["membership"]["state"], "valid", "{reply}");
}

#[tokio::test]
async fn a_full_browse_source_page_from_many_issuers_fits_the_time_and_the_hub_route() {
    let _guard = common::serial_guard().await;
    if !roym_artifacts_present() {
        return;
    }
    let (node_a, node_b) = boot_pair().await;
    setup_clothing_directory(&node_a, 1000).await;

    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs().saturating_sub(30);
    for i in 0..50 {
        let member = Identity::generate().unwrap();
        let member_did = derive_did_key(&member.public_key());
        issue_clothing_credential(&node_a, &member_did).await;
        let susp = node_a
            .rpc_ok(
                "member.suspend",
                json!({ "member_did": member_did, "rule": "conduct", "reason": "audit" }),
            )
            .await;
        node_a
            .rpc_ok(
                "member.lift",
                json!({ "decision_record_id": susp["record_id"], "reason": "cleared" }),
            )
            .await;

        let slug = format!("issuer-kurta-{i:02}");
        let id = derive_intent_id(&member_did, IntentKind::Offer, &slug).unwrap();
        let payload = json!({
            "intent_id": id,
            "kind": "offer",
            "slug": slug,
            "title": format!("Issuer Kurta {i:02}"),
            "summary": "Handloom cotton kurta.",
            "lang": "en",
            "categories": ["clothing"],
            "conversation_address": format!("did:key:zConv{i:02}"),
            "status": "active",
        });
        let draft = RecordDraft {
            version: INTENT_VERSION,
            record_type: RECORD_INTENT.to_string(),
            subject: id,
            payload,
            expires_at_secs: None,
            supersedes: None,
        };
        let (mut env, bytes) = Envelope::unsigned(draft, member_did, None, now).unwrap();
        env.attach_signature(z32::encode(&member.sign(&bytes).to_bytes())).unwrap();
        publish_after_lift(&node_a, &env.to_json().unwrap()).await;
    }

    let authority = node_a.rpc_ok("membership.info", json!({})).await;
    let authority_address = authority["address"].as_str().unwrap().to_string();
    node_b.rpc_ok("exchange.add-source", json!({ "did": node_a.dids["exchange"] })).await;
    node_b
        .rpc_ok(
            "trust.add",
            json!({ "address": authority_address, "issuer_did": node_a.owner_did() }),
        )
        .await;

    let query = json!({
        "source": node_a.dids["exchange"],
        "query": { "category": "clothing", "page": { "size": 50 } }
    });
    let mut all_listed = false;
    for _ in 0..100 {
        let (resp, _, _) = node_b.rpc_sized("exchange.browse-source", query.clone()).await;
        if resp["result"]["answer"]["results"].as_array().is_some_and(|r| r.len() == 50) {
            all_listed = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    assert!(all_listed, "all 50 offerings must be listed before the timed call");

    let started = Instant::now();
    let (resp, _sent, answered) = node_b.rpc_sized("exchange.browse-source", query).await;
    let elapsed = started.elapsed();
    let reply = &resp["result"];
    eprintln!(
        "exchange.browse-source 50 offerings from 50 issuers answered in {elapsed:?}, {answered} \
         bytes"
    );
    assert_eq!(reply["answer"]["results"].as_array().unwrap().len(), 50, "{resp}");
    assert_eq!(reply["answer"]["memberships"].as_array().unwrap().len(), 50, "{resp}");
    let checks = reply["checks"].as_array().unwrap();
    assert_eq!(checks.len(), 50, "{resp}");
    for check in checks {
        assert_eq!(check["verified"], true, "{check}");
        assert_eq!(check["membership"]["kind"], "verdict", "{check}");
        assert_eq!(check["membership"]["state"], "valid", "{check}");
    }
    assert!(answered < HUB_ROUTE_LIMIT, "{answered}");
    assert!(elapsed <= Duration::from_secs(4), "the call took {elapsed:?}");
}
