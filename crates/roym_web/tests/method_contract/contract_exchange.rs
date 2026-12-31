//! Parameter error tests and contract checks for exchange methods.

use std::path::Path;

use serde_json::{Value, json};
use syneroym_roym_core::{method::check::assert_service_table_with_unrouted, services};
use syneroym_roym_exchange::api as exchange_api;

use super::{
    contract::post_rpc,
    fixtures::{
        both_rpc, enrol_signing, ensure_synorg, env, exchange_set_settings, full_offering_params,
        one_rpc, set_membership_authority, wire_invoke_with,
    },
    helpers::{HttpDriver, foreign_searcher_caller, harness, owner_did, stripped},
    trust_fixtures::{
        FIXTURE_CATEGORIES, WIRE_REACHABLE_EXCHANGE_VERBS, grant_owner_credential, stranger_did,
    },
};

#[tokio::test]
async fn exchange_parameter_errors() {
    let h = harness().await;

    // member.add with unknown key colour
    let (w, n) =
        post_rpc(&h, "member.add", Some(json!({ "did": stranger_did(), "colour": "blue" }))).await;
    assert_eq!(w, n);
    assert_eq!(w["error"]["code"], -32602);
    assert_eq!(w["error"]["data"]["field"], "colour");

    ensure_synorg(&h).await;
    let (add_w, _) = post_rpc(&h, "member.add", Some(json!({ "did": stranger_did() }))).await;
    assert!(add_w.get("result").is_some());

    // credential.issue with expires_at_secs: "soon"
    let (w, n) = post_rpc(
        &h,
        "credential.issue",
        Some(json!({
            "member_did": stranger_did(),
            "categories": FIXTURE_CATEGORIES,
            "expires_at_secs": "soon",
        })),
    )
    .await;
    assert_eq!(w, n);
    assert_eq!(w["error"]["code"], -32602);
    assert_eq!(w["error"]["data"]["field"], "expires_at_secs");

    // member.suspend with until_secs: -1
    let (w, n) = post_rpc(
        &h,
        "member.suspend",
        Some(json!({
            "member_did": stranger_did(),
            "until_secs": -1,
        })),
    )
    .await;
    assert_eq!(w, n);
    assert_eq!(w["error"]["code"], -32602);
    assert_eq!(w["error"]["data"]["field"], "until_secs");

    // exchange.set-settings: unknown top-level key rejected, unknown key inside
    // publication_limits accepted
    let valid_settings = json!({
        "name": "Guild",
        "rules": "r",
        "area": [],
        "categories": FIXTURE_CATEGORIES,
        "support_contact": "s@example.org",
        "dispute_path": "d",
        "retention_secs": 2_592_000,
        "publication_limits": { "window_secs": 86400, "max_per_window": 20 }
    });
    let mut bad_settings = valid_settings.clone();
    bad_settings["unknown_top"] = json!("bad");
    let policy = super::fixtures::members_policy(&h).await;
    bad_settings["policy"] = policy.clone();
    let (w, n) = post_rpc(&h, "exchange.set-settings", Some(bad_settings)).await;
    assert_eq!(w, n);
    assert_eq!(w["error"]["code"], -32602);
    assert_eq!(w["error"]["data"]["field"], "unknown_top");

    let mut nested_unknown = valid_settings.clone();
    nested_unknown["publication_limits"]["unknown_nested"] = json!("accepted");
    nested_unknown["policy"] = policy;
    let (w, n) = post_rpc(&h, "exchange.set-settings", Some(nested_unknown)).await;
    assert_eq!(w, n);
    assert!(w.get("error").is_none(), "nested unknown key should be accepted: {w}");
    assert!(w.get("result").is_some());

    // exchange.find with an invalid page.size in query
    let (aw, an) =
        post_rpc(&h, "exchange.add-source", Some(json!({ "did": "did:key:hTrustValid" }))).await;
    assert_eq!(stripped(&aw), stripped(&an));
    assert!(aw["result"]["source"]["last_ok_secs"].is_number());
    assert!(an["result"]["source"]["last_ok_secs"].is_number());

    let mut find_errors = Vec::new();
    for wasm in [true, false] {
        let err = one_rpc(
            &h,
            wasm,
            "exchange.find",
            json!({
                "query": { "page": { "size": 0 } }
            }),
        )
        .await;
        find_errors.push(err);
    }
    assert_eq!(find_errors[0], find_errors[1]);
    let w = &find_errors[0];
    assert_eq!(w["error"]["code"], -32602);
    assert_eq!(w["error"]["data"]["code"], "browse-query");
    assert_eq!(w["error"]["data"]["field"], "page.size");
}

#[tokio::test]
async fn exchange_wire_unknown_fields_and_parameters() {
    let h = harness().await;
    // An answer holds the time of each build's own call, so a successful one
    // is compared without its clock values.

    // exchange.search over wire ignores unknown input fields.
    let (w, n) = h
        .wire_invoke(
            services::EXCHANGE,
            &env("exchange.search", json!({ "query": json!({ "text": "hedge", "zz": 1 }) })),
        )
        .await;
    assert_eq!(stripped(&w), stripped(&n));
    assert!(w.get("error").is_none(), "wire browse with extra field should succeed: {w}");
    assert!(w.get("result").is_some());

    // exchange.search over wire refuses a query with an invalid field value.
    let (w, n) = h
        .wire_invoke(
            services::EXCHANGE,
            &env("exchange.search", json!({ "query": json!({ "page": { "size": 0 } }) })),
        )
        .await;
    assert_eq!(w, n);
    assert_eq!(w["error"]["code"], -32602);
    assert_eq!(w["error"]["data"]["field"], "page.size");

    // membership.status over wire with member_did and "zz": 1
    let (w, n) = h
        .wire_invoke(
            services::MEMBERSHIP,
            &env("membership.status", json!({ "member_did": owner_did(), "zz": 1 })),
        )
        .await;
    assert_eq!(stripped(&w), stripped(&n));
    assert!(w.get("error").is_none(), "wire standing with extra field should succeed: {w}");
    assert!(w.get("result").is_some());

    // exchange.info over wire with "zz": 1
    let (w, n) = h.wire_invoke(services::EXCHANGE, &env("exchange.info", json!({ "zz": 1 }))).await;
    assert_eq!(stripped(&w), stripped(&n));
    assert!(w.get("error").is_none(), "wire info with extra field should succeed: {w}");
    assert!(w.get("result").is_some());

    // exchange.publish over wire with valid envelope and "zz": 1
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    let (lw, _) = post_rpc(
        &h,
        "intent.set",
        Some(full_offering_params("wire-publish-extra-key", "Extra key offering")),
    )
    .await;
    let intent_id = lw["result"]["intent_id"].as_str().unwrap();
    let (gw, _) = post_rpc(&h, "intent.get", Some(json!({ "intent_id": intent_id }))).await;
    let envelope = gw["result"]["envelope"].as_str().unwrap();

    let (w, n) = h
        .wire_invoke(
            services::EXCHANGE,
            &env("exchange.publish", json!({ "envelope": envelope, "zz": 1 })),
        )
        .await;
    assert_eq!(stripped(&w), stripped(&n));
    assert!(w.get("error").is_none(), "wire publish with extra field should succeed: {w}");
    assert_eq!(w["result"]["intent_id"], intent_id);
    assert!(w["result"]["record_id"].is_string());
}

#[tokio::test]
async fn whoami_rpc_rejects_unknown_fields() {
    let h = harness().await;
    let req =
        json!({ "jsonrpc": "2.0", "id": 42, "method": "session.whoami", "params": { "zz": 1 } })
            .to_string()
            .into_bytes();
    let r_w = h.wasm_http.post("/rpc", req.clone(), Some(h.caller())).await;
    let r_n = h.native_http.post("/rpc", req, Some(h.caller())).await;
    let w: Value = serde_json::from_slice(&r_w.body).unwrap();
    let n: Value = serde_json::from_slice(&r_n.body).unwrap();
    assert_eq!(w, n);
    assert_eq!(w["id"], 42);
    assert_eq!(w["error"]["code"], -32602);
    assert_eq!(w["error"]["data"]["field"], "zz");
}

#[tokio::test]
async fn a_wire_publish_is_recorded_under_the_verified_caller() {
    let h = harness().await;

    // Set limit to 1 per window
    set_membership_authority(&h).await;
    let (w, n) = exchange_set_settings(
        &h,
        json!({
            "name": "RateLimitedGuild",
            "rules": "r",
            "area": [],
            "categories": FIXTURE_CATEGORIES,
            "support_contact": "s@example.org",
            "dispute_path": "d",
            "retention_secs": 2_592_000,
            "publication_limits": { "window_secs": 86400, "max_per_window": 1 }
        }),
    )
    .await;
    assert_eq!(w, n);
    assert!(w.get("result").is_some());
    grant_owner_credential(&h).await;

    enrol_signing(&h, "catalog").await;
    let (l1, _) = post_rpc(
        &h,
        "intent.set",
        Some(full_offering_params("wire-caller-l1", "Caller offering 1")),
    )
    .await;
    let (g1, _) =
        post_rpc(&h, "intent.get", Some(json!({ "intent_id": l1["result"]["intent_id"] }))).await;
    let env1 = g1["result"]["envelope"].as_str().unwrap();

    // Wire publish with foreign_searcher_caller()
    let caller = foreign_searcher_caller();
    let (pw1, pn1) = wire_invoke_with(
        &h,
        services::EXCHANGE,
        &env("exchange.publish", json!({ "envelope": env1 })),
        caller.clone(),
    )
    .await;
    assert_eq!(pw1, pn1);
    assert!(pw1.get("result").is_some(), "first publish by foreign searcher should succeed: {pw1}");

    // Local exchange.publications: published_by is did:key:zForeignSearcher
    let (pubs_w, _) = post_rpc(&h, "exchange.publications", None).await;
    let rows = pubs_w["result"]["publications"].as_array().unwrap();
    let row =
        rows.iter().find(|r| r["intent_id"] == l1["result"]["intent_id"]).expect("row present");
    assert_eq!(row["published_by"], "did:key:zForeignSearcher");

    // Second wire publish by the same caller is refused with data.admission ==
    // "rate-limited"
    let (l2, _) = post_rpc(
        &h,
        "intent.set",
        Some(full_offering_params("wire-caller-l2", "Caller offering 2")),
    )
    .await;
    let (g2, _) =
        post_rpc(&h, "intent.get", Some(json!({ "intent_id": l2["result"]["intent_id"] }))).await;
    let env2 = g2["result"]["envelope"].as_str().unwrap();

    let (pw2, pn2) = wire_invoke_with(
        &h,
        services::EXCHANGE,
        &env("exchange.publish", json!({ "envelope": env2 })),
        caller,
    )
    .await;
    // Each build counts the time to wait on its own clock.
    assert_eq!(stripped(&pw2), stripped(&pn2));
    assert_eq!(pw2["error"]["data"]["admission"], "rate-limited");

    // Local publish by the owner after that is accepted: limit is keyed on
    // caller, not owner
    let (pw3, pn3) = post_rpc(&h, "exchange.publish", Some(json!({ "envelope": env2 }))).await;
    assert_eq!(pw3, pn3);
    assert!(pw3.get("result").is_some(), "local publish by owner should succeed: {pw3}");
}

#[tokio::test]
async fn exchange_policy_requires_mode_and_ignores_unknown_info_policy_fields() {
    let h = harness().await;
    let valid_settings = json!({
        "name": "Guild",
        "rules": "r",
        "area": [],
        "categories": FIXTURE_CATEGORIES,
        "support_contact": "s@example.org",
        "dispute_path": "d",
        "retention_secs": 2_592_000,
        "publication_limits": { "window_secs": 86400, "max_per_window": 20 },
        "policy": { "authorities": [] }
    });
    let (w, n) = post_rpc(&h, "exchange.set-settings", Some(valid_settings)).await;
    assert_eq!(w, n);
    assert_eq!(w["error"]["code"], -32602, "{w}");
    assert!(w["error"]["message"].as_str().unwrap().contains("mode"), "{w}");

    let (probe_w, probe_n) =
        both_rpc(&h, "exchange.probe-info", json!({ "did": "did:key:hNewer" })).await;
    assert_eq!(stripped(&probe_w), stripped(&probe_n));
    assert_eq!(probe_w["result"]["policy"]["mode"], "members", "{probe_w}");
    assert!(probe_w["result"]["policy"].get("future_policy_field").is_none(), "{probe_w}");
    assert!(
        probe_w["result"]["policy"]["authorities"][0].get("future_authority_field").is_none(),
        "{probe_w}"
    );
}

#[test]
fn every_exchange_method_has_typed_input_and_output() {
    let table = exchange_api::method_table();
    assert_eq!(table.len(), 58);
    let wire: Vec<&str> = exchange_api::WIRE_REACHABLE.iter().map(|(n, _)| *n).collect();
    let mut sorted_wire = wire.clone();
    sorted_wire.sort();
    let mut expected_wire = WIRE_REACHABLE_EXCHANGE_VERBS.to_vec();
    expected_wire.sort();
    assert_eq!(sorted_wire, expected_wire);
    assert_service_table_with_unrouted(
        services::EXCHANGE,
        &table,
        &wire,
        &[
            "exchange.drive",
            "exchange.forward-want",
            "exchange.forwarded-match",
            // Calls from another node, which the Hub does not send.
            "exchange.counterparty-sets",
            "exchange.opinion-state",
            "exchange.publish-evidence",
            "exchange.report-final",
            "exchange.respond",
            "exchange.withdraw",
            "exchange.write-opinion",
            // `transaction` sends these, after a person action of its own.
            "exchange.send-reputation",
            "exchange.watch-deals",
        ],
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../roym_exchange/src"),
    );
}

#[tokio::test]
async fn exchange_find_for_want_unknown_parity_on_both_builds() {
    let h = harness().await;
    let (aw, an) =
        both_rpc(&h, "exchange.find-for-want", json!({ "intent_id": "int_missing" })).await;
    assert_eq!(stripped(&aw), stripped(&an));
    assert_eq!(aw["error"]["code"], -32602);
    assert_eq!(aw["error"]["data"]["code"], "want-unknown");
    assert_eq!(an["error"]["data"]["code"], "want-unknown");
}
