use crate::{
    area::Area,
    directory::{
        MAX_AREAS, MAX_CATEGORIES, MAX_CATEGORY_LEN, MAX_SYNORG_NAME_LEN, SynOrgSettingsError,
    },
    method::membership::AuthoritySettings,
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
