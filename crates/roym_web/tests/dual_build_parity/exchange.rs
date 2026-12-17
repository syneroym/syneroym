use std::sync::atomic::Ordering;

use serde_json::{Value, json};
use syneroym_roym_core::services;
use syneroym_rpc::AuthLevel;

use super::{fixtures::*, helpers::*, trust_fixtures::*};

// ---------------- directory ----------------
//
// A note on coverage. Directory scenarios run against three shapes of
// source:
//   - `wire_invoke` / `wire_invoke_as` -- a genuine
//     `execute_wasm_json_from_wire` / `host_for_wire` round trip into this
//     node's own directory, proving the admission table on both builds.
//   - `did:key:hForeignWire` and `did:key:hForeignWire2` -- two
//     independently-stored directories (`directory` and `directory2`) reached
//     through the wire-flavoured proxy target, so a merge scenario can show two
//     directories disagreeing about a version and that one source's results
//     survive another's forgeries.
//   - `did:key:hForeign` -- the degenerate loopback, routed back to this same
//     directory over the local dispatch path, kept for the earlier client-half
//     scenarios that a real second store would not change.

#[tokio::test]
async fn scenario_76_directory_info_over_the_wire_has_no_roster_parity() {
    let h = harness().await;
    set_membership_authority(&h).await;
    exchange_set_settings(
        &h,
        json!({
            "name": "Guild", "rules": "Rules text", "area": [], "categories": [],
            "support_contact": "s@example.org", "dispute_path": "d",
            "retention_secs": 2_592_000,
            "publication_limits": { "window_secs": 86400, "max_per_window": 20 }
        }),
    )
    .await;
    both_rpc(&h, "member.add", json!({ "did": "did:key:zMember1", "note": "" })).await;

    for auth in [AuthLevel::Delegated, AuthLevel::System] {
        let (w, n) =
            wire_invoke_as(&h, services::EXCHANGE, &env("exchange.info", json!({})), auth).await;
        assert_eq!(w, n);
        assert_eq!(w["result"]["name"], "Guild");
        assert!(
            w["result"].get("member_count").is_none(),
            "exchange info has no member count: {w}"
        );
        assert!(w["result"].get("members").is_none(), "info leaked a roster: {w}");
    }
}

#[tokio::test]
async fn scenario_79_publish_from_verified_wire_caller_stores_the_envelope_byte_for_byte_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    let (_id, gw, _gn) =
        set_and_get(&h, full_offering_params("hedge-trimming-79", "Hedge trimming")).await;
    let envelope = gw["result"]["envelope"].as_str().unwrap().to_string();

    let (pw, pn) = publish_signed_offering(&h, &envelope).await;
    assert_eq!(pw, pn);
    assert!(pw["result"]["intent_id"].is_string(), "{pw}");

    let (sw, sn) =
        wire_invoke(&h, services::EXCHANGE, &env("exchange.search", json!({ "query": json!({}) })))
            .await;
    assert_eq!(stripped(&sw), stripped(&sn));
    let hits = sw["result"]["results"].as_array().unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0]["envelope"], json!(envelope), "the directory must store the exact bytes");
}

#[tokio::test]
async fn scenario_80_publish_from_anonymous_wire_caller_is_refused_parity() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let (_id, gw, _gn) =
        set_and_get(&h, full_offering_params("hedge-trimming-80", "Hedge trimming")).await;
    let envelope = gw["result"]["envelope"].as_str().unwrap().to_string();

    let (w, n) = wire_invoke_as(
        &h,
        services::EXCHANGE,
        &env("exchange.publish", json!({ "envelope": envelope })),
        AuthLevel::System,
    )
    .await;
    assert_eq!(w, n);
    assert_eq!(w["error"]["code"], -32013);
}

#[tokio::test]
async fn scenario_81_publish_of_a_tampered_envelope_is_refused_with_a_reason_parity() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let (_id, gw, _gn) =
        set_and_get(&h, full_offering_params("hedge-trimming-81", "Hedge trimming")).await;
    let mut envelope: Value =
        serde_json::from_str(gw["result"]["envelope"].as_str().unwrap()).unwrap();
    envelope["payload"]["title"] = json!("Tampered");

    let (w, n) = publish_signed_offering(&h, &envelope.to_string()).await;
    assert_eq!(w, n);
    assert_eq!(w["error"]["code"], -32602);
    assert!(w["error"]["message"].as_str().unwrap().contains("signature"), "{w}");
}

#[tokio::test]
async fn scenario_83_publication_limiter_refuses_past_the_budget_with_a_usable_retry_after_secs_parity()
 {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    set_membership_authority(&h).await;
    exchange_set_settings(
        &h,
        json!({
            "name": "Guild", "rules": "r", "area": [], "categories": FIXTURE_CATEGORIES,
            "support_contact": "s", "dispute_path": "d",
            "retention_secs": 2_592_000,
            "publication_limits": { "window_secs": 86400, "max_per_window": 1 }
        }),
    )
    .await;
    grant_owner_credential(&h).await;

    let (_id, gw, _gn) = set_and_get(&h, full_offering_params("hedge-trimming-83a", "First")).await;
    let e1 = gw["result"]["envelope"].as_str().unwrap().to_string();
    let (pw1, pn1) = publish_signed_offering(&h, &e1).await;
    assert_eq!(pw1, pn1);
    assert!(pw1["result"].is_object(), "{pw1}");

    let (_id2, gw2, _gn2) =
        set_and_get(&h, full_offering_params("hedge-trimming-83b", "Second")).await;
    let e2 = gw2["result"]["envelope"].as_str().unwrap().to_string();
    let (pw2, pn2) = publish_signed_offering(&h, &e2).await;
    assert_eq!(stripped(&pw2), stripped(&pn2));
    assert_eq!(pw2["error"]["code"], -32602);
    assert!(pw2["error"]["data"]["retry_after_secs"].as_u64().unwrap() > 0);
}

#[tokio::test]
async fn scenario_84_a_withdrawn_publication_consumes_no_budget_and_clears_the_index_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    let (id, gw, _gn) =
        set_and_get(&h, full_offering_params("hedge-trimming-84", "Withdraw me")).await;
    let e1 = gw["result"]["envelope"].as_str().unwrap().to_string();
    publish_signed_offering(&h, &e1).await;

    both_rpc(&h, "intent.withdraw", json!({ "intent_id": id })).await;
    let (gw2, gn2) = both_rpc(&h, "intent.get", json!({ "intent_id": id })).await;
    assert_eq!(stripped(&gw2), stripped(&gn2));
    let e2 = gw2["result"]["envelope"].as_str().unwrap().to_string();
    let (pw, pn) = publish_signed_offering(&h, &e2).await;
    assert_eq!(pw, pn);
    assert_eq!(pw["result"]["withdrawn"], true);

    let (sw, sn) =
        wire_invoke(&h, services::EXCHANGE, &env("exchange.search", json!({ "query": json!({}) })))
            .await;
    assert_eq!(stripped(&sw), stripped(&sn));
    assert_eq!(sw["result"]["results"].as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn scenario_84b_republishing_with_fewer_service_areas_leaves_no_stale_index_rows_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    let five_areas: Vec<Value> = (0..5)
        .map(|i| json!({ "kind": "circle", "lat_e6": 52_000_000 + i, "lon_e6": 13_000_000, "radius_m": 1000 }))
        .collect();
    let mut params = full_offering_params("hedge-trimming-84b", "Many areas");
    params["location"]["service_area"] = json!(five_areas);
    let (_id, gw, _gn) = set_and_get(&h, params).await;
    let e1 = gw["result"]["envelope"].as_str().unwrap().to_string();
    publish_signed_offering(&h, &e1).await;

    let mut params2 = full_offering_params("hedge-trimming-84b", "Many areas");
    params2["location"]["service_area"] = json!([five_areas[0].clone(), five_areas[1].clone()]);
    let (_id2, gw2, _gn2) = set_and_get(&h, params2).await;
    let e2 = gw2["result"]["envelope"].as_str().unwrap().to_string();
    let (pw, pn) = publish_signed_offering(&h, &e2).await;
    assert_eq!(pw, pn);
    assert!(pw["result"]["intent_id"].is_string(), "{pw}");

    let (sw, sn) = wire_invoke(
        &h,
        services::EXCHANGE,
        &env("exchange.search", json!({ "query": json!({ "area": { "kind": "bbox", "min_lat_e6": 0, "min_lon_e6": 0, "max_lat_e6": 90_000_000, "max_lon_e6": 90_000_000 } }) })),
    )
    .await;
    assert_eq!(stripped(&sw), stripped(&sn));
    // One offering, whatever the surviving area count -- if a stale row
    // referencing the old record_id survived, this would either double the
    // hit or leave a dangling reference `exchange.search` cannot resolve.
    assert_eq!(sw["result"]["results"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn scenario_84c_a_draft_offering_is_refused_at_publish_parity() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let mut params = full_offering_params("hedge-trimming-84c", "Draft");
    params["status"] = json!("draft");
    let (_id, gw, _gn) = set_and_get(&h, params).await;
    let e = gw["result"]["envelope"].as_str().unwrap().to_string();
    let (w, n) = publish_signed_offering(&h, &e).await;
    assert_eq!(w, n);
    assert_eq!(w["error"]["code"], -32602);
    assert!(w["error"]["message"].as_str().unwrap().contains("draft"), "{w}");
}

#[tokio::test]
async fn scenario_86_search_by_category_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    let (_id, gw, _gn) =
        set_and_get(&h, full_offering_params("hedge-trimming-86", "Hedge trimming")).await;
    let e = gw["result"]["envelope"].as_str().unwrap().to_string();
    publish_signed_offering(&h, &e).await;

    let (hit_w, hit_n) = wire_invoke(
        &h,
        services::EXCHANGE,
        &env("exchange.search", json!({ "query": json!({ "category": "gardening" }) })),
    )
    .await;
    assert_eq!(stripped(&hit_w), stripped(&hit_n));
    assert_eq!(hit_w["result"]["results"].as_array().unwrap().len(), 1);

    let (miss_w, miss_n) = wire_invoke(
        &h,
        services::EXCHANGE,
        &env("exchange.search", json!({ "query": json!({ "category": "plumbing" }) })),
    )
    .await;
    assert_eq!(stripped(&miss_w), stripped(&miss_n));
    assert_eq!(miss_w["result"]["results"].as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn scenario_87_search_by_free_text_case_insensitive_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    let (_id, gw, _gn) =
        set_and_get(&h, full_offering_params("hedge-trimming-87", "Hedge Trimming")).await;
    let e = gw["result"]["envelope"].as_str().unwrap().to_string();
    publish_signed_offering(&h, &e).await;

    let (w, n) = wire_invoke(
        &h,
        services::EXCHANGE,
        &env("exchange.search", json!({ "query": json!({ "text": "HEDGE" }) })),
    )
    .await;
    assert_eq!(stripped(&w), stripped(&n));
    assert_eq!(w["result"]["results"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn scenario_88_89_geometric_search_refines_exactly_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    // The offering's own circle is centred at (52.0, 13.0) with radius 5 km.
    let (_id, gw, _gn) =
        set_and_get(&h, full_offering_params("hedge-trimming-89", "Hedge trimming")).await;
    let e = gw["result"]["envelope"].as_str().unwrap().to_string();
    publish_signed_offering(&h, &e).await;

    // A box that intersects the offering's own bounding box.
    let (hit_w, hit_n) = wire_invoke(
        &h,
        services::EXCHANGE,
        &env(
            "exchange.search",
            json!({ "query": json!({ "area": { "kind": "bbox", "min_lat_e6": 51_990_000, "min_lon_e6": 12_990_000, "max_lat_e6": 52_010_000, "max_lon_e6": 13_010_000 } }) }),
        ),
    )
    .await;
    assert_eq!(stripped(&hit_w), stripped(&hit_n));
    assert_eq!(hit_w["result"]["results"].as_array().unwrap().len(), 1);
    assert_eq!(hit_w["result"]["results"][0]["area_match"]["kind"], "geometric");

    // A box inside the circle's over-covering bounding box corner, but far
    // outside the true 5 km circle -- the exact refinement, not the sieve.
    let (miss_w, miss_n) = wire_invoke(
        &h,
        services::EXCHANGE,
        &env(
            "exchange.search",
            json!({ "query": json!({ "area": { "kind": "bbox", "min_lat_e6": 52_040_000, "min_lon_e6": 13_060_000, "max_lat_e6": 52_041_000, "max_lon_e6": 13_061_000 } }) }),
        ),
    )
    .await;
    assert_eq!(stripped(&miss_w), stripped(&miss_n));
    assert_eq!(
        miss_w["result"]["results"].as_array().unwrap().len(),
        0,
        "the sieve's over-coverage must be refined away: {miss_w}"
    );
}

#[tokio::test]
async fn scenario_90_a_named_area_offering_matches_only_by_label_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    let mut params = full_offering_params("hedge-trimming-90", "Hedge trimming");
    params["location"]["service_area"] = json!([{ "kind": "named", "label": "Bengaluru" }]);
    let (_id, gw, _gn) = set_and_get(&h, params).await;
    let e = gw["result"]["envelope"].as_str().unwrap().to_string();
    publish_signed_offering(&h, &e).await;

    let (geo_w, geo_n) = wire_invoke(
        &h,
        services::EXCHANGE,
        &env("exchange.search", json!({ "query": json!({ "area": { "kind": "bbox", "min_lat_e6": 0, "min_lon_e6": 0, "max_lat_e6": 90_000_000, "max_lon_e6": 90_000_000 } }) })),
    )
    .await;
    assert_eq!(stripped(&geo_w), stripped(&geo_n));
    assert_eq!(
        geo_w["result"]["results"].as_array().unwrap().len(),
        0,
        "a named-only area must not match a geometric query"
    );

    let (label_w, label_n) = wire_invoke(
        &h,
        services::EXCHANGE,
        &env(
            "exchange.search",
            json!({ "query": json!({ "area": { "kind": "named", "label": "bengaluru" } }) }),
        ),
    )
    .await;
    assert_eq!(stripped(&label_w), stripped(&label_n));
    assert_eq!(label_w["result"]["results"].as_array().unwrap().len(), 1);
    assert_eq!(label_w["result"]["results"][0]["area_match"]["kind"], "named");
}

#[tokio::test]
async fn scenario_91_no_location_block_shows_only_under_a_no_area_query_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    let mut params = full_offering_params("hedge-trimming-91", "Hedge trimming");
    params.as_object_mut().unwrap().remove("location");
    let (_id, gw, _gn) = set_and_get(&h, params).await;
    let e = gw["result"]["envelope"].as_str().unwrap().to_string();
    publish_signed_offering(&h, &e).await;

    let (none_w, none_n) =
        wire_invoke(&h, services::EXCHANGE, &env("exchange.search", json!({ "query": json!({}) })))
            .await;
    assert_eq!(stripped(&none_w), stripped(&none_n));
    assert_eq!(none_w["result"]["results"].as_array().unwrap().len(), 1);
    assert_eq!(none_w["result"]["results"][0]["area_match"]["kind"], "no-area-stated");

    let (geo_w, geo_n) = wire_invoke(
        &h,
        services::EXCHANGE,
        &env("exchange.search", json!({ "query": json!({ "area": { "kind": "bbox", "min_lat_e6": 0, "min_lon_e6": 0, "max_lat_e6": 90_000_000, "max_lon_e6": 90_000_000 } }) })),
    )
    .await;
    assert_eq!(stripped(&geo_w), stripped(&geo_n));
    assert_eq!(geo_w["result"]["results"].as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn scenario_93_a_search_response_carries_no_verification_verdict_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    let (_id, gw, _gn) =
        set_and_get(&h, full_offering_params("hedge-trimming-93", "Hedge trimming")).await;
    let e = gw["result"]["envelope"].as_str().unwrap().to_string();
    publish_signed_offering(&h, &e).await;

    let (w, n) =
        wire_invoke(&h, services::EXCHANGE, &env("exchange.search", json!({ "query": json!({}) })))
            .await;
    assert_eq!(stripped(&w), stripped(&n));
    assert_browse_carries_no_verdict(&w["result"], &w);
}

#[tokio::test]
async fn scenario_94_search_over_the_wire_anonymous_succeeds_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    let (_id, gw, _gn) =
        set_and_get(&h, full_offering_params("hedge-trimming-94", "Hedge trimming")).await;
    let e = gw["result"]["envelope"].as_str().unwrap().to_string();
    publish_signed_offering(&h, &e).await;

    let (w, n) = wire_invoke_as(
        &h,
        services::EXCHANGE,
        &env("exchange.search", json!({ "query": json!({}) })),
        AuthLevel::System,
    )
    .await;
    assert_eq!(stripped(&w), stripped(&n));
    assert_eq!(w["result"]["results"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn scenario_96_client_sources_add_list_remove_round_trip_parity() {
    let h = harness().await;
    let (aw, an) = both_rpc(
        &h,
        "exchange.add-source",
        json!({ "did": "did:key:hForeign", "label": "Neighbour Guild" }),
    )
    .await;
    assert_eq!(stripped(&aw), stripped(&an));
    let (lw, ln) = both_rpc(&h, "exchange.sources", json!({})).await;
    assert_eq!(stripped(&lw), stripped(&ln));
    assert_eq!(lw["result"]["sources"].as_array().unwrap().len(), 1);
    let (rw, rn) =
        both_rpc(&h, "exchange.remove-source", json!({ "did": "did:key:hForeign" })).await;
    assert_eq!(rw, rn);
    assert_eq!(rw["result"]["removed"], true);
}

#[tokio::test]
async fn scenario_106_offering_history_returns_only_the_named_intents_versions_parity() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let (id_a, _, _) = set_and_get(&h, full_offering_params("hedge-trimming-106a", "A")).await;
    let (id_b, _, _) = set_and_get(&h, full_offering_params("hedge-trimming-106b", "B")).await;
    set_and_get(&h, {
        let mut p = full_offering_params("hedge-trimming-106a", "A v2");
        p["slug"] = json!("hedge-trimming-106a");
        p
    })
    .await;

    let (w, n) = both_rpc(&h, "intent.history", json!({ "intent_id": id_a })).await;
    assert_eq!(w, n);
    assert_eq!(w["result"]["history"].as_array().unwrap().len(), 2);
    let (w2, n2) = both_rpc(&h, "intent.history", json!({ "intent_id": id_b })).await;
    assert_eq!(w2, n2);
    assert_eq!(w2["result"]["history"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn scenario_106b_every_client_half_verb_is_refused_over_the_wire_parity() {
    let h = harness().await;
    for method in [
        "exchange.find",
        "exchange.run-envelope",
        "exchange.start-run",
        "exchange.query-source",
        "exchange.merge",
    ] {
        let (w, n) = h.wire_invoke(services::EXCHANGE, &env(method, json!({}))).await;
        assert_eq!(w, n, "{method}");
        assert_eq!(w["error"]["code"], -32013, "{method}: {w}");
    }
    for method in ["exchange.start-run", "exchange.query-source", "exchange.merge"] {
        let (lw, ln) = both_rpc(&h, method, json!({})).await;
        assert_eq!(lw, ln, "{method}");
        assert_eq!(lw["error"]["code"], -32601, "{method}: {lw}");
    }
    let (sw, sn) = h
        .wire_invoke(services::EXCHANGE, &env("exchange.search", json!({ "query": json!({}) })))
        .await;
    assert_eq!(stripped(&sw), stripped(&sn));
    assert_ne!(sw["error"]["code"].as_i64(), Some(-32013));
}

#[tokio::test]
async fn scenario_109_no_wire_reachable_method_calls_a_sibling_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    both_rpc(&h, "member.add", json!({ "did": "did:key:zMember109" })).await;
    enrol_signing(&h, "catalog").await;

    // Real state, not an empty directory: a published offering search can
    // return, settings info can read, and a valid envelope publish can
    // reach the handler body -- so the proxy counter has a genuine chance
    // to move if any handler were to call a sibling.
    let e = publish_offering_to_primary(&h, "hedge-109", "Hedge 109").await;
    drive_exchange(&h).await;
    let before_w = h.wasm_proxy.invocations.load(Ordering::SeqCst);
    let before_n = h.native_proxy.invocations.load(Ordering::SeqCst);

    // A valid-envelope publish (reaches the handler, consumes budget, writes
    // rows), an anonymous search that returns the hit, and info.
    let (_pw, _pn) = publish_signed_offering(&h, &e).await;
    let (sw, _sn) = wire_invoke_as(
        &h,
        services::EXCHANGE,
        &env("exchange.search", json!({ "query": json!({}) })),
        AuthLevel::System,
    )
    .await;
    assert!(
        !sw["result"]["results"].as_array().unwrap().is_empty(),
        "the search must actually return a hit for this to prove anything: {sw}"
    );
    h.wire_invoke(services::EXCHANGE, &env("exchange.info", json!({}))).await;
    // And the original degenerate case: a junk envelope returns before the
    // handler does anything.
    h.wire_invoke(services::EXCHANGE, &env("exchange.publish", json!({ "envelope": "x" }))).await;

    assert_eq!(
        h.wasm_proxy.invocations.load(Ordering::SeqCst),
        before_w,
        "a wire-reachable directory method made a wasm proxy call"
    );
    assert_eq!(
        h.native_proxy.invocations.load(Ordering::SeqCst),
        before_n,
        "a wire-reachable directory method made a native proxy call"
    );
}

#[tokio::test]
async fn scenario_118_directory_verbs_match_their_wire_reach_parity() {
    let h = harness().await;
    for method in &all_exchange_verbs() {
        // Every listed verb must be a real dispatch arm, not a stale or
        // mistyped name: a local call must not answer method-not-found.
        let (lw, ln) = h.local_invoke(services::EXCHANGE, &env(method, json!({}))).await;
        for (label, v) in [("wasm", &lw), ("native", &ln)] {
            assert_ne!(
                v["error"]["code"].as_i64(),
                Some(-32601),
                "{label} {method} is in directory table but dispatch does not know it: {v}"
            );
        }

        let (w, n) = h.wire_invoke(services::EXCHANGE, &env(method, json!({}))).await;
        let reachable = WIRE_REACHABLE_EXCHANGE_VERBS.contains(&method.as_str());
        for (label, v) in [("wasm", &w), ("native", &n)] {
            let code = v["error"]["code"].as_i64();
            if reachable {
                assert_ne!(
                    code,
                    Some(-32013),
                    "{label} {method} must be reachable over the wire: {v}"
                );
            } else {
                assert_eq!(
                    code,
                    Some(-32013),
                    "{label} {method} must answer -32013 over the wire: {v}"
                );
            }
        }
    }
}

#[tokio::test]
async fn scenario_110_search_with_an_extreme_radius_is_refused_not_a_crash_parity() {
    let h = harness().await;
    // Reachable by an anonymous stranger; before the fix this drove
    // `bounding_box`/`areas_intersect` into `i64`/`u64` overflow instead
    // of being refused by `Area::validate`.
    let (w, n) = wire_invoke_as(
        &h,
        services::EXCHANGE,
        &env(
            "exchange.search",
            json!({ "query": json!({ "area": { "kind": "circle", "lat_e6": 1, "lon_e6": 1, "radius_m": u64::MAX } }) }),
        ),
        AuthLevel::System,
    )
    .await;
    assert_eq!(w, n);
    assert_eq!(w["error"]["code"], -32602, "{w}");
}

#[tokio::test]
async fn scenario_111_a_browse_query_with_a_bad_category_is_refused_parity() {
    let h = harness().await;
    let (w, n) = wire_invoke_as(
        &h,
        services::EXCHANGE,
        &env("exchange.search", json!({ "query": json!({ "category": "A".repeat(100) }) })),
        AuthLevel::System,
    )
    .await;
    assert_eq!(w, n);
    assert_eq!(w["error"]["code"], -32602, "{w}");
}

#[tokio::test]
async fn scenario_112_publish_is_refused_on_a_node_with_no_synorg_parity() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    // Deliberately no `ensure_synorg`: this node has never declared
    // itself a SynOrg (no `settings` row).
    let (_id, gw, _gn) =
        set_and_get(&h, full_offering_params("hedge-trimming-112", "Hedge trimming")).await;
    let e = gw["result"]["envelope"].as_str().unwrap().to_string();
    let (w, n) = publish_signed_offering(&h, &e).await;
    assert_eq!(w, n);
    assert_eq!(w["error"]["code"], -32602, "{w}");
    assert_eq!(w["error"]["data"]["code"], "no-exchange", "{w}");
}

#[tokio::test]
async fn scenario_113_a_local_publish_uses_this_installations_own_owner_as_published_by_parity() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    ensure_synorg(&h).await;
    let (_id, gw, _gn) =
        set_and_get(&h, full_offering_params("hedge-trimming-113", "Hedge trimming")).await;
    let e = gw["result"]["envelope"].as_str().unwrap().to_string();
    // `both_rpc` drives this through `web`'s local dispatch path (`
    // Caller::Internal`), not the wire -- the case the review found
    // `publish()` could never complete before.
    let (pw, pn) = both_rpc(&h, "exchange.publish", json!({ "envelope": e })).await;
    assert_eq!(pw, pn);
    assert!(pw["result"]["intent_id"].is_string(), "{pw}");

    let (lw, ln) = both_rpc(&h, "exchange.publications", json!({})).await;
    assert_eq!(stripped(&lw), stripped(&ln));
    let pubs = lw["result"]["publications"].as_array().unwrap();
    assert_eq!(pubs.len(), 1);
    assert_eq!(pubs[0]["published_by"], h.owner_did);
}

#[tokio::test]
async fn scenario_115_a_replayed_older_envelope_is_refused_while_a_same_second_edit_is_not_parity()
{
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    ensure_synorg(&h).await;

    let (_id, gw1, _gn1) =
        set_and_get(&h, full_offering_params("hedge-trimming-115", "Version one")).await;
    let e1 = gw1["result"]["envelope"].as_str().unwrap().to_string();
    let (pw1, pn1) = publish_signed_offering(&h, &e1).await;
    assert_eq!(pw1, pn1);
    assert!(pw1["result"]["intent_id"].is_string(), "{pw1}");

    // A same-second edit: the parity harness pins the signing clock, so
    // this envelope's `issued_at_secs` ties `e1`'s exactly -- only a
    // correct `supersedes` chain (not the timestamp) tells the two
    // apart.
    let (_id2, gw2, _gn2) =
        set_and_get(&h, full_offering_params("hedge-trimming-115", "Version two")).await;
    let e2 = gw2["result"]["envelope"].as_str().unwrap().to_string();
    let (pw2, pn2) = publish_signed_offering(&h, &e2).await;
    assert_eq!(pw2, pn2);
    assert!(pw2["result"]["intent_id"].is_string(), "a same-second edit must be accepted: {pw2}");

    // Replaying the *first* envelope now must be refused: it neither
    // supersedes the currently-stored version (e2) nor postdates it.
    let (rw, rn) = publish_signed_offering(&h, &e1).await;
    assert_eq!(rw, rn);
    assert_eq!(rw["error"]["code"], -32602, "a replayed older envelope must be refused: {rw}");
}
#[tokio::test]
async fn scenario_117_directory_export_import_round_trip_reindexes_and_carries_the_bumped_schema_version_parity()
 {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    let (_id, gw, _gn) =
        set_and_get(&h, full_offering_params("hedge-trimming-117", "Hedge trimming")).await;
    let e = gw["result"]["envelope"].as_str().unwrap().to_string();
    publish_signed_offering(&h, &e).await;

    let (xw, xn) = both_rpc(&h, "exchange.export", json!({})).await;
    assert_eq!(stripped(&xw), stripped(&xn));
    for section in EXCHANGE_BUNDLE_SECTIONS {
        assert_eq!(
            xw["result"]["manifest"]["sections"][section]["schema_version"],
            exchange_schema_version(),
            "section '{section}' must carry the bumped schema version: {xw}"
        );
    }

    let (iw, in_) = both_rpc(&h, "exchange.import", json!({ "bundle": xw["result"] })).await;
    assert_eq!(iw, in_);
    assert!(iw["result"]["reindexed"].as_u64().unwrap() >= 1, "import must reindex: {iw}");

    // The imported state must still answer a search -- proving the
    // projection, not just the publication row, survived the round trip.
    let (sw, sn) =
        wire_invoke(&h, services::EXCHANGE, &env("exchange.search", json!({ "query": json!({}) })))
            .await;
    assert_eq!(stripped(&sw), stripped(&sn));
    assert_eq!(sw["result"]["results"].as_array().unwrap().len(), 1, "{sw}");
}

#[tokio::test]
async fn exchange_search_ignores_unknown_wire_fields_parity() {
    let h = harness().await;
    let (plain_w, plain_n) = wire_invoke_as(
        &h,
        services::EXCHANGE,
        &env("exchange.search", json!({ "query": {} })),
        AuthLevel::System,
    )
    .await;
    let (extra_w, extra_n) = wire_invoke_as(
        &h,
        services::EXCHANGE,
        &env("exchange.search", json!({ "query": {}, "hops": 1, "extra": 1 })),
        AuthLevel::System,
    )
    .await;
    assert_eq!(stripped(&plain_w), stripped(&plain_n));
    assert_eq!(stripped(&extra_w), stripped(&extra_n));
    assert_eq!(stripped(&extra_w), stripped(&plain_w));
}

#[tokio::test]
async fn old_directory_method_names_answer_method_not_found_locally_parity() {
    let h = harness().await;
    let old_name = "directory";
    for suffix in ["ping", "search", "browse"] {
        let method = format!("{old_name}.{suffix}");
        let (w, n) = h.local_invoke(services::EXCHANGE, &env(&method, json!({}))).await;
        assert_eq!(w, n, "{method}");
        assert_eq!(w["error"]["code"], -32601, "{method}: {w}");
    }
}
