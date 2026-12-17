use serde_json::{Value, json};
use syneroym_core::config::AppSandboxRole;
use syneroym_roym_core::{
    exchange::{DISPATCH_HEADROOM_MS, FIND_SOURCE_TIMEOUT_MS, MAX_REFUSED_RESULTS, MAX_SOURCES},
    services,
};

use super::{fixtures::*, helpers::*};

// ---------------- directory: the two-directory scenarios ----------------
//
// These need a *second*, independently-stored directory -- one this node
// does not own and cannot reach by a local dispatch. `did:key:hForeignWire`
// routes, over a genuine `execute_wasm_json_from_wire` / `host_for_wire`
// round trip with a verified caller, to this node's own directory;
// `did:key:hForeignWire2` routes the same way to a second directory
// instance holding its own store. `did:key:hForge1` / `hForge2` are canned
// hostile sources that serve forgeries the searcher's own verification
// rejects. Without this a merge scenario can only drive one directory
// against itself, which never disagrees with itself about a version and
// never crowds its own page.

#[tokio::test]
async fn scenario_98_two_directories_disagreeing_about_a_version_merge_to_one_hit_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    ensure_dir2_synorg(&h).await;
    enrol_signing(&h, "catalog").await;

    // Version one into the second directory; version two (same slug -> same
    // intent_id, superseding version one) into the primary. The two
    // directories now genuinely hold different current versions of one
    // offering.
    let e1 = publish_offering_to_dir2(&h, "hedge-trimming-98", "Version one").await;
    let e2 = publish_offering_to_primary(&h, "hedge-trimming-98", "Version two").await;
    assert_ne!(e1, e2, "the two versions must be distinct signed envelopes");

    let (run_w, run_n, mw, mn) =
        fan_out(&h, &["did:key:hForeignWire", "did:key:hForeignWire2"]).await;
    assert_eq!(stripped(&mw), stripped(&mn));
    let hits = mw["result"]["hits"].as_array().unwrap();
    assert_eq!(hits.len(), 1, "one intent_id, whatever the version disagreement: {mw}");
    assert_eq!(hits[0]["versions_differ"], true, "{mw}");
    assert_eq!(
        hits[0]["sources"].as_array().unwrap().len(),
        2,
        "both directories must be listed as sources: {mw}"
    );

    // Whichever version won the merge, its bytes must be retrievable and be
    // one of the two we actually published -- `merge` returns projections,
    // never envelopes.
    assert!(hits[0].get("envelope").is_none(), "merge leaked an envelope: {mw}");
    let kept = hits[0]["record_id"].as_str().unwrap();
    let ew =
        one_rpc(&h, true, "exchange.run-envelope", json!({ "run_id": run_w, "record_id": kept }))
            .await;
    let en =
        one_rpc(&h, false, "exchange.run-envelope", json!({ "run_id": run_n, "record_id": kept }))
            .await;
    assert_eq!(ew, en);
    let got = ew["result"]["envelope"].as_str().unwrap();
    assert!(
        got == e1 || got == e2,
        "run-envelope must return a published envelope byte-for-byte: {ew}"
    );
}

#[tokio::test]
async fn scenario_102c_a_source_over_ten_results_keeps_all_of_them_on_the_merged_page_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    ensure_dir2_synorg(&h).await;
    enrol_signing(&h, "catalog").await;

    // The second directory holds more valid, recent offerings than one
    // source is allowed to contribute to a merged page; the primary holds
    // two. Splitting the stores alone does not bound one source's share
    // of the page -- only the per-source cap in `merge` does.
    let over = 11;
    for i in 0..over {
        publish_offering_to_dir2(&h, &format!("crowd-{i}"), &format!("Crowd {i}")).await;
    }
    for i in 0..2 {
        publish_offering_to_primary(&h, &format!("primary-{i}"), &format!("Primary {i}")).await;
    }

    let (_rw, _rn, mw, mn) = fan_out(&h, &["did:key:hForeignWire", "did:key:hForeignWire2"]).await;
    assert_eq!(stripped(&mw), stripped(&mn));
    let hits = mw["result"]["hits"].as_array().unwrap();

    let from = |dir: &str| {
        hits.iter()
            .filter(|hit| hit["sources"].as_array().unwrap().iter().any(|s| s["source"] == dir))
            .count()
    };
    assert_eq!(
        from("did:key:hForeignWire2"),
        over,
        "a source over ten results is no longer cut to ten: {mw}"
    );
    assert_eq!(from("did:key:hForeignWire"), 2, "the other source's results all survive: {mw}");
    assert_eq!(hits.len(), over + 2);
}

#[tokio::test]
async fn scenario_102d_forged_sources_are_refused_round_robined_and_crowd_out_no_hits_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;

    for i in 0..3 {
        publish_offering_to_primary(&h, &format!("good-{i}"), &format!("Good {i}")).await;
    }

    let (_rw, _rn, mw, mn) =
        fan_out(&h, &["did:key:hForeignWire", "did:key:hForge1", "did:key:hForge2"]).await;
    assert_eq!(stripped(&mw), stripped(&mn));

    let hits = mw["result"]["hits"].as_array().unwrap();
    assert_eq!(hits.len(), 3, "forged sources reduce the genuine hit count by nothing: {mw}");
    for hit in hits {
        assert_eq!(hit["verified"], true, "{mw}");
    }

    let refused = mw["result"]["refused"].as_array().unwrap();
    assert_eq!(refused.len(), MAX_REFUSED_RESULTS as usize, "refused evidence fills its cap: {mw}");
    let from = |dir: &str| {
        refused.iter().filter(|r| r["sources"].as_array().unwrap().iter().any(|s| s == dir)).count()
    };
    let (a, b) = (from("did:key:hForge1"), from("did:key:hForge2"));
    assert_eq!(a + b, MAX_REFUSED_RESULTS as usize, "{mw}");
    assert!(
        a >= MAX_REFUSED_RESULTS as usize / 3 && b >= MAX_REFUSED_RESULTS as usize / 3,
        "one forger must not dominate the refused block: hForge1={a} hForge2={b}: {mw}"
    );
}

#[tokio::test]
async fn scenario_119_merged_page_is_round_robin_order_not_intent_id_order_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    ensure_dir2_synorg(&h).await;
    enrol_signing(&h, "catalog").await;

    // Three offerings in one directory, two in the other. `merge` visits
    // sources in DID order (`hForeignWire` < `hForeignWire2`), so
    // round-robin produces exactly [W, W2, W, W2, W]. The two Dir2 slugs
    // are chosen so their ids sort below all three primary ids, so a page
    // sorted by `intent_id` cannot equal that sequence. That makes the
    // check below certain, not a one-in-120 chance.
    for i in 0..3 {
        publish_offering_to_primary(&h, &format!("rr-p-{i}"), &format!("Primary {i}")).await;
    }
    for (i, slug) in [(0, "aa-3"), (1, "zz-13")] {
        publish_offering_to_dir2(&h, slug, &format!("Dir2 {i}")).await;
    }

    let (_rw, _rn, mw, mn) = fan_out(&h, &["did:key:hForeignWire", "did:key:hForeignWire2"]).await;
    assert_eq!(stripped(&mw), stripped(&mn));
    let hits = mw["result"]["hits"].as_array().unwrap();
    assert_eq!(hits.len(), 5, "all five offerings make the page: {mw}");

    let source_of =
        |hit: &Value| hit["sources"].as_array().unwrap()[0]["source"].as_str().unwrap().to_string();
    let sequence: Vec<String> = hits.iter().map(source_of).collect();
    assert_eq!(
        sequence,
        vec![
            "did:key:hForeignWire",
            "did:key:hForeignWire2",
            "did:key:hForeignWire",
            "did:key:hForeignWire2",
            "did:key:hForeignWire",
        ],
        "the page must be in round-robin source order: {mw}"
    );

    // The bulletproof half: a `BTreeSet` iteration is *always* sorted by
    // intent_id, so this fails 100% of the time against that regression.
    let ids: Vec<String> =
        hits.iter().map(|h| h["intent_id"].as_str().unwrap().to_string()).collect();
    let mut sorted = ids.clone();
    sorted.sort();
    assert_ne!(ids, sorted, "the merged page must not be sorted by intent_id: {mw}");
}

#[tokio::test]
async fn scenario_120_a_source_that_truncates_says_so_per_source_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;

    // `did:key:hTrunc` answers with no hits but `truncated: true` -- the
    // "500 offerings, wanted rows hashed late, zero results" case. The flag
    // must reach the `exchange.find` outcomes.
    both_rpc(&h, "exchange.add-source", json!({ "did": "did:key:hTrunc" })).await;
    let (fw, fn_res) = both_rpc(&h, "exchange.find", json!({})).await;
    let mut w = fw.clone();
    let mut n = fn_res.clone();
    w["result"]["run_id"] = json!("stripped_run_id");
    n["result"]["run_id"] = json!("stripped_run_id");
    assert_eq!(stripped(&w), stripped(&n));

    let outcomes = fw["result"]["outcomes"].as_array().unwrap();
    let outcome = outcomes.iter().find(|o| o["source"] == "did:key:hTrunc").unwrap();
    assert_eq!(outcome["verified"], 0, "{fw}");
    assert_eq!(
        outcome["truncated"], true,
        "the directory's truncated flag must reach the per-source outcome: {fw}"
    );
}

#[tokio::test]
async fn scenario_121_a_named_area_query_discriminates_by_label_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;

    let mut blr_id = String::new();
    for (slug, label) in [("area-blr", "Bengaluru"), ("area-bom", "Mumbai")] {
        let mut params = full_offering_params(slug, label);
        params["location"]["service_area"] = json!([{ "kind": "named", "label": label }]);
        let (id, gw, _gn) = set_and_get(&h, params).await;
        if label == "Bengaluru" {
            blr_id = id;
        }
        let e = gw["result"]["envelope"].as_str().unwrap().to_string();
        publish_signed_offering(&h, &e).await;
    }

    let (w, n) = wire_invoke(
        &h,
        services::EXCHANGE,
        &env(
            "exchange.search",
            json!({ "query": json!({ "area": { "kind": "named", "label": "BENGALURU" } }) }),
        ),
    )
    .await;
    assert_eq!(stripped(&w), stripped(&n));
    let hits = w["result"]["results"].as_array().unwrap();
    assert_eq!(hits.len(), 1, "only the Bengaluru offering matches: {w}");
    assert_eq!(hits[0]["intent_id"], blr_id, "{w}");
    assert_eq!(hits[0]["area_match"]["kind"], "named");
}
#[test]
fn find_time_fits_the_real_sandbox_defaults() {
    let defaults = AppSandboxRole::default();
    let epoch_ms = defaults.dispatch_epoch_timeout_secs.saturating_mul(1000);
    let waves = MAX_SOURCES.div_ceil(defaults.call_all_max_concurrency);
    let wave_time = u64::from(FIND_SOURCE_TIMEOUT_MS) + 250;
    assert!(MAX_SOURCES <= defaults.call_all_max_calls);
    assert!(u64::from(FIND_SOURCE_TIMEOUT_MS) <= defaults.call_all_max_call_timeout_ms);
    assert!((waves as u64) * wave_time <= defaults.call_all_total_timeout_ms);
    assert!(
        (waves as u64) * wave_time + u64::from(DISPATCH_HEADROOM_MS) < epoch_ms,
        "wave time + headroom must fit inside dispatch epoch"
    );
}
