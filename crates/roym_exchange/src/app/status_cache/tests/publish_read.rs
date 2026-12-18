use serde_json::{Value, json};
use syneroym_app_host::types::proxy::CallTarget;
use syneroym_roym_core::{
    exchange::MAX_FEED_ANSWER_BYTES, membership::MembershipEvidence,
    method::exchange::AuthorityRef, testing::TestHost,
};

use crate::app::{
    AUTHORITY_STATE, STATUS_CACHE, put_json,
    status_cache::{AuthorityState, ensure_status_cache, read_member_status},
};

const ISSUER: &str = "did:key:zAuthority";
const MEMBER: &str = "did:key:zMember";
const ADDRESS: &str = "remote-address";

fn authority() -> AuthorityRef {
    AuthorityRef {
        address: ADDRESS.to_string(),
        issuer_did: ISSUER.to_string(),
        label: "Guild".to_string(),
    }
}

/// A host whose remote authority answers `membership.status` with this raw
/// text, and that already holds one authority state.
async fn host_answering(raw: String) -> (TestHost, Value) {
    let host = TestHost::default();
    ensure_status_cache(&host).await.unwrap();
    let mut state = AuthorityState::new(ADDRESS, 100);
    state.last_ok_secs = Some(100);
    state.last_error = Some("timed-out".to_string());
    put_json(&host, AUTHORITY_STATE, ISSUER, &state).await.unwrap();
    host.on_call(ADDRESS, "membership.status", move |_params: String| Ok(raw.clone()));
    let before: Value = serde_json::from_slice(&host.stored_rows(AUTHORITY_STATE)[0].1).unwrap();
    (host, before)
}

fn status(issuer: Option<&str>, member: &str, evidence: Value) -> String {
    json!({ "result": {
        "issuer_did": issuer,
        "member_did": member,
        "evidence": evidence,
        "answered_at_secs": 200,
    } })
    .to_string()
}

async fn assert_refused(raw: String, code: &str) {
    let (host, before) = host_answering(raw).await;

    let error = read_member_status(&host, &authority(), None, MEMBER, 300).await.unwrap_err();

    assert_eq!(error, code);
    assert!(host.stored_rows(STATUS_CACHE).is_empty(), "no row is stored");
    let after: Value = serde_json::from_slice(&host.stored_rows(AUTHORITY_STATE)[0].1).unwrap();
    assert_eq!(after, before, "the authority state is not touched");
}

#[tokio::test]
async fn an_answer_with_no_issuer_is_refused() {
    let evidence = json!({ "credentials": ["x"] });
    assert_refused(status(None, MEMBER, evidence), "issuer-mismatch").await;
}

#[tokio::test]
async fn an_answer_from_another_issuer_is_refused() {
    let evidence = json!({ "credentials": ["x"] });
    assert_refused(status(Some("did:key:zOther"), MEMBER, evidence), "issuer-mismatch").await;
}

#[tokio::test]
async fn an_answer_about_another_member_is_refused() {
    let evidence = json!({ "credentials": ["x"] });
    assert_refused(status(Some(ISSUER), "did:key:zOther", evidence), "bad-answer").await;
}

#[tokio::test]
async fn an_oversize_answer_is_refused() {
    let big = "x".repeat(MAX_FEED_ANSWER_BYTES);
    let evidence = json!({ "credentials": [big] });
    assert_refused(status(Some(ISSUER), MEMBER, evidence), "answer-too-large").await;
}

#[tokio::test]
async fn too_much_evidence_is_refused() {
    let evidence = json!({ "credentials": ["a", "b", "c", "d", "e"] });
    assert_refused(status(Some(ISSUER), MEMBER, evidence), "bad-answer").await;
}

#[tokio::test]
async fn a_good_answer_stores_a_row_and_leaves_the_state_alone() {
    let evidence = json!({ "credentials": ["x"] });
    let (host, before) = host_answering(status(Some(ISSUER), MEMBER, evidence)).await;

    let read = read_member_status(&host, &authority(), None, MEMBER, 300).await.unwrap();

    assert_eq!(read.unwrap().credentials, vec!["x".to_string()]);
    assert_eq!(host.stored_rows(STATUS_CACHE).len(), 1);
    let after: Value = serde_json::from_slice(&host.stored_rows(AUTHORITY_STATE)[0].1).unwrap();
    assert_eq!(after, before);
}

#[tokio::test]
async fn the_own_authority_is_asked_through_the_sibling_target() {
    let host = TestHost::default();
    ensure_status_cache(&host).await.unwrap();
    let raw =
        status(Some(ISSUER), MEMBER, serde_json::to_value(MembershipEvidence::default()).unwrap());
    host.on_call("membership", "membership.status", move |_params: String| Ok(raw.clone()));

    let read = read_member_status(&host, &authority(), Some(ISSUER), MEMBER, 300).await.unwrap();

    assert!(read.is_none());
    let log = host.call_log();
    assert!(
        matches!(&log[0].calls[0].target, CallTarget::Dependency(name) if name == "membership")
    );
}
