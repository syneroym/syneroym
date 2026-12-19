use serde_json::{Value, json};
use syneroym_roym_core::services;
use syneroym_rpc::{JsonRpcRequest, NativeInvocation};

use super::{both_rpc, enrol_signing, env, peer_did};
use crate::{helpers::*, trust_fixtures};

/// `exchange.publish` refuses on a node that has never declared itself a
/// SynOrg (no `settings` row) -- call this before publishing in any
/// scenario that expects the publish to succeed. A publish also needs a
/// membership credential: this enrols the exchange's own signing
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
    both_rpc(h, "exchange.set-settings", settings).await
}

pub(crate) async fn ensure_synorg(h: &Harness) {
    set_membership_authority(h).await;
    let policy = members_policy(h).await;
    both_rpc(
        h,
        "exchange.set-settings",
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
    enrol_signing(h, "exchange").await;
    for member in [owner_did(), peer_did()] {
        trust_fixtures::issue_credential(h, &member).await;
    }
}

/// Adds one trusted authority on both builds: probes its `exchange.info`
/// for the DID the person would confirm, then adds that exact DID.
pub(crate) async fn add_trust(h: &Harness, exchange_address: &str) {
    let (pw, pn) = both_rpc(h, "exchange.probe-info", json!({ "did": exchange_address })).await;
    assert_eq!(stripped(&pw), stripped(&pn));
    let authority = pw["result"]["policy"]["authorities"][0].as_object();
    let (address, issuer_did) = match authority {
        Some(authority) => {
            let address = authority["address"]
                .as_str()
                .unwrap_or_else(|| panic!("exchange.probe-info at {exchange_address}: {pw}"));
            let issuer_did = authority["issuer_did"]
                .as_str()
                .unwrap_or_else(|| panic!("exchange.probe-info at {exchange_address}: {pw}"));
            (address.to_string(), issuer_did.to_string())
        }
        None => {
            let issuer_did = pw["result"]["issuer_did"]
                .as_str()
                .unwrap_or_else(|| panic!("exchange.probe-info at {exchange_address}: {pw}"));
            (exchange_address.to_string(), issuer_did.to_string())
        }
    };
    let (w, n) =
        both_rpc(h, "trust.add", json!({ "address": address, "issuer_did": issuer_did })).await;
    assert_eq!(stripped(&w), stripped(&n));
    // An exchange that lists an authority already trusted at another
    // address adds nothing new.
    if w["error"]["data"]["code"] == "issuer-already-trusted" {
        return;
    }
    assert!(
        w["result"]["authority"]["issuer_did"].is_string(),
        "trust.add wasm at {exchange_address}: {w}"
    );
    assert!(
        n["result"]["authority"]["issuer_did"].is_string(),
        "trust.add native at {exchange_address}: {n}"
    );
}

/// Drives one local verb on the second exchange's own `membership` in both
/// builds, as that exchange's owner.
pub(crate) async fn dir2_membership_local(
    h: &Harness,
    method: &str,
    params: Value,
) -> (Value, Value) {
    let env_str = env(method, params).to_string();
    let req = JsonRpcRequest {
        jsonrpc: "2.0".to_string(),
        method: "invoke".to_string(),
        params: json!([env_str]),
        id: None,
        idempotency_key: None,
    };
    let wasm = h
        .wasm
        .engine
        .execute_wasm_json(
            &did_for_service("membership2"),
            services::MEMBERSHIP.interface,
            &req,
            Some(dir2_owner_caller()),
        )
        .await
        .expect("wasm membership2 local invoke");
    let native = h.native.services["membership2"]
        .dispatch(NativeInvocation {
            interface: services::MEMBERSHIP.interface.to_string(),
            method: "invoke".to_string(),
            params: json!([env_str]),
            caller: dir2_owner_caller(),
        })
        .await
        .expect("native membership2 local invoke");
    (unwrap_payload(wasm), unwrap_payload(native.payload))
}

/// The primary membership authority, set up if no test has done it yet.
pub(crate) async fn ensure_synorg_authority_only(h: &Harness) {
    let (info, _) = both_rpc(h, "membership.info", json!({})).await;
    if info["result"].is_null() {
        set_membership_authority(h).await;
    }
}

/// Sets up the second exchange. It has its own `membership` (an authority
/// of its own owner, on its own app instance) and also lists the primary
/// authority, which it reaches as a remote one through
/// `did:key:hForeignAuthority`. The primary authority lists this exchange
/// as a reader. The second exchange also gets its signing certificate.
pub(crate) async fn ensure_dir2_synorg_without_credentials(h: &Harness) {
    ensure_synorg_authority_only(h).await;
    both_rpc(
        h,
        "membership.add-reader",
        json!({ "address": did_for_service("exchange2"), "label": "Second exchange" }),
    )
    .await;
    let primary = own_authority_ref(h).await;
    let remote = json!({
        "address": "did:key:hForeignAuthority",
        "issuer_did": primary["issuer_did"],
        "label": primary["label"],
    });
    dir2_membership_local(
        h,
        "membership.set-settings",
        json!({
            "name": "Second Guild", "rules": "r", "area": [],
            "categories": trust_fixtures::FIXTURE_CATEGORIES,
            "support_contact": "s@example.org", "dispute_path": "d",
        }),
    )
    .await;
    let (own_info, _) = dir2_membership_local(h, "membership.info", json!({})).await;
    let own = json!({
        "address": own_info["result"]["address"],
        "issuer_did": own_info["result"]["issuer_did"],
        "label": own_info["result"]["name"],
    });
    let settings = json!({
        "name": "Second Guild", "rules": "r", "area": [], "categories": trust_fixtures::FIXTURE_CATEGORIES,
        "support_contact": "s@example.org", "dispute_path": "d",
        "retention_secs": 2_592_000,
        "publication_limits": { "window_secs": 86400, "max_per_window": 50 },
        "policy": { "mode": "members", "authorities": [remote, own] },
        "status_cache_secs": 900,
    });
    let (w, n) = h.dir2_local("exchange.set-settings", settings).await;
    assert!(w["result"].is_object(), "dir2 set-settings wasm: {w}");
    assert!(n["result"].is_object(), "dir2 set-settings native: {n}");
    trust_fixtures::dir2_enrol_signing(h).await;
}

/// The second exchange as `ensure_dir2_synorg_without_credentials` leaves it,
/// with the membership credentials of the primary exchange's members issued
/// by the primary authority.
pub(crate) async fn ensure_dir2_synorg(h: &Harness) {
    ensure_dir2_synorg_without_credentials(h).await;
    for member in [owner_did(), peer_did()] {
        trust_fixtures::issue_credential(h, &member).await;
    }
}

pub(crate) async fn drive_exchange(h: &Harness) {
    let (w, n) = h.local_invoke(services::EXCHANGE, &env("exchange.drive", json!({}))).await;
    assert!(w["result"].is_object(), "exchange.drive wasm: {w}");
    assert!(n["result"].is_object(), "exchange.drive native: {n}");
}
