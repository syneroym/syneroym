//! Verification of method contracts, dispatch completeness, off-node refusal,
//! and error parameter validation.

use std::path::Path;

use serde_json::{Value, json};
use syneroym_roym_catalog::api as catalog_api;
use syneroym_roym_conversation::api as conversation_api;
use syneroym_roym_core::{
    admit::WireRule,
    method::check::{assert_service_table, assert_service_table_with_unrouted},
    router, services,
};
use syneroym_roym_directory::api as directory_api;
use syneroym_roym_membership::api as membership_api;
use syneroym_roym_obligation::api as obligation_api;
use syneroym_roym_profile::api as profile_api;
use syneroym_roym_scheduling::api as scheduling_api;
use syneroym_roym_transaction::api as transaction_api;
use syneroym_roym_web::api as web_api;

use super::{
    fixtures::{enrol_signing, env, open_conv, peer_did},
    helpers::{Harness, HttpDriver, anon_wire_caller, caller, harness},
    trust_fixtures,
};

#[test]
fn every_profile_method_has_typed_input_and_output() {
    let table = profile_api::method_table();
    assert_eq!(table.len(), 25);
    assert_service_table(
        services::PROFILE,
        &table,
        &[],
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../roym_profile/src"),
    );
}

#[test]
fn every_conversation_method_has_typed_input_and_output() {
    let table = conversation_api::method_table();
    assert_eq!(table.len(), 30);
    assert_service_table(
        services::CONVERSATION,
        &table,
        &[],
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../roym_conversation/src"),
    );
}

#[test]
fn every_catalog_method_has_typed_input_and_output() {
    let table = catalog_api::method_table();
    assert_eq!(table.len(), 23);
    // `shop.image`, `shop.resolve` and `shop.browse` are read by another
    // node, never by the Hub, so they have no route row. Every other method
    // is the owner's own.
    let wire: Vec<&str> = catalog_api::WIRE_REACHABLE.iter().map(|(n, _)| *n).collect();
    assert_service_table_with_unrouted(
        services::CATALOG,
        &table,
        &wire,
        &wire,
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../roym_catalog/src"),
    );
}

#[test]
fn every_obligation_method_has_typed_input_and_output() {
    let table = obligation_api::method_table();
    assert_eq!(table.len(), 38);
    let wire: Vec<&str> = obligation_api::WIRE_REACHABLE.iter().map(|(n, _)| *n).collect();
    // Only `transaction` and the wake call the local methods, and the five
    // wire methods are reached over the wire, not from the Hub, so no route
    // row carries any of them: `issue` signs a binding EEP with no person
    // action.
    assert_service_table_with_unrouted(
        services::OBLIGATION,
        &table,
        &wire,
        &[
            "obligation.issue",
            "obligation.receive",
            "obligation.can-issue",
            "obligation.claim",
            "obligation.claim-confirm",
            "obligation.claim-release",
            "obligation.held-check",
            "obligation.resolve-return",
            "obligation.drive",
            "obligation.statement-part",
            "obligation.demand",
            "obligation.split",
            "obligation.acknowledge",
            "obligation.holdings",
            "obligation.deliver",
            "demand.answered",
        ],
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../roym_obligation/src"),
    );
}

#[test]
fn every_scheduling_method_has_typed_input_and_output() {
    let table = scheduling_api::method_table();
    assert_eq!(table.len(), 13);
    // Only `transaction` calls the reservation hooks, as a sibling.
    assert_service_table_with_unrouted(
        services::SCHEDULING,
        &table,
        &[],
        &[
            "reservation.prepare",
            "reservation.reserve",
            "reservation.confirm",
            "reservation.release",
        ],
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../roym_scheduling/src"),
    );
}

#[test]
fn every_transaction_method_has_typed_input_and_output() {
    let table = transaction_api::method_table();
    assert_eq!(table.len(), 55);
    assert_service_table(
        services::TRANSACTION,
        &table,
        &[],
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../roym_transaction/src"),
    );
}

#[test]
fn every_directory_method_has_typed_input_and_output() {
    let table = directory_api::method_table();
    assert_eq!(table.len(), 34);
    let wire: Vec<&str> = directory_api::WIRE_REACHABLE.iter().map(|(n, _)| *n).collect();
    let mut sorted_wire = wire.clone();
    sorted_wire.sort();
    let mut expected_wire = trust_fixtures::WIRE_REACHABLE_DIRECTORY_VERBS.to_vec();
    expected_wire.sort();
    assert_eq!(sorted_wire, expected_wire);
    assert_service_table(
        services::DIRECTORY,
        &table,
        &wire,
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../roym_directory/src"),
    );
}

#[test]
fn every_membership_method_has_typed_input_and_output() {
    let table = membership_api::method_table();
    assert_eq!(table.len(), 20);
    let wire: Vec<&str> = membership_api::WIRE_REACHABLE.iter().map(|(n, _)| *n).collect();
    let mut sorted_wire = wire.clone();
    sorted_wire.sort();
    assert_eq!(sorted_wire, ["membership.changes", "membership.info", "membership.status"]);
    assert_service_table_with_unrouted(
        services::MEMBERSHIP,
        &table,
        &wire,
        &["membership.changes"],
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../roym_membership/src"),
    );
}

#[test]
fn agreement_accept_viewed_fields_contract() {
    let table = transaction_api::method_table();
    let probe = |method: &str, params: Value| {
        let row = table.iter().find(|row| row.name == method).unwrap();
        (row.probe)(&params)
    };
    let quote = json!({ "quote_record_id": "rec_x" });

    assert!(probe("agreement.accept", quote.clone()).is_ok());
    let both = json!({ "quote_record_id": "rec_x", "viewed_lang": "hi", "viewed_via_mt": true });
    assert!(probe("agreement.accept", both.clone()).is_ok());
    let unknown = probe("agreement.accept", json!({ "quote_record_id": "rec_x", "other": 1 }));
    assert_eq!(unknown.unwrap_err().field.as_deref(), Some("other"));

    // `agreement.get` shares no input with `accept`: it did not change.
    assert!(probe("agreement.get", quote).is_ok());
    let refused = probe("agreement.get", both).unwrap_err();
    assert!(refused.message.contains("unknown field"), "{refused:?}");
}

#[test]
fn web_answers_three_typed_methods_of_its_own() {
    let table = web_api::method_table();
    let names: Vec<&str> = table.iter().map(|row| row.name.as_str()).collect();
    assert_eq!(names, ["session.whoami", "translation.targets", "translation.translate"]);
    for row in &table {
        assert!(router::route(&row.name).is_none(), "{} is not routed to a sibling", row.name);
        assert!(!row.input.contains("serde_json::value::Value"));
        assert!(!row.output.contains("serde_json::value::Value"));
        let probe_res = (row.probe)(&json!({ "__probe__": 1 }));
        assert!(
            probe_res.as_ref().err().map(|e| e.message.contains("unknown field")).unwrap_or(false),
            "{}: probe should refuse unknown fields: {probe_res:?}",
            row.name
        );
    }
    // Web is not checked with assert_service_table: its methods are answered
    // directly rather than routed to a sibling, and its forwarder inspects
    // req.method.
}

#[tokio::test]
async fn every_listed_method_is_dispatched() {
    let h = harness().await;

    let tables = [
        (services::PROFILE, profile_api::method_table()),
        (services::CONVERSATION, conversation_api::method_table()),
        (services::CATALOG, catalog_api::method_table()),
        (services::TRANSACTION, transaction_api::method_table()),
        (services::SCHEDULING, scheduling_api::method_table()),
        (services::DIRECTORY, directory_api::method_table()),
        (services::OBLIGATION, obligation_api::method_table()),
        (services::MEMBERSHIP, membership_api::method_table()),
    ];
    for (service, table) in tables {
        for row in table {
            let (wasm_res, native_res) = h.local_invoke(service, &env(&row.name, json!({}))).await;
            assert_ne!(
                wasm_res.get("error").and_then(|e| e.get("code")).and_then(Value::as_i64),
                Some(-32601),
                "{} method {} wasm must not be method-not-found",
                service.name,
                row.name
            );
            assert_ne!(
                native_res.get("error").and_then(|e| e.get("code")).and_then(Value::as_i64),
                Some(-32601),
                "{} method {} native must not be method-not-found",
                service.name,
                row.name
            );
        }
    }

    let (wasm_bad, native_bad) = h
        .local_invoke(services::CONVERSATION, &env("conversation.no-such-method", json!({})))
        .await;
    assert_eq!(wasm_bad["error"]["code"], -32601);
    assert_eq!(native_bad["error"]["code"], -32601);
}

#[tokio::test]
async fn every_method_answers_off_the_node_as_its_wire_rule_says() {
    let h = harness().await;

    // A service with no admit table refuses every method off the node.
    let tables = [
        (services::PROFILE, profile_api::method_table()),
        (services::CONVERSATION, conversation_api::method_table()),
        (services::TRANSACTION, transaction_api::method_table()),
    ];
    for (service, table) in tables {
        for row in table {
            let (wasm_res, native_res) =
                h.wire_invoke(service, &env(&row.name, json!({ "zz": 1 }))).await;
            assert_eq!(
                wasm_res["error"]["code"], -32013,
                "{} method {} wasm must refuse off-node with -32013, got {wasm_res}",
                service.name, row.name
            );
            assert_eq!(
                native_res["error"]["code"], -32013,
                "{} method {} native must refuse off-node with -32013, got {native_res}",
                service.name, row.name
            );
        }
    }

    // A service with an admit table answers each table method for a verified
    // and for an anonymous caller, and refuses every other method.
    let admitted = [
        (services::DIRECTORY, directory_api::method_table(), directory_api::WIRE_REACHABLE),
        (services::CATALOG, catalog_api::method_table(), catalog_api::WIRE_REACHABLE),
        (services::OBLIGATION, obligation_api::method_table(), obligation_api::WIRE_REACHABLE),
        (services::MEMBERSHIP, membership_api::method_table(), membership_api::WIRE_REACHABLE),
    ];
    for (service, table, wire) in admitted {
        for row in &table {
            let rule = wire.iter().find(|(name, _)| *name == row.name).map(|(_, rule)| *rule);
            for (label, caller) in [("verified", caller()), ("anonymous", anon_wire_caller())] {
                let (wasm_res, native_res) = h
                    .wire_invoke_as(service, &env(&row.name, json!({ "zz": 1 })), caller.clone())
                    .await;
                let internal_only =
                    service.name == "membership" && row.name == "membership.changes";
                let refused = matches!(
                    (rule, label),
                    (None, _) | (Some(WireRule::VerifiedOnly), "anonymous")
                ) || internal_only;
                for (build, res) in [("wasm", &wasm_res), ("native", &native_res)] {
                    if refused {
                        // A wire method answers its refusal as a callee error, so
                        // the refusal code is inside the wrapped JSON-RPC error.
                        let code = res["error"]["code"].as_i64();
                        let inner = res["error"]["message"]
                            .as_str()
                            .and_then(|m| {
                                let rest = m
                                    .strip_prefix("component returned error: ")
                                    .or_else(|| m.strip_prefix("Internal error: "))?;
                                let text = serde_json::from_str::<String>(rest)
                                    .unwrap_or_else(|_| rest.to_string());
                                serde_json::from_str::<Value>(&text).ok()
                            })
                            .and_then(|v| v["error"]["code"].as_i64());
                        assert!(
                            code == Some(-32013) || inner == Some(-32013),
                            "{} method {} {build} must refuse a {label} caller with -32013, got \
                             {res}",
                            service.name,
                            row.name
                        );
                    } else {
                        assert_ne!(
                            res["error"]["code"], -32013,
                            "{} method {} {build} must not refuse a {label} caller with -32013: \
                             {res}",
                            service.name, row.name
                        );
                        if let Some(err) = res.get("error") {
                            assert_ne!(
                                err["data"]["field"], "zz",
                                "{} method {} {build} error data.field must not be zz: {res}",
                                service.name, row.name
                            );
                        }
                    }
                }
            }
        }
    }
}

pub(super) async fn post_rpc(h: &Harness, method: &str, params: Option<Value>) -> (Value, Value) {
    let body = match params {
        Some(p) => json!({ "method": method, "params": p }).to_string().into_bytes(),
        None => json!({ "method": method }).to_string().into_bytes(),
    };
    let wasm_post = h.wasm_http.post("/rpc", body.clone(), Some(h.caller())).await;
    let native_post = h.native_http.post("/rpc", body, Some(h.caller())).await;
    let wasm_res: Value = serde_json::from_slice(&wasm_post.body).expect("parse wasm rpc response");
    let native_res: Value =
        serde_json::from_slice(&native_post.body).expect("parse native rpc response");
    assert_eq!(wasm_res, native_res, "parity between wasm and native for {method}");
    (wasm_res, native_res)
}

#[tokio::test]
async fn invalid_field_types_and_unknown_fields_are_rejected() {
    let h = harness().await;

    let (w, _) = post_rpc(
        &h,
        "contacts.upsert",
        Some(json!({
            "person_did": "did:key:zContact",
            "conversation_address": "addr1",
            "favourite": "yes",
        })),
    )
    .await;
    assert_eq!(w["error"]["code"], -32602);
    assert_eq!(w["error"]["data"]["field"], "favourite");
    assert!(w["error"]["message"].as_str().unwrap().contains("invalid type"));

    let (w, _) = post_rpc(
        &h,
        "contacts.upsert",
        Some(json!({
            "person_did": "did:key:zContact",
            "conversation_address": "addr1",
            "nick": "friend",
        })),
    )
    .await;
    assert_eq!(w["error"]["code"], -32602);
    assert_eq!(w["error"]["data"]["field"], "nick");

    let (w, _) = post_rpc(
        &h,
        "contacts.upsert",
        Some(json!({
            "person_did": "did:key:zContact",
            "conversation_address": "addr1",
            "profile_envelope": { "issuer": "did:key:zContact" },
        })),
    )
    .await;
    assert_eq!(w["error"]["code"], -32602);
    assert_eq!(w["error"]["data"]["field"], "profile_envelope");

    let (w, _) = post_rpc(
        &h,
        "conversation.send",
        Some(json!({
            "conversation": "c1",
            "body": 5,
        })),
    )
    .await;
    assert_eq!(w["error"]["code"], -32602);
    assert_eq!(w["error"]["data"]["field"], "body");

    let (w, _) = post_rpc(
        &h,
        "conversation.send",
        Some(json!({
            "conversation": "c1",
            "body": "hello",
            "colour": "blue",
        })),
    )
    .await;
    assert_eq!(w["error"]["code"], -32602);
    assert_eq!(w["error"]["data"]["field"], "colour");
}

#[tokio::test]
async fn contacts_list_text_parameter_contract() {
    let h = harness().await;

    let (w, _) = post_rpc(
        &h,
        "contacts.list",
        Some(json!({
            "text": "alice",
        })),
    )
    .await;
    assert!(w.get("error").is_none(), "unexpected error: {w}");
    assert!(w["result"].is_array());

    let (w_type, _) = post_rpc(
        &h,
        "contacts.list",
        Some(json!({
            "text": 5,
        })),
    )
    .await;
    assert_eq!(w_type["error"]["code"], -32602);
    assert_eq!(w_type["error"]["data"]["field"], "text");

    let (w_unk, _) = post_rpc(
        &h,
        "contacts.list",
        Some(json!({
            "unknown_filter": "foo",
        })),
    )
    .await;
    assert_eq!(w_unk["error"]["code"], -32602);
    assert_eq!(w_unk["error"]["data"]["field"], "unknown_filter");
}

#[tokio::test]
async fn conversation_send_languages_contract() {
    let h = harness().await;
    let (open_w, _) =
        post_rpc(&h, "conversation.open", Some(json!({ "address": "did:key:zLangPeer" }))).await;
    let conv_id = open_w["result"]["conversation_id"].as_str().unwrap();

    let (w, _) = post_rpc(
        &h,
        "conversation.send",
        Some(json!({
            "conversation": conv_id,
            "body": "hello",
            "languages": ["hi_IN"],
        })),
    )
    .await;
    assert_eq!(w["error"]["code"], -32602);
    assert_eq!(w["error"]["data"]["field"], "languages[0]");

    let (w, _) = post_rpc(
        &h,
        "conversation.send",
        Some(json!({
            "conversation": conv_id,
            "body": "hello",
            "languages": ["hi", "hi"],
        })),
    )
    .await;
    assert_eq!(w["error"]["code"], -32602);
    assert_eq!(w["error"]["data"]["field"], "languages");

    let (w, _) = post_rpc(
        &h,
        "conversation.send",
        Some(json!({
            "conversation": conv_id,
            "body": "hello",
            "languages": ["en", "hi", "ta", "te"],
        })),
    )
    .await;
    assert_eq!(w["error"]["code"], -32602);
    assert_eq!(w["error"]["data"]["field"], "languages");

    let res_w = post_one(
        &h.wasm_http,
        &h,
        "conversation.send",
        Some(json!({
            "conversation": conv_id,
            "body": "hello",
            "languages": [],
        })),
    )
    .await;
    assert!(res_w["result"]["message_id"].is_string());

    let res_n = post_one(
        &h.native_http,
        &h,
        "conversation.send",
        Some(json!({
            "conversation": conv_id,
            "body": "hello",
            "languages": [],
        })),
    )
    .await;
    assert!(res_n["result"]["message_id"].is_string());

    let res_w2 = post_one(
        &h.wasm_http,
        &h,
        "conversation.send",
        Some(json!({
            "conversation": conv_id,
            "body": "hello without lang",
        })),
    )
    .await;
    assert!(res_w2["result"]["message_id"].is_string());

    let res_n2 = post_one(
        &h.native_http,
        &h,
        "conversation.send",
        Some(json!({
            "conversation": conv_id,
            "body": "hello without lang",
        })),
    )
    .await;
    assert!(res_n2["result"]["message_id"].is_string());
}

async fn post_one<D: HttpDriver>(
    driver: &D,
    h: &Harness,
    method: &str,
    params: Option<Value>,
) -> Value {
    let body = match params {
        Some(p) => json!({ "method": method, "params": p }).to_string().into_bytes(),
        None => json!({ "method": method }).to_string().into_bytes(),
    };
    let post = driver.post("/rpc", body, Some(h.caller())).await;
    serde_json::from_slice(&post.body).expect("parse rpc response")
}

async fn assert_group_info_driver<D: HttpDriver>(driver: &D, h: &Harness) {
    let created = post_one(driver, h, "group.create", Some(json!({}))).await;
    let gid = created["result"]["conversation_id"].as_str().unwrap().to_string();

    let g_info1 = post_one(driver, h, "group.info", Some(json!({ "group": &gid }))).await;
    assert!(g_info1.get("result").is_some());
    assert_eq!(g_info1["result"]["conversation_id"], gid);

    let g_info2 = post_one(driver, h, "group.info", Some(json!({ "conversation": &gid }))).await;
    assert!(g_info2.get("result").is_some());
    assert_eq!(g_info2["result"]["conversation_id"], gid);
}

#[tokio::test]
async fn group_reference_accepts_either_alias_and_rejects_both() {
    let h = harness().await;

    // Both keys at once fails during parameter parse before any group lookup,
    // yielding exact identical error on wasm and native.
    let (dup_res, _) =
        post_rpc(&h, "group.info", Some(json!({ "group": "g1", "conversation": "g1" }))).await;
    assert_eq!(dup_res["error"]["code"], -32602);
    assert_eq!(dup_res["error"]["data"]["field"], "conversation");

    // Test that group.info accepts {"group": id} and {"conversation": id} on both
    // wasm and native
    assert_group_info_driver(&h.wasm_http, &h).await;
    assert_group_info_driver(&h.native_http, &h).await;
}

#[tokio::test]
async fn absent_params_is_accepted_for_no_params_method() {
    let h = harness().await;
    let (ping_res, _) = post_rpc(&h, "profile.ping", None).await;
    assert_eq!(ping_res["result"]["service"], "profile");
}

#[tokio::test]
async fn invalid_field_types_and_unknown_fields_in_catalog_and_transaction_are_rejected() {
    let h = harness().await;

    // intent.get with intent_id: 5
    let (w, _) = post_rpc(&h, "intent.get", Some(json!({ "intent_id": 5 }))).await;
    assert_eq!(w["error"]["code"], -32602);
    assert_eq!(w["error"]["data"]["field"], "intent_id");
    assert!(w["error"]["message"].as_str().unwrap().contains("invalid type"));

    // availability.set with a slot having capacity: "two"
    let (w, _) = post_rpc(
        &h,
        "availability.set",
        Some(json!({
            "intent_id": "int_test",
            "slots": [{
                "start_secs": 100,
                "end_secs": 200,
                "capacity": "two",
            }],
        })),
    )
    .await;
    assert_eq!(w["error"]["code"], -32602);
    assert_eq!(w["error"]["data"]["field"], "slots[0].capacity");

    // availability.set with unknown slot key colour
    let (w, _) = post_rpc(
        &h,
        "availability.set",
        Some(json!({
            "intent_id": "int_test",
            "slots": [{
                "start_secs": 100,
                "end_secs": 200,
                "capacity": 1,
                "colour": "blue",
            }],
        })),
    )
    .await;
    assert_eq!(w["error"]["code"], -32602);
    assert_eq!(w["error"]["data"]["field"], "slots[0].colour");

    // intent.verify with envelope as an object
    let (w, _) =
        post_rpc(&h, "intent.verify", Some(json!({ "envelope": { "issuer": "x" } }))).await;
    assert_eq!(w["error"]["code"], -32602);
    assert_eq!(w["error"]["data"]["field"], "envelope");

    // enquiry.list with unknown key agreement
    let (w, _) = post_rpc(&h, "enquiry.list", Some(json!({ "agreement": "agr1" }))).await;
    assert_eq!(w["error"]["code"], -32602);
    assert_eq!(w["error"]["data"]["field"], "agreement");

    // agreement.list with unknown key agreement
    let (w, _) = post_rpc(&h, "agreement.list", Some(json!({ "agreement": "agr1" }))).await;
    assert_eq!(w["error"]["code"], -32602);
    assert_eq!(w["error"]["data"]["field"], "agreement");

    // quote.set with terms.quote_expires_at_secs
    let mut q_params = super::fixtures::valid_quote_params("c1", "rec_req");
    q_params["terms"]["quote_expires_at_secs"] = json!(12345);
    let (w, _) = post_rpc(&h, "quote.set", Some(q_params)).await;
    assert_eq!(w["error"]["code"], -32602);
    assert_eq!(w["error"]["data"]["field"], "terms.quote_expires_at_secs");

    // agreement.cancel with bad reason
    let (w, _) = post_rpc(
        &h,
        "agreement.cancel",
        Some(json!({ "agreement": "agr1", "reason": "nonsense" })),
    )
    .await;
    assert_eq!(w["error"]["code"], -32602);
    assert_eq!(w["error"]["data"]["field"], "reason");

    // enquiry.list with params absent works
    let (w, _) = post_rpc(&h, "enquiry.list", None).await;
    assert!(w.get("error").is_none(), "enquiry.list with no params must succeed: {w}");
    assert!(w.get("result").is_some());

    // enquiry.set with malformed tagged area block
    let (w, _) = post_rpc(
        &h,
        "enquiry.set",
        Some(json!({
            "conversation": "c1",
            "description": {
                "lang": "en",
                "text": "Need help"
            },
            "data_use_notice": "standard",
            "area": {
                "kind": "circle",
                "lat_e6": 0,
                "lon_e6": 0,
                "radius_m": "x",
            },
        })),
    )
    .await;
    assert_eq!(w["error"]["code"], -32602);
    assert_eq!(w["error"]["data"]["field"], "area");
    assert_eq!(
        w["error"]["message"].as_str().unwrap(),
        "invalid params: area: invalid type: string \"x\", expected u64"
    );
}

#[tokio::test]
async fn invalid_language_tags_in_record_set_methods_are_rejected() {
    let h = harness().await;

    // profile.set with locale
    let (w, _) = post_rpc(
        &h,
        "profile.set",
        Some(json!({
            "display_name": "Alice",
            "lang": "en",
            "locale": "en",
        })),
    )
    .await;
    assert_eq!(w["error"]["code"], -32602);
    assert_eq!(w["error"]["data"]["field"], "locale");

    // intent.set with no lang
    let (w, _) = post_rpc(
        &h,
        "intent.set",
        Some(json!({
            "title": "Hedge trimming",
        })),
    )
    .await;
    assert_eq!(w["error"]["code"], -32602);
    assert_eq!(w["error"]["data"]["field"], "lang");

    // intent.set with malformed lang: hi_IN
    let (w, _) = post_rpc(
        &h,
        "intent.set",
        Some(json!({
            "title": "Hedge trimming",
            "lang": "hi_IN",
        })),
    )
    .await;
    assert_eq!(w["error"]["code"], -32602);
    assert_eq!(w["error"]["data"]["field"], "lang");
    assert!(
        w["error"]["message"]
            .as_str()
            .unwrap()
            .contains("language tag 'hi_IN' is not a well-formed BCP 47 tag")
    );

    // quote.set with non-canonical terms.scope.lang
    let mut q_params = super::fixtures::valid_quote_params("c1", "rec_req");
    q_params["terms"]["scope"]["lang"] = json!("hi-latn");
    let (w, _) = post_rpc(&h, "quote.set", Some(q_params)).await;
    assert_eq!(w["error"]["code"], -32602);
    assert_eq!(w["error"]["data"]["field"], "terms.scope.lang");
    assert!(
        w["error"]["message"]
            .as_str()
            .unwrap()
            .contains("language tag 'hi-latn' is not in canonical form; send 'hi-Latn'")
    );
}
