use syneroym_app_host::types::invocation::CallerOrigin;
use syneroym_roym_core::{
    membership::{ModerationAction, ModerationScope},
    method::membership::AuthoritySettings,
    testing::TestHost,
};

use super::*;

pub(crate) fn assert_no_outbound(host: &TestHost) {
    assert!(host.last_call().is_none(), "membership made an outbound call");
    assert!(host.tracked_calls().is_empty(), "membership queued an outbound call");
}

fn authority_host() -> TestHost {
    let host = TestHost::default();
    host.set_caller_origin(CallerOrigin::Internal);
    force_settings(&host);
    host
}

fn force_settings(host: &TestHost) {
    let settings = AuthoritySettings {
        name: "Guild".to_string(),
        rules: String::new(),
        area: Vec::new(),
        categories: vec!["plumbing".to_string()],
        support_contact: String::new(),
        dispute_path: String::new(),
    };
    host.set_storage_row(SETTINGS, SETTINGS_KEY, &settings);
}

#[tokio::test]
async fn suspend_refuses_an_intent_scope_and_defaults_to_membership() {
    let host = authority_host();
    let intent_scope = moderation_ops::SuspendInput {
        member_did: "did:key:zMember".to_string(),
        rule: Some("r".to_string()),
        reason: None,
        until_secs: None,
        scope: Some(ModerationScope::Intent { intent_id: "int1".to_string() }),
    };
    let refused = moderation_ops::suspend(&host, intent_scope).await.unwrap_err();
    assert_eq!(refused.error.unwrap().data.unwrap()["code"], "scope-not-supported");

    let default_scope = moderation_ops::SuspendInput {
        member_did: "did:key:zMember".to_string(),
        rule: Some("r".to_string()),
        reason: None,
        until_secs: None,
        scope: None,
    };
    let resp = moderation_ops::suspend(&host, default_scope).await.unwrap_err();
    let code = resp
        .error
        .and_then(|e| e.data)
        .and_then(|d| d.get("code").and_then(|c| c.as_str()).map(str::to_string));
    assert_ne!(code.as_deref(), Some("scope-not-supported"));
    let _ = ModerationAction::Suspend;
    assert_no_outbound(&host);
}
