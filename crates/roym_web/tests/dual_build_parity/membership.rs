use serde_json::json;
use syneroym_roym_core::services;

use super::{fixtures::*, helpers::*};

#[tokio::test]
async fn membership_changes_reads_only_from_a_local_caller_parity() {
    let h = harness().await;
    let settings = json!({
        "name": "Guild",
        "rules": "r",
        "area": [],
        "categories": ["plumbing"],
        "support_contact": "s@example.org",
        "dispute_path": "d",
    });
    let (sw, sn) =
        h.local_invoke(services::MEMBERSHIP, &env("membership.set-settings", settings)).await;
    assert!(sw["result"].is_object(), "wasm settings: {sw}");
    assert!(sn["result"].is_object(), "native settings: {sn}");

    let (ww, wn) = h
        .wire_invoke_as(
            services::MEMBERSHIP,
            &env("membership.changes", json!({ "since_secs": 0 })),
            caller(),
        )
        .await;
    assert_eq!(ww["error"]["code"], -32013, "wasm wire changes: {ww}");
    assert_eq!(wn["error"]["code"], -32013, "native wire changes: {wn}");

    let (lw, ln) = h
        .local_invoke(services::MEMBERSHIP, &env("membership.changes", json!({ "since_secs": 0 })))
        .await;
    assert!(lw["result"]["members"].is_array(), "wasm local changes: {lw}");
    assert!(ln["result"]["members"].is_array(), "native local changes: {ln}");

    let reader = owner_did();
    let (aw, an) = both_rpc(
        &h,
        "membership.add-reader",
        json!({ "address": reader, "label": "Reads the feed" }),
    )
    .await;
    assert_eq!(stripped(&aw), stripped(&an));
    assert_eq!(aw["result"]["address"], reader, "{aw}");
    let (rw, rn) = h
        .wire_invoke_as(
            services::MEMBERSHIP,
            &env("membership.changes", json!({ "since_secs": 0 })),
            caller(),
        )
        .await;
    assert_eq!(stripped(&rw), stripped(&rn));
    assert!(rw["result"]["members"].is_array(), "wasm reader changes: {rw}");
    assert!(rn["result"]["members"].is_array(), "native reader changes: {rn}");

    let (dw, dn) = both_rpc(&h, "membership.remove-reader", json!({ "address": reader })).await;
    assert_eq!(stripped(&dw), stripped(&dn));
    assert_eq!(dw["result"]["removed"], true, "{dw}");
    let (w2, n2) = h
        .wire_invoke_as(
            services::MEMBERSHIP,
            &env("membership.changes", json!({ "since_secs": 0 })),
            caller(),
        )
        .await;
    assert_eq!(w2["error"]["code"], -32013, "wasm removed reader: {w2}");
    assert_eq!(n2["error"]["code"], -32013, "native removed reader: {n2}");
}

#[tokio::test]
async fn scenario_77_member_add_list_remove_round_trip_parity() {
    let h = harness().await;
    set_membership_authority(&h).await;
    let (aw, an) =
        both_rpc(&h, "member.add", json!({ "did": "did:key:zM", "note": "trusted" })).await;
    assert_eq!(stripped(&aw), stripped(&an));
    let (lw, ln) = both_rpc(&h, "member.list", json!({})).await;
    assert_eq!(stripped(&lw), stripped(&ln));
    assert_eq!(lw["result"]["members"][0]["note"], "trusted");
    let (rw, rn) = both_rpc(&h, "member.remove", json!({ "did": "did:key:zM" })).await;
    assert_eq!(rw, rn);
    assert_eq!(rw["result"]["removed"], true);
}

#[tokio::test]
async fn scenario_78_member_list_over_the_wire_is_refused_parity() {
    let h = harness().await;
    let (w, n) = h.wire_invoke(services::MEMBERSHIP, &env("member.list", json!({}))).await;
    assert_eq!(w, n);
    assert_eq!(w["error"]["code"], -32013);
}
