//! Remote-authority exchange status parity scenarios.

use std::time::Duration;

use serde_json::{Value, json};
use syneroym_roym_core::{clock, method::membership::MemberStatusRow};

use super::{fixtures::*, fixtures_authority_state::*, fixtures_status::*, helpers::*};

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

fn member_dids(prefix: &str, count: usize) -> Vec<String> {
    (0..count).map(|i| format!("did:key:z{prefix}{i:04}")).collect()
}

fn valid_rows(authority: &FixtureAuthority, members: &[String], now: u64) -> Vec<MemberStatusRow> {
    members.iter().map(|m| valid_member_row(authority, m, now - 200, now - 100)).collect()
}

async fn cache_rows_on_both(h: &Harness) -> (usize, usize) {
    (
        service_row_count(h, true, "exchange", "status_cache").await,
        service_row_count(h, false, "exchange", "status_cache").await,
    )
}

#[tokio::test]
async fn a_drive_reads_a_remote_feed_and_lists_the_members_offerings_parity() {
    let h = harness().await;
    let authority = FixtureAuthority::new("t10");
    let now = clock::now_secs();
    let members = member_dids("T10Member", 3);
    authority.set_members(valid_rows(&authority, &members, now));
    set_policy(&h, policy_of("members", &[&authority])).await;
    seed_offerings(&h, "exchange", &members).await;
    assert_eq!(listed_count(&h).await, 0, "nothing is listed before the feed is read");

    drive_until_quiet(&h, "exchange", 5).await;
    assert_eq!(cache_rows_on_both(&h).await, (3, 3));
    for wasm in [true, false] {
        let state = authority_state_of(&h, wasm, authority.issuer_did()).await;
        assert!(state["last_ok_secs"].is_u64(), "wasm={wasm}: {state}");
        assert!(state["last_error"].is_null(), "wasm={wasm}: {state}");
    }
    assert_eq!(listed_count(&h).await, 3);
}

#[tokio::test]
async fn open_mode_lists_a_non_member_and_a_member_gets_the_remote_pair_parity() {
    let h = harness().await;
    let authority = FixtureAuthority::new("t21");
    set_policy(&h, policy_of("open", &[&authority])).await;
    enrol_signing(&h, "catalog").await;
    publish_offering_to_primary(&h, "hedge-open-remote", "Hedge trimming").await;
    drive_until_quiet(&h, "exchange", 5).await;
    let before = search_answer(&h).await;
    assert_eq!(before["results"].as_array().unwrap().len(), 1, "{before}");
    assert!(
        before["memberships"].as_array().is_none_or(Vec::is_empty),
        "a non-member carries no pair: {before}"
    );

    let now = clock::now_secs();
    authority.set_members(vec![valid_member_row(&authority, &owner_did(), now - 200, now - 10)]);
    age_authority_state(&h, authority.issuer_did(), 1_000).await;
    drive_until_quiet(&h, "exchange", 5).await;
    let after = search_answer(&h).await;
    assert_eq!(after["results"].as_array().unwrap().len(), 1, "{after}");
    let pairs = after["memberships"].to_string();
    assert!(pairs.contains(authority.issuer_did()), "{pairs}");
}

#[tokio::test]
async fn a_revocation_at_a_remote_authority_removes_the_offering_and_a_regrant_restores_it_parity()
{
    let h = harness().await;
    let authority = FixtureAuthority::new("t22");
    set_policy(&h, policy_of("open", &[&authority])).await;
    enrol_signing(&h, "catalog").await;
    publish_offering_to_primary(&h, "hedge-revoked-remote", "Hedge trimming").await;
    let now = clock::now_secs();
    authority.set_members(vec![valid_member_row(&authority, &owner_did(), now - 200, now - 100)]);
    drive_until_quiet(&h, "exchange", 5).await;
    set_policy(&h, policy_of("members", &[&authority])).await;
    drive_until_quiet(&h, "exchange", 5).await;
    assert_eq!(listed_count(&h).await, 1, "a valid member is listed");

    authority.set_members(vec![revoked_member_row(
        &authority,
        &owner_did(),
        now - 200,
        now - 50,
        now - 50,
    )]);
    age_authority_state(&h, authority.issuer_did(), 1_000).await;
    drive_until_quiet(&h, "exchange", 5).await;
    assert_eq!(listed_count(&h).await, 0, "a revoked member leaves after one drive");

    authority.set_members(vec![regranted_member_row(
        &authority,
        &owner_did(),
        [now - 200, now - 50, now - 20, now - 20],
    )]);
    age_authority_state(&h, authority.issuer_did(), 1_000).await;
    drive_until_quiet(&h, "exchange", 5).await;
    assert_eq!(listed_count(&h).await, 1, "a new credential lists the member again");
}

#[tokio::test]
async fn five_hundred_revoked_members_leave_within_a_few_short_drives_parity() {
    let h = harness().await;
    let authority = FixtureAuthority::new("t13");
    let now = clock::now_secs();
    let members = member_dids("T13Member", 500);
    authority.set_members(valid_rows(&authority, &members, now));
    set_policy(&h, policy_of("members", &[&authority])).await;
    seed_offerings(&h, "exchange", &members).await;
    drive_until_quiet(&h, "exchange", 30).await;
    let listed_filter = || Some(json!({ "listed_until_secs": { "$gt": now } }).to_string());
    for wasm in [true, false] {
        let listed =
            service_row_count_where(&h, wasm, "exchange", "search_index", listed_filter()).await;
        assert_eq!(listed, 500, "wasm={wasm}: every member is listed after the first read");
    }

    let revoked = members
        .iter()
        .map(|m| revoked_member_row(&authority, m, now - 300, now - 60, now - 30))
        .collect();
    authority.set_members(revoked);
    age_authority_state(&h, authority.issuer_did(), 1_000).await;
    let mut drives = 0usize;
    let mut slowest = Duration::ZERO;
    loop {
        let before_wasm = cursor_of(&authority_state_of(&h, true, authority.issuer_did()).await);
        let before_native = cursor_of(&authority_state_of(&h, false, authority.issuer_did()).await);
        let (w, elapsed) = drive_wasm_timed(&h, "exchange").await;
        let n = drive_native_local(&h, "exchange").await;
        assert!(w["result"].is_object(), "wasm drive: {w}");
        assert!(n["result"].is_object(), "native drive: {n}");
        slowest = slowest.max(elapsed);
        drives += 1;
        let after_wasm = authority_state_of(&h, true, authority.issuer_did()).await;
        let after_native = authority_state_of(&h, false, authority.issuer_did()).await;
        if w["result"]["again"] == json!(true) {
            assert_ne!(
                cursor_of(&after_wasm),
                before_wasm,
                "the wasm cursor must move on drive {drives} that returns again: {after_wasm}"
            );
        }
        if n["result"]["again"] == json!(true) {
            assert_ne!(
                cursor_of(&after_native),
                before_native,
                "the native cursor must move on drive {drives} that returns again: {after_native}"
            );
        }
        if w["result"]["again"] == json!(false) && n["result"]["again"] == json!(false) {
            break;
        }
        assert!(drives <= 30, "{drives} drives did not settle");
    }
    assert!(slowest < Duration::from_secs(5), "a wasm drive took {slowest:?}");
    for wasm in [true, false] {
        let listed =
            service_row_count_where(&h, wasm, "exchange", "search_index", listed_filter()).await;
        assert_eq!(listed, 0, "wasm={wasm}: no revoked member stays listed");
    }
}

fn cursor_of(state: &Value) -> Value {
    json!([state["since_secs"], state["after_member"]])
}

#[tokio::test]
async fn a_stale_authority_lists_nothing_and_the_others_stay_until_it_answers_again_parity() {
    let h = harness().await;
    let stale = FixtureAuthority::new("t15-stale");
    let steady = FixtureAuthority::new("t15-steady");
    let now = clock::now_secs();
    let stale_members = member_dids("T15StaleMember", 3);
    let steady_members = member_dids("T15SteadyMember", 3);
    stale.set_members(valid_rows(&stale, &stale_members, now));
    steady.set_members(valid_rows(&steady, &steady_members, now));
    set_policy(&h, policy_of("members", &[&stale, &steady])).await;
    let all: Vec<String> = stale_members.iter().chain(&steady_members).cloned().collect();
    seed_offerings(&h, "exchange", &all).await;
    drive_until_quiet(&h, "exchange", 5).await;
    assert_eq!(listed_count(&h).await, 6);

    // The stale authority refuses the feed and was last read over a day ago.
    stale.set_feed_error(-32013, "not a reader", None);
    age_authority_state(&h, stale.issuer_did(), 90_000).await;
    drive_until_quiet(&h, "exchange", 5).await;
    assert_eq!(listed_count(&h).await, 3, "only the other authority's members stay");
    let (info_w, info_n) = both_rpc(&h, "exchange.info", json!({})).await;
    assert_eq!(stripped(&info_w), stripped(&info_n));
    let shown = info_w["result"]["authorities"].as_array().unwrap();
    let stale_of =
        |issuer: &str| shown.iter().find(|a| a["issuer_did"] == issuer).unwrap()["stale"].clone();
    assert_eq!(stale_of(stale.issuer_did()), json!(true), "{info_w}");
    assert_eq!(stale_of(steady.issuer_did()), json!(false), "{info_w}");
    for wasm in [true, false] {
        let state = authority_state_of(&h, wasm, stale.issuer_did()).await;
        assert_eq!(state["stale"], json!(true), "wasm={wasm}: {state}");
        assert_eq!(state["last_error"], json!("not-a-reader"), "wasm={wasm}: {state}");
    }

    // It answers again: the same drive clears the flag, and the members are
    // back within one more drive. The failed try was 61 s ago.
    stale.clear_feed_error();
    set_authority_state_field(
        &h,
        stale.issuer_did(),
        "last_error_secs",
        json!(clock::now_secs().saturating_sub(61)),
    )
    .await;
    drive_exchange(&h).await;
    for wasm in [true, false] {
        let state = authority_state_of(&h, wasm, stale.issuer_did()).await;
        assert_eq!(state["stale"], json!(false), "wasm={wasm}: {state}");
    }
    drive_exchange(&h).await;
    assert_eq!(listed_count(&h).await, 6, "the answering authority lists its members again");
}

#[tokio::test]
async fn a_refused_feed_from_the_start_goes_stale_a_day_after_the_first_try_parity() {
    let h = harness().await;
    let authority = FixtureAuthority::new("t30");
    let now = clock::now_secs();
    authority.set_members(vec![valid_member_row(&authority, &owner_did(), now - 200, now - 10)]);
    authority.set_feed_error(-32013, "not a reader", None);
    set_policy(&h, policy_of("members", &[&authority])).await;
    enrol_signing(&h, "catalog").await;

    // The publish-time read does not need the feed, so it admits and lists.
    publish_offering_to_primary(&h, "hedge-refused-feed", "Hedge trimming").await;
    assert_eq!(listed_count(&h).await, 1);

    drive_exchange(&h).await;
    for wasm in [true, false] {
        let state = authority_state_of(&h, wasm, authority.issuer_did()).await;
        assert!(state["first_seen_secs"].is_u64(), "wasm={wasm}: {state}");
        assert_eq!(state["last_error"], json!("not-a-reader"), "wasm={wasm}: {state}");
        assert_eq!(state["stale"], json!(false), "wasm={wasm}: {state}");
    }
    assert_eq!(listed_count(&h).await, 1, "a day has not passed yet");

    age_authority_state(&h, authority.issuer_did(), 90_000).await;
    drive_until_quiet(&h, "exchange", 5).await;
    assert_eq!(listed_count(&h).await, 0, "the authority is stale, so it lists nothing");
}
