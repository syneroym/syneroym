use serde_json::json;
use syneroym_app_host::types::invocation::CallerOrigin;
use syneroym_roym_core::{
    area::Area,
    method::{membership::AuthoritySettings, parse_value},
    testing::TestHost,
};

use super::*;
use crate::app::tests::assert_no_outbound;

#[tokio::test]
async fn set_settings_parses_authority_settings_and_refuses_unknown_fields() {
    let host = TestHost::default();
    host.set_caller_origin(CallerOrigin::Internal);
    let settings = AuthoritySettings {
        name: "Guild".to_string(),
        rules: "Be kind.".to_string(),
        area: vec![Area::Named { label: "Pune".to_string(), code: None }],
        categories: vec!["plumbing".to_string()],
        support_contact: "help@example.org".to_string(),
        dispute_path: "Ask the owner.".to_string(),
    };
    let mut json = serde_json::to_value(&settings).unwrap();
    let saved = set_settings(&host, settings.clone()).await.unwrap();
    assert_eq!(saved, settings);
    assert_eq!(load_settings(&host).await.unwrap(), Some(settings));
    json["unknown"] = json!(1);
    let err = parse_value::<AuthoritySettings>(&json).unwrap_err();
    assert!(err.message.contains("unknown field"), "{err:?}");
    assert_no_outbound(&host);
}
