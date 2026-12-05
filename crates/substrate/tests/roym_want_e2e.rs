#![allow(
    clippy::cognitive_complexity,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    dead_code
)]
//! A want never leaves its owner's node.
//!
//! Two independent `syneroym-substrate` instances, each running the full Roym
//! SynApp: A saves a want, and Z runs a directory. Publishing the want through
//! A's own directory refuses before any call, and a hand-made
//! `directory.publish` of the signed want is refused by Z.
//!
//! Skips when the Roym wasm artifacts or the UI bundle are absent
//! (`mise run build:roym` / `mise run build:roym-ui`).

use std::time::{SystemTime, UNIX_EPOCH};

use rustls::crypto::aws_lc_rs;
use serde_json::{Value, json};
use syneroym_identity::Identity;

mod common;

use common::{
    roym::{RoymNode as Node, fast_conversation_role, roym_artifacts_present},
    roym_flow::{DIRECTORY_INTERFACE, stranger_wire_invoke},
};

struct Pair {
    node_a: Node,
    node_z: Node,
    registry_url: String,
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).expect("clock").as_secs()
}

async fn boot_pair() -> Pair {
    // Keep the data directories for the whole test process; dropping them
    // removes the SQLite files while the nodes still run.
    let dir_z = tempfile::tempdir().unwrap().keep();
    let dir_a = tempfile::tempdir().unwrap().keep();
    let owner_z = Identity::generate().unwrap();
    let owner_a = Identity::generate().unwrap();

    let mut node_z = Node::boot(
        "node-z",
        dir_z,
        None,
        Identity::from_bytes(&owner_z.to_bytes()),
        fast_conversation_role(3600),
    )
    .await;
    let registry_url = node_z.registry_url.clone();
    node_z.full_bring_up().await;

    let mut node_a = Node::boot(
        "node-a",
        dir_a,
        Some(registry_url.clone()),
        Identity::from_bytes(&owner_a.to_bytes()),
        fast_conversation_role(3600),
    )
    .await;
    node_a.full_bring_up().await;

    node_z
        .rpc_ok(
            "directory.set-settings",
            json!({
                "name": "Want Test Guild",
                "rules": "Be honest.",
                "area": [],
                "categories": ["groceries"],
                "support_contact": "help@example.org",
                "dispute_path": "Write first.",
                "retention_secs": 30 * 24 * 3600,
                "publication_limits": { "window_secs": 24 * 3600, "max_per_window": 20 },
            }),
        )
        .await;

    let a_conv_did = node_a.dids["conversation"].clone();
    node_a
        .rpc_ok(
            "profile.set",
            json!({ "display_name": "A", "conversation_address": a_conv_did, "lang": "en" }),
        )
        .await;

    Pair { node_a, node_z, registry_url }
}

fn want_params(slug: &str) -> Value {
    let now = now_secs();
    json!({
        "kind": "want",
        "slug": slug,
        "lang": "en",
        "title": "Rice",
        "summary": "Need a bag of rice.",
        "categories": ["groceries"],
        "conversation_address": "did:key:zWanterConversation",
        "want": {
            "description": { "lang": "en", "text": "Need a bag of rice" },
            "area": { "kind": "named", "label": "Near the market" },
            "window": { "earliest_secs": now + 60, "latest_secs": now + 1_200 },
            "closes_at_secs": now + 86_400,
            "gives": [{ "kind": "currency", "methods": ["cash"] }],
            "budget": { "currency": "INR", "max_minor": 50_000 }
        }
    })
}

#[tokio::test]
async fn publish_to_source_refuses_a_want_with_no_network_call() {
    let _guard = common::serial_guard().await;
    let _ = aws_lc_rs::default_provider().install_default();
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }

    let pair = boot_pair().await;
    let z_directory_did = pair.node_z.dids["directory"].clone();

    let want = pair.node_a.rpc_ok("intent.set", want_params("want-publish-source")).await;
    let want_id = want["intent_id"].as_str().unwrap().to_string();

    pair.node_a
        .rpc_ok(
            "directory.add-source",
            json!({ "did": z_directory_did, "label": "Want Test Guild" }),
        )
        .await;

    let refused = pair
        .node_a
        .rpc_err(
            "directory.publish-to-source",
            json!({ "source": z_directory_did, "intent_id": want_id }),
        )
        .await;
    assert_eq!(refused["data"]["code"], "want-not-published", "{refused}");

    let z_publications = pair.node_z.rpc_ok("directory.publications", json!({})).await;
    assert_eq!(
        z_publications["publications"].as_array().map(Vec::len),
        Some(0),
        "nothing reached the directory: {z_publications}"
    );
}

#[tokio::test]
async fn a_directory_refuses_a_signed_want() {
    let _guard = common::serial_guard().await;
    let _ = aws_lc_rs::default_provider().install_default();
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }

    let pair = boot_pair().await;
    let z_directory_did = pair.node_z.dids["directory"].clone();

    let want = pair.node_a.rpc_ok("intent.set", want_params("want-raw-publish")).await;
    let want_id = want["intent_id"].as_str().unwrap().to_string();
    let got = pair.node_a.rpc_ok("intent.get", json!({ "intent_id": want_id })).await;
    let envelope = got["envelope"].as_str().expect("envelope").to_string();

    let refused = stranger_wire_invoke(
        &pair.registry_url,
        &z_directory_did,
        DIRECTORY_INTERFACE,
        "directory.publish",
        json!({ "envelope": envelope }),
    )
    .await;
    assert_eq!(
        refused["error"]["data"]["code"], "want-not-published",
        "a hand-made publish of a want is refused: {refused}"
    );

    let z_publications = pair.node_z.rpc_ok("directory.publications", json!({})).await;
    assert_eq!(
        z_publications["publications"].as_array().map(Vec::len),
        Some(0),
        "Z stored nothing: {z_publications}"
    );
}
