use serde_json::json;

use crate::{
    area::{Area, MAX_AREAS},
    category::{MAX_CATEGORIES, MAX_CATEGORY_LEN},
    exchange::{MAX_SYNORG_NAME_LEN, SynOrgSettingsError},
    method::membership::{
        AuthoritySettings, ReaderAddInput, ReaderListOutput, ReaderRemoveInput, ReaderRemoveOutput,
        ReaderRow, StatusOutput,
    },
};

fn settings() -> AuthoritySettings {
    AuthoritySettings {
        name: "Bengaluru Trades Guild".to_string(),
        rules: "Be kind. Do good work.".to_string(),
        area: vec![Area::Named { label: "Bengaluru".to_string(), code: None }],
        categories: vec!["plumbing".to_string()],
        support_contact: "support@example.org".to_string(),
        dispute_path: "Contact the owner.".to_string(),
    }
}

#[test]
fn a_full_authority_settings_validates() {
    assert!(settings().validate().is_ok());
}

#[test]
fn authority_name_bounds() {
    let mut s = settings();
    s.name = String::new();
    assert_eq!(s.validate(), Err(SynOrgSettingsError::NameShape));
    s.name = "x".repeat(MAX_SYNORG_NAME_LEN + 1);
    assert_eq!(s.validate(), Err(SynOrgSettingsError::NameShape));
}

#[test]
fn authority_text_bounds() {
    let mut s = settings();
    s.rules = "x".repeat(8193);
    assert!(s.validate().is_err());
    let mut s = settings();
    s.support_contact = "x".repeat(257);
    assert!(s.validate().is_err());
    let mut s = settings();
    s.dispute_path = "x".repeat(2049);
    assert!(s.validate().is_err());
}

#[test]
fn authority_category_code_rules() {
    let mut s = settings();
    s.categories = vec!["Home Repair".to_string()];
    assert_eq!(s.validate(), Err(SynOrgSettingsError::CategoryShape("Home Repair".to_string())));
    s.categories = vec!["p".repeat(MAX_CATEGORY_LEN + 1)];
    assert!(s.validate().is_err());
    s.categories = vec!["plumbing".to_string()];
    assert!(s.validate().is_ok());
}

#[test]
fn authority_category_and_area_caps() {
    let mut s = settings();
    s.categories = (0..MAX_CATEGORIES + 1).map(|i| format!("c{i}")).collect();
    assert_eq!(s.validate(), Err(SynOrgSettingsError::TooManyCategories));
    let mut s = settings();
    s.area =
        (0..MAX_AREAS + 1).map(|_| Area::Named { label: "x".to_string(), code: None }).collect();
    assert_eq!(s.validate(), Err(SynOrgSettingsError::TooManyAreas));
}

#[test]
fn reader_shapes_round_trip_and_refuse_unknown_local_fields() {
    let row = ReaderRow {
        address: "did:key:zReader".to_string(),
        label: "Guild exchange".to_string(),
        added_at_secs: 1_700_000_000,
    };
    let value = serde_json::to_value(&row).unwrap();
    assert_eq!(value["address"], "did:key:zReader");
    assert_eq!(value["label"], "Guild exchange");
    assert_eq!(value["added_at_secs"], 1_700_000_000);
    assert_eq!(serde_json::from_value::<ReaderRow>(value).unwrap(), row);

    let listed: ReaderListOutput = serde_json::from_value(json!({ "readers": [row] })).unwrap();
    assert_eq!(listed.readers.len(), 1);
    let serialized = serde_json::to_value(&listed).unwrap();
    assert_eq!(serialized["readers"][0]["address"], "did:key:zReader");

    let add: ReaderAddInput =
        serde_json::from_value(json!({ "address": "did:key:zReader", "label": "L" })).unwrap();
    assert_eq!(add.address, "did:key:zReader");
    let add_unknown = serde_json::from_value::<ReaderAddInput>(
        json!({ "address": "did:key:zReader", "label": "L", "zz": 1 }),
    )
    .unwrap_err();
    assert!(add_unknown.to_string().contains("unknown field"), "{add_unknown}");

    let remove: ReaderRemoveInput =
        serde_json::from_value(json!({ "address": "did:key:zReader" })).unwrap();
    assert_eq!(remove.address, "did:key:zReader");
    let remove_unknown = serde_json::from_value::<ReaderRemoveInput>(
        json!({ "address": "did:key:zReader", "zz": 1 }),
    )
    .unwrap_err();
    assert!(remove_unknown.to_string().contains("unknown field"), "{remove_unknown}");

    let removed: ReaderRemoveOutput = serde_json::from_value(json!({ "removed": true })).unwrap();
    assert!(removed.removed);
}

#[test]
fn status_output_reads_an_answer_with_an_extra_key() {
    let val = json!({
        "member_did": "did:key:zMember1",
        "answered_at_secs": 1_700_000_000,
        "unexpected_key": "hello"
    });
    let out: StatusOutput = serde_json::from_value(val).unwrap();
    assert_eq!(out.member_did, "did:key:zMember1");
    assert_eq!(out.answered_at_secs, 1_700_000_000);
    assert_eq!(out.issuer_did, None);
}
