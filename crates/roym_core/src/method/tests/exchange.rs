use std::{fs, panic};

use serde_json::json;

use crate::{
    area::{Area, MAX_AREAS},
    category::MAX_CATEGORIES,
    exchange::{MAX_RETENTION_SECS, MAX_SYNORG_NAME_LEN, MIN_RETENTION_SECS},
    method::{
        MethodInfo, NoParams, SiblingError, WireNoParams,
        check::assert_service_table,
        exchange::{
            AuthorityRef, ExchangeInfoOutput, ExchangeSettings, FriendRef, MAX_FRIENDS,
            MAX_POLICY_AUTHORITIES, MAX_POLICY_LABEL_LEN, MAX_STATUS_CACHE_SECS,
            MIN_STATUS_CACHE_SECS, PolicyMode, PublishOutput, PublishingPolicy,
        },
        parse_value, read_reply,
    },
    safety::PublicationLimits,
    services::EXCHANGE,
};

#[derive(serde::Serialize, serde::Deserialize)]
struct DummyOutput {}

#[test]
fn read_reply_reads_a_null_result_as_none_and_keeps_error_data() {
    let null_raw = r#"{"jsonrpc":"2.0","result":null,"id":1}"#;
    let res: Result<Option<String>, SiblingError> = read_reply(null_raw);
    assert_eq!(res.unwrap(), None);

    let err_raw = r#"{"jsonrpc":"2.0","error":{"code":-32001,"message":"denied","data":{"reason":"not-admitted"}},"id":1}"#;
    let err_res: Result<Option<String>, SiblingError> = read_reply(err_raw);
    match err_res {
        Err(SiblingError::Refused(rpc_err)) => {
            assert_eq!(rpc_err.code, -32001);
            assert_eq!(rpc_err.message, "denied");
            assert_eq!(rpc_err.data.unwrap()["reason"], "not-admitted");
        }
        other => panic!("expected Refused, got {other:?}"),
    }
}

#[test]
fn check_allows_req_method_only_in_the_admit_call() {
    let rows = vec![MethodInfo::of::<NoParams, DummyOutput>("exchange.ping")];

    // Valid case: exactly one req.method on admit::admit line and one on
    // method_not_found line
    let temp_ok = tempfile::tempdir().unwrap();
    fs::write(
        temp_ok.path().join("app.rs"),
        "if let Err(r) = admit::admit(host, api::WIRE_REACHABLE, &req.method).await { return r; \
         }\nResponse::method_not_found(&req.method);\n",
    )
    .unwrap();
    assert_service_table(EXCHANGE, &rows, &[], temp_ok.path());

    // Failing case 1: admit::admit call plus another req.method on the same line
    let temp_extra = tempfile::tempdir().unwrap();
    fs::write(
        temp_extra.path().join("app.rs"),
        "admit::admit(host, api::WIRE_REACHABLE, &req.method); match req.method.as_str() \
         {}\nResponse::method_not_found(&req.method);\n",
    )
    .unwrap();
    let res_extra = panic::catch_unwind(|| {
        assert_service_table(EXCHANGE, &rows, &[], temp_extra.path());
    });
    let err_extra = res_extra.unwrap_err();
    let msg_extra = err_extra.downcast_ref::<String>().unwrap();
    assert!(msg_extra.contains("req.method used outside"), "got: {msg_extra}");

    // Failing case 2: admit::admit with a different list name
    let temp_other = tempfile::tempdir().unwrap();
    fs::write(
        temp_other.path().join("app.rs"),
        "if let Err(r) = admit::admit(host, api::OTHER_LIST, &req.method).await { return r; \
         }\nResponse::method_not_found(&req.method);\n",
    )
    .unwrap();
    let res_other = panic::catch_unwind(|| {
        assert_service_table(EXCHANGE, &rows, &[], temp_other.path());
    });
    let err_other = res_other.unwrap_err();
    let msg_other = err_other.downcast_ref::<String>().unwrap();
    assert!(msg_other.contains("req.method used outside"), "got: {msg_other}");
}

#[test]
fn wire_no_params_ignores_an_unknown_key() {
    let res: Result<WireNoParams, _> = parse_value(&json!({ "unknown_field": 123 }));
    assert!(res.is_ok());
}

#[test]
fn publish_output_writes_both_shapes_and_reads_them_back() {
    let p_published = PublishOutput {
        intent_id: "offering-1".to_string(),
        record_id: Some("record-1".to_string()),
        withdrawn: None,
    };
    let val_pub = serde_json::to_value(&p_published).unwrap();
    assert_eq!(val_pub["intent_id"], "offering-1");
    assert_eq!(val_pub["record_id"], "record-1");
    assert!(val_pub.get("withdrawn").is_none());
    let read_pub: PublishOutput = serde_json::from_value(val_pub).unwrap();
    assert_eq!(read_pub, p_published);

    let p_withdrawn = PublishOutput {
        intent_id: "offering-2".to_string(),
        record_id: None,
        withdrawn: Some(true),
    };
    let val_withdrawn = serde_json::to_value(&p_withdrawn).unwrap();
    assert_eq!(val_withdrawn["intent_id"], "offering-2");
    assert!(val_withdrawn.get("record_id").is_none());
    assert_eq!(val_withdrawn["withdrawn"], true);
    let read_withdrawn: PublishOutput = serde_json::from_value(val_withdrawn).unwrap();
    assert_eq!(read_withdrawn, p_withdrawn);
}

#[test]
fn exchange_info_output_reads_an_answer_with_name_counts_and_policy() {
    let val = json!({
        "name": "Coop Guild",
        "retention_secs": 86400,
        "member_count": 5,
        "policy": { "mode": "open", "authorities": [] },
        "zz": 1
    });
    let out: ExchangeInfoOutput = serde_json::from_value(val).unwrap();
    assert_eq!(out.name, "Coop Guild");
    assert_eq!(out.retention_secs, 86400);
    assert_eq!(out.rules, "");
    assert!(out.area.is_empty());
    assert!(out.categories.is_empty());
    assert_eq!(out.support_contact, "");
    assert_eq!(out.dispute_path, "");
    assert_eq!(out.policy.mode, serde_json::from_value(json!("open")).unwrap());
    assert!(out.policy.authorities.is_empty());
    assert_eq!(out.status_cache_secs, 900);
    assert_eq!(out.issuer_did, None);
    assert_eq!(out.signing_did, None);
}

#[test]
fn exchange_info_output_requires_policy_and_mode_and_ignores_future_fields() {
    let missing_policy = json!({
        "name": "Coop Guild",
        "retention_secs": 86400,
        "member_count": 5
    });
    let err = serde_json::from_value::<ExchangeInfoOutput>(missing_policy).unwrap_err();
    assert!(err.to_string().contains("missing field `policy`"), "{err}");

    let missing_mode = json!({
        "name": "Coop Guild",
        "retention_secs": 86400,
        "policy": { "authorities": [] }
    });
    let err = serde_json::from_value::<ExchangeInfoOutput>(missing_mode).unwrap_err();
    assert!(err.to_string().contains("missing field `mode`"), "{err}");

    let future_field = json!({
        "name": "Coop Guild",
        "retention_secs": 86400,
        "policy": {
            "mode": "members",
            "future_policy_field": true,
            "authorities": [{
                "address": "did:key:zAuthority",
                "issuer_did": "did:key:zAuthority",
                "label": "Guild",
                "future_authority_field": 1
            }]
        }
    });
    let out: ExchangeInfoOutput = serde_json::from_value(future_field).unwrap();
    assert_eq!(out.policy.authorities[0].label, "Guild");
}

fn authority(address: &str, issuer: &str, label: &str) -> AuthorityRef {
    AuthorityRef {
        address: address.to_string(),
        issuer_did: issuer.to_string(),
        label: label.to_string(),
    }
}

fn exchange_settings() -> ExchangeSettings {
    ExchangeSettings {
        name: "Bengaluru Trades Guild".to_string(),
        rules: "Be kind. Do good work.".to_string(),
        area: vec![Area::Named { label: "Bengaluru".to_string(), code: None }],
        categories: vec!["plumbing".to_string()],
        support_contact: "support@example.org".to_string(),
        dispute_path: "Contact the owner.".to_string(),
        retention_secs: 30 * 24 * 3600,
        publication_limits: PublicationLimits::default(),
        policy: PublishingPolicy { mode: PolicyMode::Open, authorities: Vec::new() },
        status_cache_secs: 900,
        friends: Vec::new(),
    }
}

#[test]
fn a_full_exchange_settings_validates() {
    assert!(exchange_settings().validate().is_ok());
}

#[test]
fn exchange_name_bounds() {
    let mut s = exchange_settings();
    s.name = String::new();
    assert!(s.validate().is_err());
    s.name = "x".repeat(MAX_SYNORG_NAME_LEN + 1);
    assert!(s.validate().is_err());
}

#[test]
fn exchange_retention_bounds() {
    let mut s = exchange_settings();
    s.retention_secs = MIN_RETENTION_SECS - 1;
    assert!(s.validate().is_err());
    s.retention_secs = MAX_RETENTION_SECS + 1;
    assert!(s.validate().is_err());
}

#[test]
fn exchange_category_code_rules() {
    let mut s = exchange_settings();
    s.categories = vec!["Home Repair".to_string()];
    assert!(s.validate().is_err());
    s.categories = vec!["plumbing".to_string()];
    assert!(s.validate().is_ok());
}

#[test]
fn exchange_category_and_area_caps() {
    let mut s = exchange_settings();
    s.categories = (0..MAX_CATEGORIES + 1).map(|i| format!("c{i}")).collect();
    assert!(s.validate().is_err());
    let mut s = exchange_settings();
    s.area =
        (0..MAX_AREAS + 1).map(|_| Area::Named { label: "x".to_string(), code: None }).collect();
    assert!(s.validate().is_err());
}

#[test]
fn exchange_status_cache_bounds() {
    let mut s = exchange_settings();
    s.status_cache_secs = MIN_STATUS_CACHE_SECS - 1;
    assert!(s.validate().is_err());
    s.status_cache_secs = MAX_STATUS_CACHE_SECS + 1;
    assert!(s.validate().is_err());
}

#[test]
fn exchange_members_mode_needs_an_authority() {
    let mut s = exchange_settings();
    s.policy = PublishingPolicy { mode: PolicyMode::Members, authorities: Vec::new() };
    assert!(s.validate().is_err());
}

#[test]
fn exchange_policy_authority_cap_and_label_bound() {
    let mut s = exchange_settings();
    s.policy.mode = PolicyMode::Members;
    s.policy.authorities = (0..MAX_POLICY_AUTHORITIES + 1)
        .map(|i| authority(&format!("did:key:zA{i}"), &format!("did:key:zI{i}"), "Guild"))
        .collect();
    assert!(s.validate().is_err());

    let mut s = exchange_settings();
    s.policy.mode = PolicyMode::Members;
    s.policy.authorities =
        vec![authority("did:key:zA", "did:key:zI", &"x".repeat(MAX_POLICY_LABEL_LEN + 1))];
    assert!(s.validate().is_err());
    s.policy.authorities[0].label = "x".repeat(MAX_POLICY_LABEL_LEN);
    assert!(s.validate().is_ok());
}

#[test]
fn exchange_friend_cap() {
    let mut s = exchange_settings();
    s.friends = (0..MAX_FRIENDS + 1)
        .map(|i| FriendRef { address: format!("did:key:zF{i}"), label: String::new() })
        .collect();
    assert!(s.validate().is_err());
}

#[test]
fn publishing_policy_requires_mode() {
    let without_mode = json!({ "authorities": [] });
    let err = serde_json::from_value::<PublishingPolicy>(without_mode).unwrap_err();
    assert!(err.to_string().contains("missing field `mode`"), "{err}");
}

#[test]
fn exchange_info_output_reads_an_old_answer_without_address_or_authorities() {
    let val = json!({
        "name": "Coop Guild",
        "retention_secs": 86400,
        "policy": { "mode": "open", "authorities": [] },
        "future_top_level": true
    });
    let out: ExchangeInfoOutput = serde_json::from_value(val).unwrap();
    assert_eq!(out.address, "");
    assert!(out.authorities.is_empty());
}

#[test]
fn a_policy_with_one_issuer_twice_is_refused() {
    let mut s = exchange_settings();
    s.policy.mode = PolicyMode::Members;
    s.policy.authorities = vec![
        authority("did:key:zA", "did:key:zI", "Guild"),
        authority("did:key:zB", "did:key:zI", "Guild"),
    ];
    let err = s.validate().unwrap_err();
    assert!(err.contains("listed twice"), "{err}");
    assert!(s.policy.validate().is_err());
}
