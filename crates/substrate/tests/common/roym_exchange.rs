//! Shared setup for the split exchange and membership services in substrate
//! integration tests.

use std::{fs, path::Path};

use serde_json::{Value, json};
use syneroym_app_orchestration::models::SynAppManifest;

use super::roym::RoymNode;

pub(crate) fn load_roym_manifest(root: &Path, exchange_wake_secs: Option<u32>) -> SynAppManifest {
    let manifest_toml = fs::read_to_string(root.join("crates/roym_core/app/roym.toml")).unwrap();
    let mut manifest: SynAppManifest = toml::from_str(&manifest_toml).unwrap();
    if let Some(secs) = exchange_wake_secs
        && let Some(svc) = manifest
            .services
            .iter_mut()
            .find(|(name, _)| name.as_str() == "exchange")
            .map(|(_, svc)| svc)
        && let Some(wake) = svc.config.wake.as_mut()
    {
        wake.every_secs = secs;
        wake.on_events.clear();
    }
    manifest
}

/// Writes a membership authority's own settings, or updates them.
pub async fn serve_membership(
    node: &RoymNode,
    name: &str,
    rules: &str,
    categories: &[&str],
    support: &str,
    dispute: &str,
) -> Value {
    node.rpc_ok(
        "membership.set-settings",
        json!({
            "name": name,
            "rules": rules,
            "area": [],
            "categories": categories,
            "support_contact": support,
            "dispute_path": dispute,
        }),
    )
    .await
}

/// The publishing policy that names this node's own membership authority.
pub async fn own_authority_policy(node: &RoymNode) -> Value {
    let info = node.rpc_ok("membership.info", json!({})).await;
    assert!(!info.is_null(), "{} has membership authority settings", node.label);
    assert!(!info["issuer_did"].is_null(), "{} reports its authority issuer", node.label);
    assert!(
        !info["address"].as_str().unwrap_or_default().is_empty(),
        "{} reports its authority address: {info}",
        node.label
    );
    json!({
        "mode": "members",
        "authorities": [{
            "address": info["address"],
            "issuer_did": info["issuer_did"],
            "label": info["name"],
        }],
    })
}

/// Writes an exchange's own settings with the given policy.
#[allow(clippy::too_many_arguments)]
pub async fn serve_exchange(
    node: &RoymNode,
    name: &str,
    rules: &str,
    categories: &[&str],
    support: &str,
    dispute: &str,
    retention_secs: u64,
    publication_limits: Value,
    policy: Value,
) -> Value {
    serve_exchange_with_cache(
        node,
        name,
        rules,
        categories,
        support,
        dispute,
        retention_secs,
        publication_limits,
        policy,
        900,
    )
    .await
}

/// Like [`serve_exchange`], with the number of seconds a stored membership
/// answer stays fresh. A short time lets a test see a remote change within
/// minutes.
#[allow(clippy::too_many_arguments)]
pub async fn serve_exchange_with_cache(
    node: &RoymNode,
    name: &str,
    rules: &str,
    categories: &[&str],
    support: &str,
    dispute: &str,
    retention_secs: u64,
    publication_limits: Value,
    policy: Value,
    status_cache_secs: u64,
) -> Value {
    node.rpc_ok(
        "exchange.set-settings",
        json!({
            "name": name,
            "rules": rules,
            "area": [],
            "categories": categories,
            "support_contact": support,
            "dispute_path": dispute,
            "retention_secs": retention_secs,
            "publication_limits": publication_limits,
            "policy": policy,
            "status_cache_secs": status_cache_secs,
        }),
    )
    .await
}

/// Sets up a node's own membership authority and exchange, accepting only
/// that authority's members.
#[allow(clippy::too_many_arguments)]
pub async fn establish_synorg(
    node: &RoymNode,
    name: &str,
    rules: &str,
    categories: &[&str],
    support: &str,
    dispute: &str,
    retention_secs: u64,
    publication_limits: Value,
) -> Value {
    serve_membership(node, name, rules, categories, support, dispute).await;
    let policy = own_authority_policy(node).await;
    serve_exchange(
        node,
        name,
        rules,
        categories,
        support,
        dispute,
        retention_secs,
        publication_limits,
        policy,
    )
    .await
}
