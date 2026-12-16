use super::AuthoritySettingsInput;

#[test]
fn authority_settings_input_matches_settings_fields() {
    let input = AuthoritySettingsInput {
        name: "Guild".to_string(),
        rules: "Be kind.".to_string(),
        area: vec![syneroym_roym_core::area::Area::Named { label: "Pune".to_string(), code: None }],
        categories: vec!["plumbing".to_string()],
        support_contact: "help@example.org".to_string(),
        dispute_path: "Ask the owner.".to_string(),
    };
    let json = serde_json::to_value(&input).unwrap();
    let settings = input.into_settings();
    assert_eq!(json, serde_json::to_value(&settings).unwrap());
    assert!(settings.validate().is_ok());
}
