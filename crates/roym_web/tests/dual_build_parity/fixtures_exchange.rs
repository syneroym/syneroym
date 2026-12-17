use serde_json::{Value, json};
use syneroym_roym_core::services;

use super::{both_rpc, enrol_signing, env, peer_did};
use crate::{helpers::*, trust_fixtures};

/// `directory.publish` refuses on a node that has never declared itself a
/// SynOrg (no `settings` row) -- call this before publishing in any
/// scenario that expects the publish to succeed. A publish also needs a
/// membership credential: this enrols the directory's own signing
/// certificate and issues one to `owner_did()` and `peer_did()`, covering
/// `trust_fixtures::FIXTURE_CATEGORIES`.
pub(crate) async fn set_membership_authority_with(h: &Harness, name: &str, categories: &[&str]) {
    both_rpc(
        h,
        "membership.set-settings",
        json!({
            "name": name, "rules": "r", "area": [], "categories": categories,
            "support_contact": "s@example.org", "dispute_path": "d",
        }),
    )
    .await;
    enrol_signing(h, "membership").await;
}

pub(crate) async fn set_membership_authority(h: &Harness) {
    set_membership_authority_with(h, "Guild", trust_fixtures::FIXTURE_CATEGORIES).await;
}

pub(crate) async fn own_authority_ref(h: &Harness) -> Value {
    let (info, _) = both_rpc(h, "membership.info", json!({})).await;
    let result = &info["result"];
    json!({
        "address": result["address"],
        "issuer_did": result["issuer_did"],
        "label": result["name"],
    })
}

pub(crate) async fn members_policy(h: &Harness) -> Value {
    json!({ "mode": "members", "authorities": [own_authority_ref(h).await] })
}

pub(crate) async fn exchange_set_settings(h: &Harness, mut settings: Value) -> (Value, Value) {
    if settings.get("policy").is_none() {
        let policy = members_policy(h).await;
        settings["policy"] = policy;
    }
    if settings.get("status_cache_secs").is_none() {
        settings["status_cache_secs"] = json!(900);
    }
    both_rpc(h, "directory.set-settings", settings).await
}

pub(crate) async fn ensure_synorg(h: &Harness) {
    set_membership_authority(h).await;
    let policy = members_policy(h).await;
    both_rpc(
        h,
        "directory.set-settings",
        json!({
            "name": "Guild", "rules": "r", "area": [], "categories": trust_fixtures::FIXTURE_CATEGORIES,
            "support_contact": "s@example.org", "dispute_path": "d",
            "retention_secs": 2_592_000,
            "publication_limits": { "window_secs": 86400, "max_per_window": 20 },
            "policy": policy,
            "status_cache_secs": 900,
        }),
    )
    .await;
    enrol_signing(h, "directory").await;
    for member in [owner_did(), peer_did()] {
        trust_fixtures::issue_credential(h, &member).await;
    }
}

/// Adds one trusted authority on both builds: probes its `directory.info`
/// for the DID the person would confirm, then adds that exact DID.
pub(crate) async fn add_trust(h: &Harness, exchange_address: &str) {
    let (pw, pn) = both_rpc(h, "directory.probe-info", json!({ "did": exchange_address })).await;
    assert_eq!(stripped(&pw), stripped(&pn));
    let authority = pw["result"]["policy"]["authorities"][0].as_object();
    let (address, issuer_did) = match authority {
        Some(authority) => {
            let address = authority["address"]
                .as_str()
                .unwrap_or_else(|| panic!("directory.probe-info at {exchange_address}: {pw}"));
            let issuer_did = authority["issuer_did"]
                .as_str()
                .unwrap_or_else(|| panic!("directory.probe-info at {exchange_address}: {pw}"));
            (address.to_string(), issuer_did.to_string())
        }
        None => {
            let issuer_did = pw["result"]["issuer_did"]
                .as_str()
                .unwrap_or_else(|| panic!("directory.probe-info at {exchange_address}: {pw}"));
            (exchange_address.to_string(), issuer_did.to_string())
        }
    };
    let (w, n) =
        both_rpc(h, "trust.add", json!({ "address": address, "issuer_did": issuer_did })).await;
    assert_eq!(stripped(&w), stripped(&n));
    assert!(
        w["result"]["authority"]["issuer_did"].is_string(),
        "trust.add wasm at {exchange_address}: {w}"
    );
    assert!(
        n["result"]["authority"]["issuer_did"].is_string(),
        "trust.add native at {exchange_address}: {n}"
    );
}

/// `directory.set-settings` on the second directory, so its `directory.info`
/// probe answers and `directory.publish` is not refused as "no SynOrg".
/// Also enrols its signing certificate and issues membership credentials
/// the same way `ensure_synorg` does for the primary directory. The
/// second directory has its own owner (`trust_fixtures::dir2_owner_did`),
/// so it issues as a different SynOrg, and this is a local dispatch
/// through `dir2_local` rather than `both_rpc`.
pub(crate) async fn ensure_dir2_synorg(h: &Harness) {
    let (info, _) = both_rpc(h, "membership.info", json!({})).await;
    if info["result"].is_null() {
        set_membership_authority(h).await;
    }
    let authority = own_authority_ref(h).await;
    let settings = json!({
        "name": "Second Guild", "rules": "r", "area": [], "categories": trust_fixtures::FIXTURE_CATEGORIES,
        "support_contact": "s@example.org", "dispute_path": "d",
        "retention_secs": 2_592_000,
        "publication_limits": { "window_secs": 86400, "max_per_window": 50 },
        "policy": { "mode": "members", "authorities": [authority] },
        "status_cache_secs": 900,
    });
    let (w, n) = h.dir2_local("directory.set-settings", settings).await;
    assert!(w["result"].is_object(), "dir2 set-settings wasm: {w}");
    assert!(n["result"].is_object(), "dir2 set-settings native: {n}");
    trust_fixtures::dir2_enrol_signing(h).await;
    for member in [owner_did(), peer_did()] {
        trust_fixtures::issue_credential(h, &member).await;
    }
}

pub(crate) async fn drive_exchange(h: &Harness) {
    let (w, n) = h.local_invoke(services::DIRECTORY, &env("directory.drive", json!({}))).await;
    assert!(w["result"].is_object(), "directory.drive wasm: {w}");
    assert!(n["result"].is_object(), "directory.drive native: {n}");
}
