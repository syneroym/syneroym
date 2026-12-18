//! Publish-time status reads across nodes, and what `exchange.info` and
//! `exchange.authority-states` say about each listed authority.

use serde_json::{Value, json};
use syneroym_roym_core::clock;

use super::{
    fixtures::*, fixtures_authority_state::*, fixtures_status::*, helpers::*, trust_fixtures,
};

/// The second exchange with its own authority and the primary authority,
/// before any credential exists.
async fn dir2_without_credentials(h: &Harness) -> (String, String) {
    ensure_synorg_authority_only(h).await;
    let primary = own_authority_ref(h).await;
    ensure_dir2_synorg_without_credentials(h).await;
    let (info, _) = dir2_membership_local(h, "membership.info", json!({})).await;
    (
        primary["issuer_did"].as_str().unwrap().to_string(),
        info["result"]["issuer_did"].as_str().unwrap().to_string(),
    )
}

async fn publish_to_dir2(h: &Harness, slug: &str) -> (Value, Value) {
    let (_id, gw, _gn) = set_and_get(h, full_offering_params(slug, "Hedge trimming")).await;
    let envelope = gw["result"]["envelope"].as_str().unwrap().to_string();
    h.dir2_local("exchange.publish", json!({ "envelope": envelope })).await
}

fn verdict_issuers(refusal: &Value) -> Vec<String> {
    refusal["error"]["data"]["verdicts"]
        .as_array()
        .unwrap_or_else(|| panic!("no verdicts: {refusal}"))
        .iter()
        .map(|v| v["authority"]["issuer_did"].as_str().unwrap().to_string())
        .collect()
}

#[tokio::test]
async fn a_member_of_the_remote_authority_publishes_with_no_drive_and_a_stranger_is_refused_parity()
{
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let (primary_issuer, own_issuer) = dir2_without_credentials(&h).await;

    let (rw, rn) = publish_to_dir2(&h, "refused-no-credential").await;
    for refusal in [&rw, &rn] {
        assert_eq!(refusal["error"]["data"]["admission"], "not-admitted", "{refusal}");
        assert_eq!(
            verdict_issuers(refusal),
            vec![primary_issuer.clone(), own_issuer.clone()],
            "the refusal lists both authorities in policy order: {refusal}"
        );
    }

    trust_fixtures::issue_credential(&h, &owner_did()).await;
    let wasm_before = h.wasm_proxy.target_invocations("did:key:hForeignAuthority");
    let native_before = h.native_proxy.target_invocations("did:key:hForeignAuthority");
    let (pw, pn) = publish_to_dir2(&h, "admitted-by-remote").await;
    assert!(pw["result"]["intent_id"].is_string(), "wasm: {pw}");
    assert!(pn["result"]["intent_id"].is_string(), "native: {pn}");
    assert_eq!(h.wasm_proxy.target_invocations("did:key:hForeignAuthority") - wasm_before, 1);
    assert_eq!(h.native_proxy.target_invocations("did:key:hForeignAuthority") - native_before, 1);
    for wasm in [true, false] {
        for issuer in [&primary_issuer, &own_issuer] {
            let state = authority_state_at(&h, wasm, "exchange2", issuer).await;
            assert!(state.is_null(), "a publish-time read writes no state: wasm={wasm}: {state}");
        }
    }
}

#[tokio::test]
async fn exchange_info_shows_each_authority_without_its_error_and_the_owner_sees_the_full_state_parity()
 {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let (primary_issuer, _) = dir2_without_credentials(&h).await;

    let (iw, inat) = h.dir2_local("exchange.info", json!({})).await;
    assert_eq!(stripped(&iw), stripped(&inat));
    assert_eq!(iw["result"]["address"], did_for_service("exchange2"), "{iw}");
    let listed = iw["result"]["authorities"].as_array().unwrap();
    assert_eq!(listed.len(), 2, "{iw}");
    for authority in listed {
        assert!(authority.get("last_error").is_none(), "{authority}");
        assert_eq!(authority["stale"], json!(false), "{authority}");
    }

    // The primary exchange lists a fixture authority that refuses its feed.
    let authority = FixtureAuthority::new("t24");
    let now = clock::now_secs();
    authority.set_members(vec![valid_member_row(&authority, &owner_did(), now - 200, now - 10)]);
    set_policy(&h, policy_of("members", &[&authority])).await;
    drive_until_quiet(&h, "exchange", 5).await;
    let (sw, sn) = both_rpc(&h, "exchange.authority-states", json!({})).await;
    assert_eq!(stripped(&sw), stripped(&sn));
    let row = &sw["result"]["authorities"][0];
    assert_eq!(row["issuer_did"], authority.issuer_did(), "{sw}");
    assert_eq!(row["address"], authority.address(), "{sw}");
    assert!(row["last_ok_secs"].is_u64(), "{sw}");
    assert!(row["last_error"].is_null(), "{sw}");
    assert_eq!(row["reading"], json!(false), "a settled authority is not being read: {sw}");

    set_authority_state_field(&h, authority.issuer_did(), "after_member", json!("did:key:zMid"))
        .await;
    let (rw, rn) = both_rpc(&h, "exchange.authority-states", json!({})).await;
    assert_eq!(stripped(&rw), stripped(&rn));
    assert_eq!(rw["result"]["authorities"][0]["reading"], json!(true), "{rw}");

    authority.set_feed_error(-32013, "not a reader", None);
    set_authority_state_field(&h, authority.issuer_did(), "after_member", Value::Null).await;
    age_authority_state(&h, authority.issuer_did(), 1_000).await;
    drive_exchange(&h).await;
    let (ew, en) = both_rpc(&h, "exchange.authority-states", json!({})).await;
    assert_eq!(stripped(&ew), stripped(&en));
    assert_eq!(ew["result"]["authorities"][0]["last_error"], "not-a-reader", "{ew}");
    let (xw, xn) = both_rpc(&h, "exchange.info", json!({})).await;
    assert_eq!(stripped(&xw), stripped(&xn));
    let shown = &xw["result"]["authorities"][0];
    assert_eq!(shown["issuer_did"], authority.issuer_did(), "{xw}");
    assert!(shown.get("last_error").is_none(), "info never carries the error: {xw}");
    let _ = primary_issuer;
}
