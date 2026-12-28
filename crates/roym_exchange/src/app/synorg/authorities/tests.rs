use syneroym_app_host::types::proxy::ProxyError;
use syneroym_roym_core::{
    envelope::Response,
    method::exchange::{AuthorityRef, PolicyMode, PublishingPolicy},
    safety::PublicationLimits,
    testing::TestHost,
};

use super::super::{ExchangeSettingsInput, set_settings};
use crate::app::SETTINGS;

fn remote_policy() -> PublishingPolicy {
    PublishingPolicy {
        mode: PolicyMode::Members,
        authorities: vec![
            AuthorityRef {
                address: "did:key:zRemoteA".to_string(),
                issuer_did: "did:key:zIssuerA".to_string(),
                label: "Guild A".to_string(),
            },
            AuthorityRef {
                address: "did:key:zRemoteB".to_string(),
                issuer_did: "did:key:zIssuerB".to_string(),
                label: "Guild B".to_string(),
            },
        ],
    }
}

fn settings_input(policy: PublishingPolicy) -> ExchangeSettingsInput {
    ExchangeSettingsInput {
        name: "Guild".to_string(),
        rules: String::new(),
        area: Vec::new(),
        categories: vec!["gardening".to_string()],
        support_contact: String::new(),
        dispute_path: String::new(),
        retention_secs: 2_592_000,
        publication_limits: PublicationLimits::default(),
        policy,
        status_cache_secs: 900,
        friends: Vec::new(),
        max_hops: None,
        evidence_members_only: None,
    }
}

fn error_data(resp: Response) -> serde_json::Value {
    resp.error.unwrap().data.unwrap()
}

#[tokio::test]
async fn whole_batch_busy_and_too_many_refuse_with_a_reason_and_write_nothing() {
    let host = TestHost::default();
    host.fail_call_all(ProxyError::Internal("call-all busy: try again".to_string()));
    let busy = set_settings(&host, settings_input(remote_policy())).await.unwrap_err();
    let data = error_data(busy);
    assert_eq!(data["code"], "authority-unreachable", "{data}");
    assert_eq!(data["reason"], "busy", "{data}");
    assert!(host.stored_rows(SETTINGS).is_empty());

    let host = TestHost::default();
    host.fail_call_all(ProxyError::UnsupportedTarget(
        "call-all takes at most 1 calls, got 2".to_string(),
    ));
    let too_many = set_settings(&host, settings_input(remote_policy())).await.unwrap_err();
    let data = error_data(too_many);
    assert_eq!(data["code"], "authority-unreachable", "{data}");
    assert_eq!(data["reason"], "too-many", "{data}");
    assert!(host.stored_rows(SETTINGS).is_empty());
}

#[tokio::test]
async fn duplicate_authority_issuer_is_refused() {
    let host = TestHost::default();
    let mut policy = remote_policy();
    policy.authorities[1].issuer_did = policy.authorities[0].issuer_did.clone();
    let resp = set_settings(&host, settings_input(policy)).await.unwrap_err();
    let data = error_data(resp);
    assert_eq!(data["code"], "duplicate-authority", "{data}");
    assert!(host.stored_rows(SETTINGS).is_empty());
}
