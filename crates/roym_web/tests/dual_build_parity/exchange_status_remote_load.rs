//! Load bounds of the exchange's remote-authority reads: many authorities in
//! one drive, and the search guard with many authorities per offering.

use std::time::Duration;

use serde_json::json;
use syneroym_core::config::sandbox;
use syneroym_roym_core::{
    clock, exchange::MAX_FEED_CALLS_PER_ROUND, membership::MembershipEvidence,
    method::membership::MemberStatusRow,
};

use super::{fixtures::*, fixtures_status::*, helpers::*};

const OPEN_LISTED_UNTIL_SECS: u64 = (1u64 << 53) - 1;
/// Under the guest's default 5 s dispatch limit, with room for the other
/// tests that share the machine. One page takes about 0.7 s on a quiet
/// machine after the cache row carries its verdict window.
const SEARCH_PAGE_BUDGET: Duration = Duration::from_millis(1_500);

fn authorities(prefix: &str, count: usize) -> Vec<FixtureAuthority> {
    (0..count).map(|i| FixtureAuthority::new(&format!("{prefix}-{i}"))).collect()
}

#[tokio::test]
async fn eight_authorities_with_many_members_settle_and_then_make_no_call_parity() {
    let h = harness().await;
    let set = authorities("t35", 8);
    let now = clock::now_secs();
    for (a, authority) in set.iter().enumerate() {
        let members: Vec<String> = (0..250).map(|i| format!("did:key:zT35A{a}M{i:03}")).collect();
        let rows =
            members.iter().map(|m| valid_member_row(authority, m, now - 200, now - 100)).collect();
        authority.set_members(rows);
    }
    let refs: Vec<&FixtureAuthority> = set.iter().collect();
    set_policy(&h, policy_of("members", &refs)).await;

    // Local runs settle in 2 WASM drives. A loaded CI machine can need more
    // because a drive starts no round with under 2 s left of its 3 s budget,
    // so a drive that answers again must show either at least two rounds or
    // at least one second spent. A one-round regression fails that check.
    // The loose 8-drive bound is only a guard against hangs.
    let mut wasm_drives = 0usize;
    let mut slowest = Duration::ZERO;
    loop {
        let (w, elapsed) = drive_wasm_timed(&h, "exchange").await;
        assert!(w["result"].is_object(), "wasm drive: {w}");
        wasm_drives += 1;
        slowest = slowest.max(elapsed);
        if w["result"]["again"] == json!(true) {
            let rounds = w["result"]["rounds"].as_u64().unwrap_or(0);
            assert!(
                rounds >= 2 || elapsed >= Duration::from_secs(1),
                "wasm drive {wasm_drives} answered again after {rounds} round(s) in {elapsed:?}"
            );
        }
        assert!(wasm_drives <= 8, "wasm drive did not settle in 8: {w}");
        if w["result"]["again"] == json!(false) {
            break;
        }
    }
    let mut native_drives = 0usize;
    loop {
        let n = drive_native_local(&h, "exchange").await;
        assert!(n["result"].is_object(), "native drive: {n}");
        native_drives += 1;
        assert!(native_drives <= 30, "native drive did not settle in 30: {n}");
        if n["result"]["again"] == json!(false) {
            break;
        }
    }
    assert!(wasm_drives <= 8, "the full reads took {wasm_drives} drives");
    assert!(slowest < Duration::from_secs(5), "a wasm drive took {slowest:?}");
    for wasm in [true, false] {
        let rows = service_row_count(&h, wasm, "exchange", "status_cache").await;
        let mut states = Vec::new();
        for authority in &set {
            let filter = json!({ "issuer_did": authority.issuer_did() }).to_string();
            let count =
                service_row_count_where(&h, wasm, "exchange", "status_cache", Some(filter)).await;
            states.push(count);
        }
        assert_eq!(rows, 2_000, "wasm={wasm}: {states:?}");
    }

    let wasm_before: usize = set.iter().map(|a| h.wasm_proxy.target_invocations(a.address())).sum();
    let native_before: usize =
        set.iter().map(|a| h.native_proxy.target_invocations(a.address())).sum();
    drive_exchange(&h).await;
    let wasm_after: usize = set.iter().map(|a| h.wasm_proxy.target_invocations(a.address())).sum();
    let native_after: usize =
        set.iter().map(|a| h.native_proxy.target_invocations(a.address())).sum();
    assert_eq!(wasm_after, wasm_before, "a settled exchange makes no call");
    assert_eq!(native_after, native_before, "a settled exchange makes no call");
}

#[tokio::test]
async fn a_first_drive_calls_each_of_eight_authorities_once_parity() {
    assert!(
        MAX_FEED_CALLS_PER_ROUND <= sandbox::default_call_all_max_concurrency(),
        "one round must be one wave of call-all"
    );
    let h = harness().await;
    let set = authorities("t18-drive", 8);
    let refs: Vec<&FixtureAuthority> = set.iter().collect();
    set_policy(&h, policy_of("members", &refs)).await;
    let wasm_before: Vec<usize> =
        set.iter().map(|a| h.wasm_proxy.target_invocations(a.address())).collect();
    let native_before: Vec<usize> =
        set.iter().map(|a| h.native_proxy.target_invocations(a.address())).collect();
    drive_exchange(&h).await;
    for (i, authority) in set.iter().enumerate() {
        let wasm = h.wasm_proxy.target_invocations(authority.address()) - wasm_before[i];
        let native = h.native_proxy.target_invocations(authority.address()) - native_before[i];
        assert_eq!((wasm, native), (1, 1), "authority {i} gets one feed call");
    }
}

fn guard_index_row(member_did: &str, i: usize, now: u64) -> (String, Vec<u8>) {
    let intent_id = format!("int_guard_{i:04}");
    let mut row = drive_index_row(member_did, &intent_id, &format!("rec_guard_{i:04}"), now);
    row["listed_until_secs"] = json!(OPEN_LISTED_UNTIL_SECS);
    (format!("{intent_id}#0"), serde_json::to_vec(&row).unwrap())
}

async fn seed_guard_case(h: &Harness, set: &[FixtureAuthority], valid_last: bool) {
    create_exchange_collections(h).await;
    let now = clock::now_secs();
    let members: Vec<String> = (0..200).map(|i| format!("did:key:zT18Member{i:04}")).collect();
    let index: SeedRows =
        members.iter().enumerate().map(|(i, m)| guard_index_row(m, i, now)).collect();
    let mut cache: SeedRows = Vec::new();
    for (a, authority) in set.iter().enumerate() {
        for member in &members {
            let row: MemberStatusRow = if valid_last && a == set.len() - 1 {
                valid_member_row(authority, member, now - 200, now - 100)
            } else {
                revoked_member_row(authority, member, now - 200, now - 50, now - 50)
            };
            let evidence: MembershipEvidence = row.evidence;
            cache.push(status_cache_row_json(
                authority.issuer_did(),
                member,
                &evidence,
                now - 50,
                now,
            ));
        }
    }
    for wasm in [true, false] {
        seed_service_rows(h, wasm, "exchange", "search_index", &index).await;
        seed_service_rows(h, wasm, "exchange", "status_cache", &cache).await;
    }
}

async fn one_search_page_is_fast(h: &Harness, expect_hits: bool) {
    let (answer, elapsed) = wasm_search_timed(h).await;
    eprintln!("search page (expect_hits={expect_hits}) took {elapsed:?}");
    assert!(elapsed < SEARCH_PAGE_BUDGET, "one search page took {elapsed:?}");
    let listed = answer["result"]["facets"]["categories"]
        .as_array()
        .map_or(0, |c| c.iter().filter_map(|f| f["count"].as_u64()).sum::<u64>());
    assert_eq!(listed > 0, expect_hits, "listed {listed}: {answer}");
}

#[tokio::test]
async fn a_search_page_over_two_hundred_offerings_and_eight_authorities_stays_fast_parity() {
    for valid_last in [true, false] {
        let h = harness().await;
        let set = authorities(if valid_last { "t18-valid" } else { "t18-none" }, 8);
        let refs: Vec<&FixtureAuthority> = set.iter().collect();
        set_policy(&h, policy_of("members", &refs)).await;
        seed_guard_case(&h, &set, valid_last).await;
        one_search_page_is_fast(&h, valid_last).await;
    }
}
