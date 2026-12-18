use serde_json::json;
use syneroym_app_host::types::invocation::CallerOrigin;
use syneroym_roym_core::{
    clock,
    envelope::Request,
    method::{
        NoParams,
        membership::{
            AuthoritySettings, MAX_READER_LABEL_LEN, MAX_READERS, ReaderAddInput, ReaderRemoveInput,
        },
    },
    testing::TestHost,
};

use super::*;
use crate::app::{READERS, SETTINGS, SETTINGS_KEY, tests::assert_no_outbound};

fn authority_host() -> TestHost {
    let host = TestHost::default();
    host.set_caller_origin(CallerOrigin::Internal);
    let settings = AuthoritySettings {
        name: "Guild".to_string(),
        rules: String::new(),
        area: Vec::new(),
        categories: vec!["plumbing".to_string()],
        support_contact: String::new(),
        dispute_path: String::new(),
    };
    host.set_storage_row(SETTINGS, SETTINGS_KEY, &settings);
    host
}

fn add(address: &str, label: &str) -> ReaderAddInput {
    ReaderAddInput { address: address.to_string(), label: label.to_string() }
}

fn error_code(resp: Response) -> String {
    resp.error
        .and_then(|e| e.data)
        .and_then(|d| d.get("code").and_then(|c| c.as_str()).map(str::to_string))
        .unwrap_or_default()
}

#[tokio::test]
async fn add_relist_and_remove_readers() {
    let host = authority_host();
    let before = clock::now_secs();
    let first = add_reader(&host, add("did:key:zB", "Second")).await.unwrap();
    let after = clock::now_secs();
    assert_eq!(first.address, "did:key:zB");
    assert_eq!(first.label, "Second");
    assert!((before..=after).contains(&first.added_at_secs));

    let updated = add_reader(&host, add("did:key:zB", "Renamed")).await.unwrap();
    assert_eq!(updated.label, "Renamed");
    assert_eq!(updated.added_at_secs, first.added_at_secs, "a re-add replaces only the label");

    add_reader(&host, add("did:key:zA", "First")).await.unwrap();
    let listed = list(&host, NoParams {}).await.unwrap();
    let addresses: Vec<&str> = listed.readers.iter().map(|r| r.address.as_str()).collect();
    assert_eq!(addresses, ["did:key:zA", "did:key:zB"]);

    let removed = remove_reader(&host, ReaderRemoveInput { address: "did:key:zA".to_string() })
        .await
        .unwrap();
    assert!(removed.removed);
    let again = remove_reader(&host, ReaderRemoveInput { address: "did:key:zA".to_string() })
        .await
        .unwrap();
    assert!(!again.removed);
    assert_no_outbound(&host);
}

#[tokio::test]
async fn reader_bounds_and_address_rules() {
    let host = authority_host();
    for i in 0..MAX_READERS {
        add_reader(&host, add(&format!("did:key:zR{i}"), "Guild")).await.unwrap();
    }
    let refused = add_reader(&host, add("did:key:zTooMany", "Guild")).await.unwrap_err();
    assert_eq!(refused.error.unwrap().code, -32602);

    let host = authority_host();
    let bad_address = add_reader(&host, add("not-a-did", "Guild")).await.unwrap_err();
    assert_eq!(bad_address.error.unwrap().code, -32602);
    let long_label = add_reader(&host, add("did:key:zA", &"x".repeat(MAX_READER_LABEL_LEN + 1)))
        .await
        .unwrap_err();
    assert_eq!(long_label.error.unwrap().code, -32602);
    assert_no_outbound(&host);
}

#[tokio::test]
async fn reader_methods_need_authority_settings() {
    let host = TestHost::default();
    host.set_caller_origin(CallerOrigin::Internal);
    let listed = list(&host, NoParams {}).await.unwrap_err();
    assert_eq!(error_code(listed), "no-authority");
    let added = add_reader(&host, add("did:key:zA", "Guild")).await.unwrap_err();
    assert_eq!(error_code(added), "no-authority");
    let removed = remove_reader(&host, ReaderRemoveInput { address: "did:key:zA".to_string() })
        .await
        .unwrap_err();
    assert_eq!(error_code(removed), "no-authority");
    assert_no_outbound(&host);
}

const CHANGES: &str = "membership.changes";

#[tokio::test]
async fn require_reader_admits_internal_and_listed_verified_callers() {
    let host = authority_host();
    assert!(require_reader(&host, CHANGES).await.is_none());
    assert!(require_reader(&host, "membership.status").await.is_none());

    host.set_caller_origin(CallerOrigin::Verified("did:key:zExchange".to_string()));
    let refused = require_reader(&host, CHANGES).await.expect("not a reader yet");
    assert_eq!(refused.error.unwrap().code, -32013);

    add_reader(&host, add("did:key:zExchange", "Exchange")).await.unwrap();
    assert!(require_reader(&host, CHANGES).await.is_none());
    assert_no_outbound(&host);
}

#[tokio::test]
async fn require_reader_refuses_anonymous_and_failed_reads() {
    let host = authority_host();
    host.set_caller_origin(CallerOrigin::Anonymous);
    let refused = require_reader(&host, CHANGES).await.expect("anonymous refused");
    assert_eq!(refused.error.unwrap().code, -32013);

    host.set_caller_origin(CallerOrigin::Verified("did:key:zExchange".to_string()));
    add_reader(&host, add("did:key:zExchange", "Exchange")).await.unwrap();
    host.fail_read(READERS, "*");
    let failed = require_reader(&host, CHANGES).await.expect("read error refuses");
    assert_eq!(failed.error.unwrap().code, -32013);
    assert_no_outbound(&host);
}

#[tokio::test]
async fn refused_caller_learns_nothing_from_malformed_params() {
    let host = authority_host();
    host.set_caller_origin(CallerOrigin::Verified("did:key:zExchange".to_string()));
    let malformed = Request {
        method: "membership.changes".to_string(),
        params: json!({ "since_secs": "not-a-number" }),
    };
    let resp = crate::app::invoke(&host, malformed).await;
    assert_eq!(resp.error.unwrap().code, -32013);

    let internal = Request {
        method: "membership.changes".to_string(),
        params: json!({ "since_secs": "not-a-number" }),
    };
    host.set_caller_origin(CallerOrigin::Internal);
    let resp = crate::app::invoke(&host, internal).await;
    assert_eq!(resp.error.unwrap().code, -32602);
    assert_no_outbound(&host);
}
