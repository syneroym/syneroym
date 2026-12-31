use serde_json::{Value, json};
use syneroym_core::config::AppSandboxRole;
use syneroym_roym_core::{
    exchange::{self, DISPATCH_HEADROOM_MS, MAX_HOPS, MAX_REFUSED_RESULTS, MAX_SOURCES},
    services,
};

use super::{fixtures::*, helpers::*};

// ---------------- exchange: the two-exchange scenarios ----------------
//
// These need a *second*, independently-stored exchange -- one this node
// does not own and cannot reach by a local dispatch. `did:key:hForeignWire`
// routes, over a genuine `execute_wasm_json_from_wire` / `host_for_wire`
// round trip with a verified caller, to this node's own exchange;
// `did:key:hForeignWire2` routes the same way to a second exchange
// instance holding its own store. `did:key:hForge1` / `hForge2` are canned
// hostile sources that serve forgeries the searcher's own verification
// rejects. Without this a merge scenario can only drive one exchange
// against itself, which never disagrees with itself about a version and
// never crowds its own page.

#[tokio::test]
async fn scenario_98_two_exchanges_disagreeing_about_a_version_merge_to_one_hit_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    ensure_dir2_synorg(&h).await;
    enrol_signing(&h, "catalog").await;

    // Version one into the second exchange; version two (same slug -> same
    // intent_id, superseding version one) into the primary. The two
    // exchanges now genuinely hold different current versions of one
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
        "both exchanges must be listed as sources: {mw}"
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

    // The second exchange holds more valid, recent offerings than one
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

    // Three offerings in one exchange, two in the other. `merge` visits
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
        "the exchange's truncated flag must reach the per-source outcome: {fw}"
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
    let longest_call = u64::from(exchange::find_budget_ms(MAX_HOPS));
    let wave_time = longest_call + 250;
    assert!(MAX_SOURCES <= defaults.call_all_max_calls);
    assert!(longest_call <= defaults.call_all_max_call_timeout_ms);
    assert!((waves as u64) * wave_time <= defaults.call_all_total_timeout_ms);
    assert!(
        (waves as u64) * wave_time + u64::from(DISPATCH_HEADROOM_MS) < epoch_ms,
        "wave time + headroom must fit inside dispatch epoch"
    );
}

/// An evidence read that asks friends makes one try, so what is left of the
/// guest call after it is the time to check the answer.
#[test]
fn one_question_that_asks_friends_fits_the_real_sandbox_defaults() {
    let epoch_ms = AppSandboxRole::default().dispatch_epoch_timeout_secs.saturating_mul(1000);
    let question_ms = exchange::find_budget_ms(1);
    assert!(u64::from(question_ms + DISPATCH_HEADROOM_MS) < epoch_ms);
}

fn signed_want(slug: &str, issued_at: u64, closes_at_secs: u64, boxed: bool) -> (String, String) {
    let intent_id = syneroym_roym_core::intent::derive_intent_id(
        &peer_did(),
        syneroym_roym_core::intent::IntentKind::Want,
        slug,
    )
    .unwrap();
    let mut params = want_params(slug, "Rice", issued_at);
    params["intent_id"] = json!(intent_id);
    params["kind"] = json!("want");
    params["status"] = json!("active");
    params["categories"] = json!(["gardening"]);
    params["want"]["closes_at_secs"] = json!(closes_at_secs);
    params["want"]["window"] = json!({ "earliest_secs": issued_at, "latest_secs": issued_at + 60 });
    if boxed {
        params["want"]["area"] = json!({
            "kind": "bbox",
            "min_lat_e6": 0, "min_lon_e6": 0, "max_lat_e6": 10_000, "max_lon_e6": 10_000
        });
    }
    let envelope = sign_as_peer(
        syneroym_roym_core::record::RECORD_INTENT,
        syneroym_roym_core::intent::INTENT_VERSION,
        &intent_id,
        params,
        None,
        issued_at,
    );
    (intent_id, envelope)
}

fn withdrawn_want(slug: &str, issued_at: u64, closes_at_secs: u64) -> (String, String) {
    let intent_id = syneroym_roym_core::intent::derive_intent_id(
        &peer_did(),
        syneroym_roym_core::intent::IntentKind::Want,
        slug,
    )
    .unwrap();
    let mut params = want_params(slug, "Rice", issued_at);
    params["intent_id"] = json!(intent_id);
    params["kind"] = json!("want");
    params["status"] = json!("withdrawn");
    params["categories"] = json!(["gardening"]);
    params["want"]["closes_at_secs"] = json!(closes_at_secs);
    params["want"]["window"] = json!({ "earliest_secs": issued_at, "latest_secs": issued_at + 60 });
    let envelope = sign_as_peer(
        syneroym_roym_core::record::RECORD_INTENT,
        syneroym_roym_core::intent::INTENT_VERSION,
        &intent_id,
        params,
        None,
        issued_at,
    );
    (intent_id, envelope)
}

#[tokio::test]
async fn a_want_with_a_box_area_is_refused_with_want_area_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    let now = wall_now();
    let (_, envelope) = signed_want("boxed-want", now, now + 86_400, true);
    let (pw, pn) = publish_signed_offering(&h, &envelope).await;
    assert_eq!(stripped(&pw), stripped(&pn));
    assert_eq!(pw["error"]["code"], -32602, "{pw}");
    assert_eq!(pw["error"]["data"]["code"], "want-area", "{pw}");
    let (pubs, _) = both_rpc(&h, "exchange.publications", json!({})).await;
    assert_eq!(pubs["result"]["publications"], json!([]));
}

#[tokio::test]
async fn a_want_is_found_by_kind_and_leaves_at_its_close_time_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    let now = wall_now();
    let (want_id, envelope) = signed_want("live-want", now, now + 86_400, false);
    let (pw, pn) = publish_signed_offering(&h, &envelope).await;
    assert_eq!(stripped(&pw), stripped(&pn));
    assert_eq!(pw["result"]["intent_id"], json!(want_id), "{pw}");

    let (sw, sn) = both_rpc(&h, "exchange.search", json!({ "query": { "kind": "want" } })).await;
    assert_eq!(stripped(&sw), stripped(&sn));
    let hits = sw["result"]["results"].as_array().expect("results");
    assert_eq!(hits.len(), 1, "{sw}");
    assert_eq!(hits[0]["intent_id"], json!(want_id));

    let (ow, on) = both_rpc(&h, "exchange.search", json!({ "query": {} })).await;
    assert_eq!(stripped(&ow), stripped(&on));
    assert!(ow["result"]["results"].as_array().is_some_and(Vec::is_empty), "{ow}");

    let (_, past_envelope) = signed_want("past-want", now - 1_000, now - 100, false);
    let (pw, pn) = publish_signed_offering(&h, &past_envelope).await;
    assert_eq!(stripped(&pw), stripped(&pn));
    assert_eq!(pw["error"]["data"]["code"], "want-closed", "{pw}");

    let short = wall_now();
    let (short_id, short_envelope) = signed_want("short-want", short, short + 4, false);
    let (pw, pn) = publish_signed_offering(&h, &short_envelope).await;
    assert_eq!(stripped(&pw), stripped(&pn));
    assert_eq!(pw["result"]["intent_id"], json!(short_id), "{pw}");
    tokio::time::sleep(std::time::Duration::from_secs(5)).await;
    let (sw, sn) = both_rpc(&h, "exchange.search", json!({ "query": { "kind": "want" } })).await;
    assert_eq!(stripped(&sw), stripped(&sn));
    let ids: Vec<&str> = sw["result"]["results"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|row| row["intent_id"].as_str())
        .collect();
    assert!(!ids.contains(&short_id.as_str()), "the past-close want is not listed: {sw}");
    assert!(ids.contains(&want_id.as_str()), "the live want stays listed: {sw}");
}

#[tokio::test]
async fn a_withdrawal_mark_stops_a_replay_and_expires_parity() {
    use super::fixtures_status::seed_service_rows;

    let h = harness().await;
    ensure_synorg(&h).await;
    let now = wall_now();
    let (want_id, active) = signed_want("withdraw-want", now, now + 86_400, false);
    let (pw, pn) = publish_signed_offering(&h, &active).await;
    assert_eq!(stripped(&pw), stripped(&pn));
    assert!(pw["result"]["record_id"].is_string(), "{pw}");

    let (_, withdrawn) = withdrawn_want("withdraw-want", now + 1, now + 86_400);
    let (pw, pn) = publish_signed_offering(&h, &withdrawn).await;
    assert_eq!(stripped(&pw), stripped(&pn));
    assert_eq!(pw["result"]["withdrawn"], json!(true), "{pw}");

    let (pw, pn) = publish_signed_offering(&h, &active).await;
    assert_eq!(stripped(&pw), stripped(&pn));
    assert_eq!(pw["error"]["code"], -32602, "an old active version is stale: {pw}");

    let (_, unknown_withdrawn) = withdrawn_want("unknown-withdraw-want", now + 1, now + 86_400);
    let (pw, pn) = publish_signed_offering(&h, &unknown_withdrawn).await;
    assert_eq!(stripped(&pw), stripped(&pn));
    assert_eq!(pw["result"]["withdrawn"], json!(true), "{pw}");
    for wasm in [true, false] {
        assert_eq!(
            super::fixtures_status::service_row_count(&h, wasm, "exchange", "withdrawals").await,
            1,
            "only the held intent gets a withdrawal mark"
        );
    }

    let old = json!({
        "intent_id": want_id,
        "record_id": "rec_old_withdrawn",
        "issued_at_secs": now + 1,
        "received_at_secs": now.saturating_sub(3_000_000u64),
        "closes_at_secs": now + 86_400
    });
    let rows = vec![(want_id.clone(), serde_json::to_vec(&old).unwrap())];
    for wasm in [true, false] {
        seed_service_rows(&h, wasm, "exchange", "withdrawals", &rows).await;
    }
    let (pw, pn) = publish_signed_offering(&h, &active).await;
    assert_eq!(stripped(&pw), stripped(&pn));
    assert!(
        pw["result"]["record_id"].is_string(),
        "after retention the old active version is taken: {pw}"
    );
}
