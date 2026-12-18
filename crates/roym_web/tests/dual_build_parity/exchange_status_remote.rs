//! Remote-authority exchange status parity scenarios.

use serde_json::{Value, json};
use syneroym_roym_core::method::exchange::DEFAULT_STATUS_CACHE_SECS;

use super::{fixtures::*, fixtures_status::*, helpers::*, trust_fixtures::*};

fn settings_body(policy: Value) -> Value {
    json!({
        "name": "Guild", "rules": "r", "area": [], "categories": FIXTURE_CATEGORIES,
        "support_contact": "s@example.org", "dispute_path": "d",
        "retention_secs": 2_592_000,
        "publication_limits": { "window_secs": 86400, "max_per_window": 20 },
        "policy": policy,
        "status_cache_secs": DEFAULT_STATUS_CACHE_SECS,
    })
}

fn remote_policy(authority: &FixtureAuthority, issuer_did: &str) -> Value {
    json!({
        "mode": "members",
        "authorities": [{
            "address": authority.address(),
            "issuer_did": issuer_did,
            "label": "Fixture Guild",
        }],
    })
}

#[tokio::test]
async fn set_settings_accepts_a_checked_remote_authority_and_a_label_change_makes_no_call_parity() {
    let h = harness().await;
    let authority = FixtureAuthority::new("t9-accepted");
    let policy = remote_policy(&authority, authority.issuer_did());
    let (w, n) = both_rpc(&h, "exchange.set-settings", settings_body(policy)).await;
    assert_eq!(stripped(&w), stripped(&n));
    assert!(w["result"].is_object(), "remote settings wasm: {w}");
    assert!(n["result"].is_object(), "remote settings native: {n}");

    let wasm_before = h.wasm_proxy.target_invocations(authority.address());
    let native_before = h.native_proxy.target_invocations(authority.address());
    let mut relabelled = remote_policy(&authority, authority.issuer_did());
    relabelled["authorities"][0]["label"] = json!("Renamed Guild");
    let (lw, ln) = both_rpc(&h, "exchange.set-settings", settings_body(relabelled)).await;
    assert_eq!(stripped(&lw), stripped(&ln));
    assert!(lw["result"].is_object(), "relabel wasm: {lw}");
    assert!(ln["result"].is_object(), "relabel native: {ln}");
    assert_eq!(
        h.wasm_proxy.target_invocations(authority.address()),
        wasm_before,
        "a label change must not probe the authority"
    );
    assert_eq!(
        h.native_proxy.target_invocations(authority.address()),
        native_before,
        "a label change must not probe the authority"
    );
}

#[tokio::test]
async fn set_settings_refuses_another_or_missing_remote_issuer_parity() {
    let h = harness().await;
    let other = FixtureAuthority::new("t9-other-issuer");
    let policy = remote_policy(&other, "did:key:zOtherPinnedIssuer");
    let (w, n) = both_rpc(&h, "exchange.set-settings", settings_body(policy)).await;
    assert_eq!(stripped(&w), stripped(&n));
    assert_eq!(w["error"]["code"], -32602, "{w}");
    assert_eq!(w["error"]["data"]["code"], "issuer-mismatch", "{w}");
    assert_eq!(w["error"]["data"]["address"], other.address(), "{w}");

    let missing = FixtureAuthority::new("t9-missing-issuer");
    missing.set_info_issuer(None);
    let policy = remote_policy(&missing, missing.issuer_did());
    let (mw, mn) = both_rpc(&h, "exchange.set-settings", settings_body(policy)).await;
    assert_eq!(stripped(&mw), stripped(&mn));
    assert_eq!(mw["error"]["code"], -32602, "{mw}");
    assert_eq!(mw["error"]["data"]["code"], "issuer-mismatch", "{mw}");
    assert_eq!(mw["error"]["data"]["address"], missing.address(), "{mw}");
}

#[tokio::test]
async fn set_settings_refuses_a_dead_remote_authority_with_unreachable_reason_parity() {
    let h = harness().await;
    let policy = json!({
        "mode": "members",
        "authorities": [{
            "address": "did:key:zUnboundAuthority",
            "issuer_did": "did:key:zUnboundIssuer",
            "label": "Dead Guild",
        }],
    });
    let (w, n) = both_rpc(&h, "exchange.set-settings", settings_body(policy)).await;
    assert_eq!(stripped(&w), stripped(&n));
    assert_eq!(w["error"]["code"], -32602, "{w}");
    assert_eq!(w["error"]["data"]["code"], "authority-unreachable", "{w}");
    assert_eq!(w["error"]["data"]["reason"], "unreachable", "{w}");
    assert_eq!(w["error"]["data"]["address"], "did:key:zUnboundAuthority", "{w}");
}

#[tokio::test]
async fn set_settings_refuses_an_own_authority_at_a_wrong_address_parity() {
    let h = harness().await;
    set_membership_authority(&h).await;
    let (info, _) = both_rpc(&h, "membership.info", json!({})).await;
    let policy = json!({
        "mode": "members",
        "authorities": [{
            "address": "did:key:zWrongOwnAddress",
            "issuer_did": info["result"]["issuer_did"],
            "label": "Guild",
        }],
    });
    let (w, n) = both_rpc(&h, "exchange.set-settings", settings_body(policy)).await;
    assert_eq!(stripped(&w), stripped(&n));
    assert_eq!(w["error"]["code"], -32602, "{w}");
    assert_eq!(w["error"]["data"]["code"], "not-own-authority", "{w}");
}
