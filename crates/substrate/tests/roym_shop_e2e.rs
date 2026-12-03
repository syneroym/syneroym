#![allow(
    clippy::cognitive_complexity,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    dead_code
)]
//! Images between two independent substrate nodes.
//!
//! Node A holds an offering with an image. Node B reads it in parts through
//! its own `directory.shop-call`, joins the bytes, and checks the signed
//! hash. The same test measures the two calls the Hub's route carries, so a
//! part is proven to fit the 1 MiB limit on the real path.
//!
//! Skips when the Roym wasm artifacts or the UI bundle are absent
//! (`mise run build:roym` / `mise run build:roym-ui`).

use rustls::crypto::ring;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use syneroym_identity::Identity;
use syneroym_roym_core::disclosure::{decode_base64url, encode_base64url};

mod common;

use common::{
    roym::{RoymNode as Node, fast_conversation_role, roym_artifacts_present},
    roym_flow::{CATALOG_INTERFACE, stranger_wire_invoke},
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

async fn boot_node(label: &'static str, registry: Option<String>) -> Node {
    let dir = tempfile::tempdir().unwrap().keep();
    let owner = Identity::generate().unwrap();
    let mut node = Node::boot(
        label,
        dir,
        registry,
        Identity::from_bytes(&owner.to_bytes()),
        fast_conversation_role(3600),
    )
    .await;
    node.full_bring_up().await;
    node
}

async fn boot_pair() -> (Node, Node) {
    let _ = ring::default_provider().install_default();
    let node_a = boot_node("node-a", None).await;
    let registry = node_a.registry_url.clone();
    let node_b = boot_node("node-b", Some(registry)).await;
    (node_a, node_b)
}

/// Uploads one image with a fixed thumbnail and answers the put result.
async fn upload(node: &Node, image: &[u8]) -> Value {
    let mut parts = Vec::new();
    for chunk in image.chunks(524_288) {
        let part =
            node.rpc_ok("intent.image-part", json!({ "data": encode_base64url(chunk) })).await;
        parts.push(part["part_hash"].clone());
    }
    let thumb =
        node.rpc_ok("intent.image-part", json!({ "data": encode_base64url(&jpeg(50)) })).await;
    node.rpc_ok("intent.image-put", json!({ "parts": parts, "thumb_part": thumb["part_hash"] }))
        .await
}

/// Saves an active offering that names one uploaded image.
async fn offered_image(node: &Node, slug: &str, image: &[u8]) -> Value {
    node.enrol_signing().await;
    let reference = upload(node, image).await;
    let mut params = json!({
        "slug": slug,
        "lang": "en",
        "title": "Cotton kurta",
        "summary": "Handloom cotton.",
        "categories": ["clothing"],
        "conversation_address": node.dids["conversation"],
        "shop_address": node.dids["catalog"],
        "price": { "currency": "INR", "model": "fixed", "amount_minor": 120_000, "tax_included": true },
        "accepts": [{ "kind": "currency", "methods": ["cash"], "payee": "Bob" }],
        "images": [{
            "hash": reference["hash"],
            "media_type": reference["media_type"],
            "width": reference["width"],
            "height": reference["height"],
            "bytes": reference["bytes"],
            "thumb_hash": reference["thumb_hash"],
            "alt": "A cotton kurta",
            "lang": "en",
        }],
    });
    params["status"] = json!("active");
    node.rpc_ok("intent.set", params).await;
    reference
}

/// Reads one image from another node through this node's shop call.
async fn read_from(node: &Node, shop_address: &str, hash: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let mut offset = 0u64;
    loop {
        let answer = node
            .rpc_ok(
                "directory.shop-call",
                json!({
                    "shop_address": shop_address,
                    "method": "shop.image",
                    "input": { "hash": hash, "offset": offset },
                }),
            )
            .await;
        let data = decode_base64url(answer["data"].as_str().expect("a part carries data"))
            .expect("a part is base64url");
        offset += data.len() as u64;
        out.extend(data);
        if answer["done"].as_bool() == Some(true) {
            return out;
        }
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

#[tokio::test]
async fn node_b_reads_node_a_image_through_its_own_node() {
    let _guard = common::serial_guard().await;
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let (node_a, node_b) = boot_pair().await;
    let image = jpeg(300_000);
    let reference = offered_image(&node_a, "a-cotton-kurta", &image).await;
    let hash = reference["hash"].as_str().unwrap().to_string();
    assert_eq!(reference["bytes"], json!(image.len()));

    let joined = read_from(&node_b, &node_a.dids["catalog"], &hash).await;
    assert_eq!(sha256_hex(&joined), hash, "the joined bytes hash to the signed hash");
    assert_eq!(joined, image);
}

#[tokio::test]
async fn the_hub_route_holds_a_full_upload_part() {
    let _guard = common::serial_guard().await;
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let node = boot_node("node-a", None).await;
    let part_bytes = jpeg(524_288);
    let (answer, sent, answered) =
        node.rpc_sized("intent.image-part", json!({ "data": encode_base64url(&part_bytes) })).await;
    assert!(answer["result"]["part_hash"].is_string(), "{answer}");
    assert!(sent < HUB_ROUTE_LIMIT, "request body {sent} is under 1 MiB");
    assert!(answered < HUB_ROUTE_LIMIT, "response body {answered} is under 1 MiB");
}

#[tokio::test]
async fn a_two_megabyte_image_round_trips_in_four_parts() {
    let _guard = common::serial_guard().await;
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let node = boot_node("node-a", None).await;
    let image = jpeg(2_000_000);
    let mut parts = Vec::new();
    for chunk in image.chunks(524_288) {
        let (answer, sent, answered) =
            node.rpc_sized("intent.image-part", json!({ "data": encode_base64url(chunk) })).await;
        assert!(answer["result"]["part_hash"].is_string(), "{answer}");
        assert!(sent < HUB_ROUTE_LIMIT && answered < HUB_ROUTE_LIMIT, "{sent} / {answered}");
        parts.push(answer["result"]["part_hash"].clone());
    }
    assert_eq!(parts.len(), 4);
    let thumb =
        node.rpc_ok("intent.image-part", json!({ "data": encode_base64url(&jpeg(50)) })).await;
    let put = node
        .rpc_ok("intent.image-put", json!({ "parts": parts, "thumb_part": thumb["part_hash"] }))
        .await;
    assert_eq!(put["bytes"], json!(image.len()));

    let hash = put["hash"].as_str().unwrap().to_string();
    let mut joined = Vec::new();
    let mut offset = 0u64;
    loop {
        let (answer, sent, answered) =
            node.rpc_sized("intent.image-get", json!({ "hash": hash, "offset": offset })).await;
        assert!(sent < HUB_ROUTE_LIMIT && answered < HUB_ROUTE_LIMIT, "{sent} / {answered}");
        let data = decode_base64url(answer["result"]["data"].as_str().unwrap()).unwrap();
        offset += data.len() as u64;
        joined.extend(data);
        if answer["result"]["done"].as_bool() == Some(true) {
            break;
        }
    }
    assert_eq!(joined, image);
    assert_eq!(sha256_hex(&joined), hash);
}

#[tokio::test]
async fn a_full_read_part_of_another_node_fits_the_hub_route() {
    let _guard = common::serial_guard().await;
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let (node_a, node_b) = boot_pair().await;
    let reference = offered_image(&node_a, "a-frame-welding", &jpeg(300_000)).await;
    let hash = reference["hash"].as_str().unwrap().to_string();
    let (answer, sent, answered) = node_b
        .rpc_sized(
            "directory.shop-call",
            json!({
                "shop_address": node_a.dids["catalog"],
                "method": "shop.image",
                "input": { "hash": hash, "offset": 0 },
            }),
        )
        .await;
    assert!(answer["result"]["data"].is_string(), "{answer}");
    assert!(sent < HUB_ROUTE_LIMIT && answered < HUB_ROUTE_LIMIT, "{sent} / {answered}");
}

#[tokio::test]
async fn a_stranger_reaches_only_the_shop_reads() {
    let _guard = common::serial_guard().await;
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let (node_a, _node_b) = boot_pair().await;
    let reference = offered_image(&node_a, "a-wheel-truing", &jpeg(300_000)).await;
    let hash = reference["hash"].as_str().unwrap().to_string();
    let registry = node_a.registry_url.clone();
    let catalog = node_a.dids["catalog"].clone();

    let others = [
        "intent.ping",
        "intent.get",
        "intent.list",
        "intent.image-part",
        "intent.image-put",
        "intent.image-get",
        "intent.limits",
        "catalog.export",
        "catalog.signing-status",
        "storefront.set",
        "storefront.get",
        "storefront.verify",
    ];
    for method in others {
        let refused =
            stranger_wire_invoke(&registry, &catalog, CATALOG_INTERFACE, method, json!({})).await;
        assert_eq!(
            refused["error"]["code"], -32013,
            "{method} is local-only, a stranger must be refused: {refused}"
        );
    }

    let served = stranger_wire_invoke(
        &registry,
        &catalog,
        CATALOG_INTERFACE,
        "shop.image",
        json!({ "hash": hash, "offset": 0 }),
    )
    .await;
    assert_ne!(served["error"]["code"], -32013, "shop.image admits a stranger: {served}");
    assert!(served["result"]["data"].is_string(), "{served}");

    let intent_id = save_offering(&node_a, "a-shop-resolve").await;
    let link = format!("roym:{}/intent/{intent_id}", node_a.owner_did());
    let served = stranger_wire_invoke(
        &registry,
        &catalog,
        CATALOG_INTERFACE,
        "shop.resolve",
        json!({ "link": link }),
    )
    .await;
    assert_ne!(served["error"]["code"], -32013, "shop.resolve admits a stranger: {served}");
    assert!(served["result"]["envelope"].is_string(), "{served}");
}

/// Saves one plain active offering and answers its id.
async fn save_offering(node: &Node, slug: &str) -> String {
    node.enrol_signing().await;
    let set = node
        .rpc_ok(
            "intent.set",
            json!({
                "slug": slug,
                "lang": "en",
                "title": "Cotton kurta",
                "summary": "Handloom cotton.",
                "categories": ["clothing"],
                "conversation_address": node.dids["conversation"],
                "shop_address": node.dids["catalog"],
                "price": { "currency": "INR", "model": "fixed", "amount_minor": 120_000, "tax_included": true },
                "accepts": [{ "kind": "currency", "methods": ["cash"], "payee": "Bob" }],
            }),
        )
        .await;
    set["intent_id"].as_str().expect("an intent id").to_string()
}

#[tokio::test]
async fn a_link_to_another_persons_offering_resolves_and_verifies() {
    let _guard = common::serial_guard().await;
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let (node_a, node_b) = boot_pair().await;
    let target_id = save_offering(&node_b, "b-cotton-scarf").await;
    let link = format!("roym:{}/intent/{target_id}", node_b.owner_did());

    node_a.enrol_signing().await;
    let linking = node_a
        .rpc_ok(
            "intent.set",
            json!({
                "slug": "a-cotton-kurta-link",
                "lang": "en",
                "title": "Cotton kurta",
                "summary": "Handloom cotton.",
                "categories": ["clothing"],
                "conversation_address": node_a.dids["conversation"],
                "shop_address": node_a.dids["catalog"],
                "price": { "currency": "INR", "model": "fixed", "amount_minor": 120_000, "tax_included": true },
                "accepts": [{ "kind": "currency", "methods": ["cash"], "payee": "Bob" }],
                "links": [{
                    "relation": "accessory",
                    "link": link,
                    "shop_address": node_b.dids["catalog"],
                }],
            }),
        )
        .await;
    assert!(linking["record_id"].is_string(), "{linking}");

    let answer = node_a
        .rpc_ok(
            "directory.shop-call",
            json!({
                "shop_address": node_b.dids["catalog"],
                "method": "shop.resolve",
                "input": { "link": link },
            }),
        )
        .await;
    let envelope = answer["envelope"].as_str().expect("an envelope");
    let verdict = node_a.rpc_ok("intent.verify", json!({ "envelope": envelope })).await;
    assert_eq!(verdict["verified"], true, "{verdict}");
    assert_eq!(verdict["issuer"], node_b.owner_did());
    assert_eq!(verdict["intent_id"], target_id);
    assert_eq!(verdict["status"], "active");
}

#[tokio::test]
async fn a_wrong_hint_finds_no_record() {
    let _guard = common::serial_guard().await;
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let (node_a, node_b) = boot_pair().await;
    let target_id = save_offering(&node_b, "b-wrong-hint").await;
    let link = format!("roym:{}/intent/{target_id}", node_b.owner_did());

    let refused = node_a
        .rpc_err(
            "directory.shop-call",
            json!({
                "shop_address": node_a.dids["catalog"],
                "method": "shop.resolve",
                "input": { "link": link },
            }),
        )
        .await;
    assert_eq!(refused["data"]["code"], "record-not-found", "{refused}");
}
