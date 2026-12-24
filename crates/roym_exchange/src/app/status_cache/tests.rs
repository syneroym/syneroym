use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use syneroym_app_host::types::{
    invocation::CallerOrigin,
    proxy::{CallTarget, ProxyError},
};
use syneroym_identity::Identity;
use syneroym_roym_core::{
    clock,
    membership::{
        self, MEMBERSHIP_CREDENTIAL_VERSION, MODERATION_DECISION_VERSION,
        MembershipCredentialPayload, MembershipEvidence, MembershipScope, ModerationAction,
        ModerationDecisionPayload, ModerationScope,
    },
    method::{
        exchange::ExchangeSettings,
        membership::{
            MemberStatusRow, MembershipChangesNext, MembershipChangesOutput, StatusOutput,
        },
    },
    record,
    testing::TestHost,
};
use syneroym_signed_record::{Envelope, RecordDraft};

use super::{
    batch::{CallFailure, call_many},
    *,
};

mod batch;
mod feed;
mod publish_read;
mod stale;
mod windows;

fn test_settings(open: bool, authorities: &[&str]) -> ExchangeSettings {
    let mode = if open { "open" } else { "members" };
    let authorities: Vec<Value> = authorities
        .iter()
        .map(|issuer| json!({ "address": issuer, "issuer_did": issuer, "label": "Guild" }))
        .collect();
    serde_json::from_value(json!({
        "name": "Guild",
        "rules": "r",
        "area": [],
        "categories": ["gardening"],
        "support_contact": "s@example.org",
        "dispute_path": "d",
        "retention_secs": 2_592_000,
        "publication_limits": { "window_secs": 86400, "max_per_window": 20 },
        "policy": { "mode": mode, "authorities": authorities },
        "status_cache_secs": 900
    }))
    .unwrap()
}

pub(in crate::app) fn signed_credential(
    key: &Identity,
    issuer_did: &str,
    member_did: &str,
    expires_at_secs: u64,
    issued_at_secs: u64,
) -> String {
    let payload = MembershipCredentialPayload {
        synorg_name: "Guild".to_string(),
        member_did: member_did.to_string(),
        scope: MembershipScope { categories: vec!["gardening".to_string()], area: vec![] },
    };
    let draft = RecordDraft {
        version: MEMBERSHIP_CREDENTIAL_VERSION,
        record_type: record::RECORD_MEMBERSHIP_CREDENTIAL.to_string(),
        subject: member_did.to_string(),
        payload: serde_json::to_value(&payload).unwrap(),
        expires_at_secs: Some(expires_at_secs),
        supersedes: None,
    };
    let (mut env, bytes) =
        Envelope::unsigned(draft, issuer_did.to_string(), None, issued_at_secs).unwrap();
    let sig = z32::encode(&key.sign(&bytes).to_bytes());
    env.attach_signature(sig).unwrap();
    env.to_json().unwrap()
}

pub(in crate::app) fn member_did(key: &Identity) -> String {
    syneroym_identity::substrate::derive_did_key(&key.public_key())
}

pub(in crate::app) fn signed_suspension(
    key: &Identity,
    issuer_did: &str,
    member_did: &str,
    scope: ModerationScope,
    until_secs: Option<u64>,
    issued_at_secs: u64,
) -> String {
    let payload = ModerationDecisionPayload {
        action: ModerationAction::Suspend,
        member_did: member_did.to_string(),
        scope,
        rule: "conduct".to_string(),
        reason: "test".to_string(),
        until_secs,
    };
    signed_decision(key, issuer_did, &payload, issued_at_secs)
}

pub(in crate::app) fn signed_decision(
    key: &Identity,
    issuer_did: &str,
    payload: &ModerationDecisionPayload,
    issued_at_secs: u64,
) -> String {
    let draft = RecordDraft {
        version: MODERATION_DECISION_VERSION,
        record_type: record::RECORD_MODERATION_DECISION.to_string(),
        subject: payload.member_did.clone(),
        payload: serde_json::to_value(payload).unwrap(),
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut env, bytes) =
        Envelope::unsigned(draft, issuer_did.to_string(), None, issued_at_secs).unwrap();
    let sig = z32::encode(&key.sign(&bytes).to_bytes());
    env.attach_signature(sig).unwrap();
    env.to_json().unwrap()
}

fn cache_row(
    issuer_did: &str,
    member_did: &str,
    evidence: MembershipEvidence,
    read_at_secs: u64,
) -> CacheRow {
    cache_row_at(issuer_did, member_did, evidence, read_at_secs, read_at_secs)
}

fn cache_row_at(
    issuer_did: &str,
    member_did: &str,
    evidence: MembershipEvidence,
    read_at_secs: u64,
    summary_at: u64,
) -> CacheRow {
    let summary = membership::listed_window_summary(&evidence, issuer_did, member_did, summary_at);
    CacheRow {
        issuer_did: issuer_did.to_string(),
        member_did: member_did.to_string(),
        evidence,
        authority_updated_at_secs: read_at_secs,
        read_at_secs,
        listed_windows_synced: true,
        valid_from_secs: summary.valid_from_secs,
        valid_until_secs: summary.valid_until_secs,
        intent_suspensions: summary.intent_suspensions,
    }
}

#[tokio::test]
async fn listed_window_for_unions_authority_windows_and_missing_row_is_zero() {
    let host = TestHost::default();
    let now = 1_000_000u64;
    let member_key = Identity::generate().unwrap();
    let member = member_did(&member_key);
    let key_a = Identity::generate().unwrap();
    let issuer_a = member_did(&key_a);
    let key_b = Identity::generate().unwrap();
    let issuer_b = member_did(&key_b);
    let evidence_a = MembershipEvidence {
        credentials: vec![signed_credential(&key_a, &issuer_a, &member, now + 100, now - 10)],
        ..Default::default()
    };
    let evidence_b = MembershipEvidence {
        credentials: vec![signed_credential(&key_b, &issuer_b, &member, now + 300, now - 10)],
        ..Default::default()
    };
    ensure_status_cache(&host).await.unwrap();
    put_json(
        &host,
        STATUS_CACHE,
        &cache_key(&issuer_a, &member),
        &cache_row(&issuer_a, &member, evidence_a, now - 1),
    )
    .await
    .unwrap();
    put_json(
        &host,
        STATUS_CACHE,
        &cache_key(&issuer_b, &member),
        &cache_row(&issuer_b, &member, evidence_b, now - 1),
    )
    .await
    .unwrap();
    let settings = test_settings(false, &[issuer_a.as_str(), issuer_b.as_str()]);
    let views = load_views(&host, &settings, now).await.unwrap();
    assert_eq!(
        listed_window_for(&host, &settings, &views, &member, "int_1", now).await.unwrap(),
        ((0, now + 300), Some(issuer_b.clone()))
    );
    assert_eq!(
        listed_window_for(&host, &settings, &views, "did:key:zMissing", "int_1", now)
            .await
            .unwrap(),
        ((0, 0), None)
    );
}

async fn raw_change(
    host: &TestHost,
    since_secs: u64,
    after_member: Option<&str>,
    limit: u32,
) -> Result<String, CallFailure> {
    let request = page_call(
        CallTarget::Dependency("membership".to_string()),
        since_secs,
        after_member,
        limit,
    );
    let mut results = call_many(host, vec![request]).await;
    results.pop().unwrap_or(Err(CallFailure::BatchBusy))
}

fn change_pass_handler(
    issuer: String,
    calls: Arc<Mutex<Vec<Value>>>,
) -> impl Fn(String) -> Result<String, ProxyError> + Send + Sync + 'static {
    let handler_issuer = issuer;
    move |params: String| {
        let params: Value = serde_json::from_str(&params).unwrap();
        calls.lock().unwrap().push(params.clone());
        let since = params["since_secs"].as_u64().unwrap_or(0);
        let after = params["after_member"].as_str();
        let (members, next, answered_at_secs) = if since == 100 && after.is_none() {
            (
                vec![MemberStatusRow {
                    member_did: "did:key:zB".to_string(),
                    evidence: MembershipEvidence::default(),
                    updated_at_secs: 1_000,
                }],
                Some(MembershipChangesNext {
                    since_secs: 1_000,
                    after_member: Some("did:key:zB".to_string()),
                }),
                1_000,
            )
        } else if since == 1_000 && after == Some("did:key:zB") {
            (
                vec![MemberStatusRow {
                    member_did: "did:key:zC".to_string(),
                    evidence: MembershipEvidence::default(),
                    updated_at_secs: 1_001,
                }],
                None,
                1_001,
            )
        } else if since == 940 && after.is_none() {
            (
                vec![MemberStatusRow {
                    member_did: "did:key:zA".to_string(),
                    evidence: MembershipEvidence::default(),
                    updated_at_secs: 1_000,
                }],
                None,
                1_002,
            )
        } else {
            (Vec::new(), None, 1_002)
        };
        let out = MembershipChangesOutput {
            issuer_did: handler_issuer.clone(),
            members,
            next,
            reload: false,
            answered_at_secs,
        };
        Ok(serde_json::to_string(&out).unwrap())
    }
}

#[tokio::test]
async fn a_change_pass_restarts_at_pass_start_and_returns_a_same_second_smaller_member() {
    let host = TestHost::default();
    host.set_caller_origin(CallerOrigin::Internal);
    host.set_service_id("did:key:zExchange");
    let now = clock::now_secs();
    host.set_now(now);
    let issuer = "did:key:zAuthority".to_string();
    let settings = test_settings(false, &[issuer.as_str()]);
    let authority = settings.policy.authorities[0].clone();
    let mut state = AuthorityState::new(&issuer, now);
    state.since_secs = 100;
    state.pass_started_at = Some(1_000);
    state.last_full_secs = Some(now);
    ensure_status_cache(&host).await.unwrap();
    put_json(&host, AUTHORITY_STATE, &issuer, &state).await.unwrap();
    let views = load_views(&host, &settings, now).await.unwrap();
    let calls: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
    host.on_call(
        "membership",
        "membership.changes",
        change_pass_handler(issuer.clone(), calls.clone()),
    );
    let deadline = clock::now_ms() as u64 + 60_000;
    let raw = raw_change(&host, 100, None, state.page_limit).await;
    let ask = PageAsk { limit: 100, since_secs: 100, after_member: None, deadline_ms: deadline };
    let first = apply_change_page(&host, &settings, &views, &authority, &mut state, ask, raw)
        .await
        .unwrap();
    assert!(first.more);
    state = load_state(&host, &issuer).await.unwrap().unwrap();
    let limit = state.page_limit;
    let since = state.since_secs;
    let after = state.after_member.clone();
    let raw = raw_change(&host, since, after.as_deref(), limit).await;
    let ask =
        PageAsk { limit, since_secs: since, after_member: after.as_deref(), deadline_ms: deadline };
    let second = apply_change_page(&host, &settings, &views, &authority, &mut state, ask, raw)
        .await
        .unwrap();
    assert!(!second.more);
    let saved = load_state(&host, &issuer).await.unwrap().unwrap();
    assert_eq!(saved.since_secs, 940);
    assert_eq!(saved.after_member, None);
    assert_eq!(saved.pass_started_at, None);
    let limit = saved.page_limit;
    let raw = raw_change(&host, 940, None, limit).await;
    let ask = PageAsk { limit, since_secs: 940, after_member: None, deadline_ms: deadline };
    let mut state = saved;
    let _ = apply_change_page(&host, &settings, &views, &authority, &mut state, ask, raw)
        .await
        .unwrap();
    assert!(load_cache_row(&host, &issuer, "did:key:zA").await.unwrap().is_some());
    let calls = calls.lock().unwrap();
    assert_eq!(calls.len(), 3, "three change reads: {calls:?}");
    assert_eq!(calls[2]["since_secs"], 940);
    assert_eq!(calls[2]["after_member"], Value::Null);
}

#[tokio::test]
async fn a_full_read_keeps_a_cache_row_written_during_it() {
    let host = TestHost::default();
    let issuer = "did:key:zAuthority".to_string();
    let settings = test_settings(true, &[]);
    let authority = serde_json::from_value(json!({
        "address": issuer, "issuer_did": issuer, "label": "Guild"
    }))
    .unwrap();
    let views = load_views(&host, &settings, clock::now_secs()).await.unwrap();
    ensure_status_cache(&host).await.unwrap();
    let started = 2_000u64;
    let old = cache_row(&issuer, "did:key:zOld", MembershipEvidence::default(), started - 10);
    let kept = cache_row(&issuer, "did:key:zKept", MembershipEvidence::default(), started);
    put_json(&host, STATUS_CACHE, &cache_key(&issuer, "did:key:zOld"), &old).await.unwrap();
    put_json(&host, STATUS_CACHE, &cache_key(&issuer, "did:key:zKept"), &kept).await.unwrap();
    host.on_call("membership", "membership.changes", move |_params: String| {
        let out = MembershipChangesOutput {
            issuer_did: "did:key:zAuthority".to_string(),
            members: Vec::new(),
            next: None,
            reload: false,
            answered_at_secs: 2_000,
        };
        Ok(serde_json::to_string(&out).unwrap())
    });
    let mut state = AuthorityState::new(&issuer, clock::now_secs());
    state.full_read_started_secs = Some(started);
    let deadline = clock::now_ms() as u64 + 60_000;
    let limit = state.page_limit;
    let raw = raw_change(&host, 0, None, limit).await;
    let outcome = apply_full_page(
        &host,
        &settings,
        &views,
        &authority,
        &mut state,
        PageAsk { limit, since_secs: 0, after_member: None, deadline_ms: deadline },
        raw,
    )
    .await
    .unwrap();
    assert!(!outcome.more);
    assert!(load_cache_row(&host, &issuer, "did:key:zOld").await.unwrap().is_none());
    assert!(load_cache_row(&host, &issuer, "did:key:zKept").await.unwrap().is_some());
    assert_eq!(state.full_read_started_secs, None);
    assert!(state.last_full_secs.is_some());
}

#[tokio::test]
async fn unchanged_evidence_writes_no_new_cache_row_and_no_index_row() {
    let host = TestHost::default();
    let key = Identity::generate().unwrap();
    let issuer = member_did(&key);
    let member = "did:key:zMember".to_string();
    let evidence = MembershipEvidence {
        credentials: vec![signed_credential(&key, &issuer, &member, 2_000, 1_000)],
        ..Default::default()
    };
    let settings = test_settings(true, &[]);
    ensure_status_cache(&host).await.unwrap();
    let old = cache_row(&issuer, &member, evidence.clone(), 1_000);
    put_json(&host, STATUS_CACHE, &cache_key(&issuer, &member), &old).await.unwrap();
    ensure_coll(&host, SEARCH_INDEX, &[]).await.unwrap();
    let index = json!({
        "issuer": member,
        "intent_id": "int_1",
        "listed_from_secs": 111u64,
        "listed_until_secs": 222u64
    });
    put_json(&host, SEARCH_INDEX, "row-id", &index).await.unwrap();
    let member_row = MemberStatusRow {
        member_did: member.clone(),
        evidence: evidence.clone(),
        updated_at_secs: 5_000,
    };
    store_member_row(&host, &settings, &[], &issuer, &member_row, 6_000, &mut None).await.unwrap();
    let rows = host.stored_rows(STATUS_CACHE);
    assert_eq!(rows.len(), 1);
    let stored: CacheRow = serde_json::from_slice(&rows[0].1).unwrap();
    assert_eq!(stored.read_at_secs, 6_000);
    assert_eq!(stored.authority_updated_at_secs, 1_000);
    let index_rows = host.stored_rows(SEARCH_INDEX);
    assert_eq!(index_rows.len(), 1);
    let stored_index: Value = serde_json::from_slice(&index_rows[0].1).unwrap();
    assert_eq!(stored_index["listed_from_secs"], 111);
    assert_eq!(stored_index["listed_until_secs"], 222);
}

fn index_row_json(member: &str) -> Value {
    json!({
        "intent_id": "int_1",
        "record_id": "rec_1",
        "area_index": 0,
        "issuer": member,
        "status": "active",
        "issued_at_secs": 1_000,
        "received_at_secs": 1_000,
        "text": "",
        "listed_from_secs": 0,
        "listed_until_secs": 0,
        "closes_at_secs": 9007199254740991u64,
        "browse": {
            "intent_id": "int_1",
            "issued_at_secs": 1_000,
            "kind": "offer",
            "status": "active",
            "categories": [],
            "price": null,
            "attributes": [],
            "variants": [],
            "thumb_hash": null
        }
    })
}

#[tokio::test]
async fn an_old_cache_row_still_lists_a_valid_member() {
    let host = TestHost::default();
    host.set_caller_origin(CallerOrigin::Internal);
    host.set_service_id("did:key:zExchange");
    let now = clock::now_secs();
    host.set_now(now);
    let issuer_key = Identity::generate().unwrap();
    let issuer = member_did(&issuer_key);
    let member_key = Identity::generate().unwrap();
    let member = member_did(&member_key);
    let evidence = MembershipEvidence {
        credentials: vec![signed_credential(&issuer_key, &issuer, &member, now + 100, now - 10)],
        ..Default::default()
    };
    let settings = test_settings(false, &[issuer.as_str()]);
    ensure_status_cache(&host).await.unwrap();
    let old = cache_row_at(&issuer, &member, evidence, now - 86_401, now);
    put_json(&host, STATUS_CACHE, &cache_key(&issuer, &member), &old).await.unwrap();
    let mut state = AuthorityState::new(&issuer, now);
    state.since_secs = 500;
    state.last_ok_secs = Some(now - 60);
    state.last_full_secs = Some(now - 86_300);
    put_json(&host, AUTHORITY_STATE, &issuer, &state).await.unwrap();
    let views = load_views(&host, &settings, now).await.unwrap();
    let mut cache = CacheRowMap::new();
    assert!(
        listed(
            &host,
            &settings,
            &views,
            &member,
            "int_1",
            ListedGuard { listed_by: None, from_secs: 0, until_secs: now + 100, now },
            &mut cache,
        )
        .await
        .unwrap(),
        "a valid member stays listed while the authority is fresh"
    );
    assert_eq!(
        listed_window_for(&host, &settings, &views, &member, "int_1", now).await.unwrap(),
        ((0, now + 100), Some(issuer))
    );
}

#[tokio::test]
async fn an_unsynced_cache_row_repairs_its_index_window() {
    let host = TestHost::default();
    let key = Identity::generate().unwrap();
    let issuer = member_did(&key);
    let member = "did:key:zMember".to_string();
    let evidence = MembershipEvidence {
        credentials: vec![signed_credential(&key, &issuer, &member, 2_000, 1_000)],
        ..Default::default()
    };
    let settings = test_settings(false, &[issuer.as_str()]);
    ensure_status_cache(&host).await.unwrap();
    let mut row = cache_row(&issuer, &member, evidence.clone(), 1_500);
    row.listed_windows_synced = false;
    put_json(&host, STATUS_CACHE, &cache_key(&issuer, &member), &row).await.unwrap();
    ensure_coll(&host, SEARCH_INDEX, &[]).await.unwrap();
    put_json(&host, SEARCH_INDEX, "row-id", &index_row_json(&member)).await.unwrap();
    let member_row =
        MemberStatusRow { member_did: member.clone(), evidence, updated_at_secs: 1_500 };
    let views = load_views(&host, &settings, 1_500).await.unwrap();
    store_member_row(&host, &settings, &views, &issuer, &member_row, 1_600, &mut None)
        .await
        .unwrap();
    let stored: CacheRow = serde_json::from_slice(&host.stored_rows(STATUS_CACHE)[0].1).unwrap();
    assert!(stored.listed_windows_synced);
    let index: Value = serde_json::from_slice(&host.stored_rows(SEARCH_INDEX)[0].1).unwrap();
    assert_eq!(index["listed_from_secs"], 0);
    assert_eq!(index["listed_until_secs"], 2_000);
}

#[tokio::test]
async fn a_failed_full_page_keeps_the_change_page_cursor_and_error() {
    let host = TestHost::default();
    host.set_caller_origin(CallerOrigin::Internal);
    host.set_service_id("did:key:zExchange");
    let now = clock::now_secs();
    host.set_now(now);
    let issuer = "did:key:zAuthority".to_string();
    let settings = test_settings(false, &[issuer.as_str()]);
    let authority = settings.policy.authorities[0].clone();
    let views = load_views(&host, &settings, now).await.unwrap();
    ensure_status_cache(&host).await.unwrap();
    let mut state = AuthorityState::new(&issuer, now);
    state.since_secs = 100;
    state.last_ok_secs = Some(now);
    state.last_full_secs = Some(now - 86_401);
    put_json(&host, AUTHORITY_STATE, &issuer, &state).await.unwrap();
    host.on_call("membership", "membership.changes", move |_params: String| {
        let out = MembershipChangesOutput {
            issuer_did: "did:key:zAuthority".to_string(),
            members: vec![MemberStatusRow {
                member_did: "did:key:zB".to_string(),
                evidence: MembershipEvidence::default(),
                updated_at_secs: 1_000,
            }],
            next: Some(MembershipChangesNext {
                since_secs: 1_000,
                after_member: Some("did:key:zB".to_string()),
            }),
            reload: false,
            answered_at_secs: 1_000,
        };
        Ok(serde_json::to_string(&out).unwrap())
    });
    let deadline = clock::now_ms() as u64 + 60_000;
    let raw = raw_change(&host, 100, None, state.page_limit).await;
    let change = apply_change_page(
        &host,
        &settings,
        &views,
        &authority,
        &mut state,
        PageAsk { limit: 100, since_secs: 100, after_member: None, deadline_ms: deadline },
        raw,
    )
    .await
    .unwrap();
    assert!(change.more);
    state = load_state(&host, &issuer).await.unwrap().unwrap();
    let raw = Result::<String, CallFailure>::Err(CallFailure::Answer(ProxyError::Transport(
        "full page failed".to_string(),
    )));
    let limit = state.page_limit;
    let full = apply_full_page(
        &host,
        &settings,
        &views,
        &authority,
        &mut state,
        PageAsk { limit, since_secs: 0, after_member: None, deadline_ms: deadline },
        raw,
    )
    .await
    .unwrap();
    assert!(full.failed);
    let saved = load_state(&host, &issuer).await.unwrap().unwrap();
    assert_eq!(saved.since_secs, 1_000);
    assert_eq!(saved.after_member.as_deref(), Some("did:key:zB"));
    assert_eq!(saved.last_error.as_deref(), Some("refused"));
    assert!(saved.full_read_started_secs.is_some());
}

#[tokio::test]
async fn publish_time_read_leaves_windows_unsynced_until_the_feed_rewrites_them() {
    let host = TestHost::default();
    host.set_caller_origin(CallerOrigin::Internal);
    let key = Identity::generate().unwrap();
    let issuer = member_did(&key);
    let member = "did:key:zMember".to_string();
    let old_evidence = MembershipEvidence {
        credentials: vec![signed_credential(&key, &issuer, &member, 2_000, 1_000)],
        ..Default::default()
    };
    let new_evidence = MembershipEvidence {
        credentials: vec![signed_credential(&key, &issuer, &member, 9_000, 1_000)],
        ..Default::default()
    };
    let settings = test_settings(false, &[issuer.as_str()]);
    let authority = settings.policy.authorities[0].clone();
    ensure_status_cache(&host).await.unwrap();
    put_json(
        &host,
        STATUS_CACHE,
        &cache_key(&issuer, &member),
        &cache_row(&issuer, &member, old_evidence, 1_000),
    )
    .await
    .unwrap();
    ensure_coll(&host, SEARCH_INDEX, &[]).await.unwrap();
    let mut index = index_row_json(&member);
    index["listed_from_secs"] = json!(0);
    index["listed_until_secs"] = json!(2_000);
    put_json(&host, SEARCH_INDEX, "row-id", &index).await.unwrap();

    let issuer_for_call = issuer.clone();
    let member_for_call = member.clone();
    let answer = new_evidence.clone();
    let host_for_call = host.clone();
    host_for_call.on_call("membership", "membership.status", move |_params: String| {
        let out = StatusOutput {
            issuer_did: Some(issuer_for_call.clone()),
            member_did: member_for_call.clone(),
            evidence: answer.clone(),
            answered_at_secs: 5_000,
        };
        Ok(serde_json::to_string(&out).unwrap())
    });
    let read = read_member_status(&host, &authority, Some(&issuer), &member, 6_000).await.unwrap();
    assert_eq!(read, Some(new_evidence.clone()));
    let stored: CacheRow = serde_json::from_slice(&host.stored_rows(STATUS_CACHE)[0].1).unwrap();
    assert!(!stored.listed_windows_synced, "publish-time read must leave windows unsynced");

    let member_row = MemberStatusRow {
        member_did: member.clone(),
        evidence: new_evidence,
        updated_at_secs: 5_000,
    };
    let views = load_views(&host, &settings, 6_000).await.unwrap();
    store_member_row(&host, &settings, &views, &issuer, &member_row, 6_000, &mut None)
        .await
        .unwrap();
    let stored: CacheRow = serde_json::from_slice(&host.stored_rows(STATUS_CACHE)[0].1).unwrap();
    assert!(stored.listed_windows_synced);
    let index: Value = serde_json::from_slice(&host.stored_rows(SEARCH_INDEX)[0].1).unwrap();
    assert_eq!(index["listed_until_secs"], 9_000);
}

#[tokio::test]
async fn a_failed_change_page_store_keeps_state_and_error() {
    let host = TestHost::default();
    host.set_caller_origin(CallerOrigin::Internal);
    host.set_service_id("did:key:zExchange");
    let now = clock::now_secs();
    host.set_now(now);
    let issuer = "did:key:zAuthority".to_string();
    let settings = test_settings(false, &[issuer.as_str()]);
    let authority = settings.policy.authorities[0].clone();
    let views = load_views(&host, &settings, now).await.unwrap();
    ensure_status_cache(&host).await.unwrap();
    let mut state = AuthorityState::new(&issuer, now);
    state.since_secs = 100;
    state.last_full_secs = Some(now);
    put_json(&host, AUTHORITY_STATE, &issuer, &state).await.unwrap();
    host.on_call("membership", "membership.changes", move |_params: String| {
        let out = MembershipChangesOutput {
            issuer_did: "did:key:zAuthority".to_string(),
            members: vec![MemberStatusRow {
                member_did: "did:key:zB".to_string(),
                evidence: MembershipEvidence::default(),
                updated_at_secs: 1_000,
            }],
            next: Some(MembershipChangesNext {
                since_secs: 1_000,
                after_member: Some("did:key:zB".to_string()),
            }),
            reload: false,
            answered_at_secs: 1_000,
        };
        Ok(serde_json::to_string(&out).unwrap())
    });
    let raw = raw_change(&host, 100, None, state.page_limit).await;
    host.fail_write(STATUS_CACHE, "*");
    let deadline = clock::now_ms() as u64 + 60_000;
    let outcome = apply_change_page(
        &host,
        &settings,
        &views,
        &authority,
        &mut state,
        PageAsk { limit: 100, since_secs: 100, after_member: None, deadline_ms: deadline },
        raw,
    )
    .await
    .unwrap();
    assert!(outcome.failed);
    let saved = load_state(&host, &issuer).await.unwrap().unwrap();
    assert!(saved.last_ok_secs.is_some());
    assert_eq!(saved.last_error.as_deref(), Some("store-failed"));
}

#[tokio::test]
async fn a_failed_reload_page_store_keeps_error_and_started_full_read() {
    let host = TestHost::default();
    host.set_caller_origin(CallerOrigin::Internal);
    host.set_service_id("did:key:zExchange");
    let now = clock::now_secs();
    host.set_now(now);
    let issuer = "did:key:zAuthority".to_string();
    let settings = test_settings(false, &[issuer.as_str()]);
    let authority = settings.policy.authorities[0].clone();
    let views = load_views(&host, &settings, now).await.unwrap();
    ensure_status_cache(&host).await.unwrap();
    let mut state = AuthorityState::new(&issuer, now);
    state.since_secs = 100;
    state.last_full_secs = Some(now);
    put_json(&host, AUTHORITY_STATE, &issuer, &state).await.unwrap();
    host.on_call("membership", "membership.changes", move |_params: String| {
        let out = MembershipChangesOutput {
            issuer_did: "did:key:zAuthority".to_string(),
            members: vec![MemberStatusRow {
                member_did: "did:key:zB".to_string(),
                evidence: MembershipEvidence::default(),
                updated_at_secs: 1_000,
            }],
            next: None,
            reload: true,
            answered_at_secs: 1_000,
        };
        Ok(serde_json::to_string(&out).unwrap())
    });
    let raw = raw_change(&host, 100, None, state.page_limit).await;
    host.fail_write(STATUS_CACHE, "*");
    let deadline = clock::now_ms() as u64 + 60_000;
    let outcome = apply_change_page(
        &host,
        &settings,
        &views,
        &authority,
        &mut state,
        PageAsk { limit: 100, since_secs: 100, after_member: None, deadline_ms: deadline },
        raw,
    )
    .await
    .unwrap();
    assert!(outcome.failed);
    let saved = load_state(&host, &issuer).await.unwrap().unwrap();
    assert_eq!(saved.since_secs, 940);
    assert!(saved.full_read_started_secs.is_some());
    assert_eq!(saved.last_error.as_deref(), Some("store-failed"));
}
