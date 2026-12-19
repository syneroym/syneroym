mod withdrawals;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use serde_json::{Value, json};
use syneroym_app_host::types::{
    proxy::{CallTarget, ProxyError},
    signing::SigningIdentity,
};
use syneroym_roym_core::{
    clock,
    exchange::FAILED_AUTHORITY_RETRY_SECS,
    membership::MembershipEvidence,
    method::{
        exchange::ExchangeSettings,
        membership::{MemberStatusRow, MembershipChangesNext, MembershipChangesOutput},
    },
    testing::{HostCallKind, LoggedHostCall, TestHost},
};

use super::{drive_until, rounds};
use crate::app::{
    AUTHORITY_STATE, NODE_STATE, SETTINGS, SETTINGS_KEY, STATUS_CACHE, ensure_coll, get_json,
    put_json,
    status_cache::{AuthorityState, CacheRow, cache_key, ensure_status_cache, load_state},
};

const OWNER: &str = "did:key:zOwner";

fn settings_for(authorities: &[(&str, &str)]) -> ExchangeSettings {
    let authorities: Vec<Value> = authorities
        .iter()
        .map(|(address, issuer)| {
            json!({ "address": address, "issuer_did": issuer, "label": "Guild" })
        })
        .collect();
    serde_json::from_value(json!({
        "name": "Guild", "rules": "r", "area": [], "categories": ["gardening"],
        "support_contact": "s@example.org", "dispute_path": "d",
        "retention_secs": 2_592_000,
        "publication_limits": { "window_secs": 86400, "max_per_window": 20 },
        "policy": { "mode": "members", "authorities": authorities },
        "status_cache_secs": 900,
    }))
    .unwrap()
}

async fn host_with(settings: &ExchangeSettings) -> TestHost {
    let host = TestHost::default();
    ensure_coll(&host, SETTINGS, &[]).await.unwrap();
    put_json(&host, SETTINGS, SETTINGS_KEY, settings).await.unwrap();
    ensure_status_cache(&host).await.unwrap();
    host
}

fn answering(host: &TestHost, service: &str, issuer: &str, members: Vec<MemberStatusRow>) {
    let issuer = issuer.to_string();
    host.on_call(service, "membership.changes", move |_params: String| {
        let out = MembershipChangesOutput {
            issuer_did: issuer.clone(),
            members: members.clone(),
            next: None,
            reload: false,
            answered_at_secs: clock::now_secs(),
        };
        Ok(serde_json::to_string(&out).unwrap())
    });
}

fn failing(host: &TestHost, service: &str) {
    host.on_call(service, "membership.changes", |_params: String| {
        Err(ProxyError::Internal("unreachable".to_string()))
    });
}

fn deadline() -> u64 {
    clock::now_ms() as u64 + 60_000
}

async fn rotation_of(host: &TestHost) -> u32 {
    let row: Option<Value> = get_json(host, NODE_STATE, "feed_rotation").await.unwrap();
    row.map(|row| row["rotation"].as_u64().unwrap() as u32).unwrap_or(0)
}

/// The addresses of the calls of one host call, in the order they were sent.
fn addresses(call: &LoggedHostCall) -> Vec<String> {
    call.calls
        .iter()
        .map(|c| match &c.target {
            CallTarget::Service(address) | CallTarget::Dependency(address) => address.clone(),
        })
        .collect()
}

#[tokio::test]
async fn a_failing_authority_does_not_stop_the_next_and_the_rotation_advances() {
    let settings = settings_for(&[("zAddrA", "zIssuerA"), ("zAddrB", "zIssuerB")]);
    let host = host_with(&settings).await;
    failing(&host, "zAddrA");
    answering(&host, "zAddrB", "zIssuerB", Vec::new());

    let out = drive_until(&host, deadline()).await.unwrap();
    assert!(!out.again, "a failed authority never sets again");
    let failed = load_state(&host, "zIssuerA").await.unwrap().unwrap();
    assert!(failed.last_error.is_some());
    assert_eq!(failed.last_ok_secs, None);
    let stored = load_state(&host, "zIssuerB").await.unwrap().unwrap();
    assert!(stored.last_ok_secs.is_some(), "the second authority was still read");
    assert_eq!(rotation_of(&host).await, 1);
}

#[tokio::test]
async fn the_first_authority_changes_with_each_drive() {
    let settings =
        settings_for(&[("zAddrA", "zIssuerA"), ("zAddrB", "zIssuerB"), ("zAddrC", "zIssuerC")]);
    let host = host_with(&settings).await;
    for (address, issuer) in
        [("zAddrA", "zIssuerA"), ("zAddrB", "zIssuerB"), ("zAddrC", "zIssuerC")]
    {
        answering(&host, address, issuer, Vec::new());
    }
    let mut firsts = Vec::new();
    for _ in 0..3 {
        for issuer in ["zIssuerA", "zIssuerB", "zIssuerC"] {
            host.remove_storage_row(AUTHORITY_STATE, issuer);
        }
        let seen = host.call_log().len();
        drive_until(&host, deadline()).await.unwrap();
        let log = host.call_log();
        let batch = log[seen..].iter().find(|c| c.kind == HostCallKind::Batch(3)).unwrap();
        firsts.push(addresses(batch)[0].clone());
    }
    assert_eq!(firsts, vec!["zAddrA", "zAddrB", "zAddrC"]);
}

#[tokio::test]
async fn a_whole_batch_busy_answer_falls_back_to_plain_calls() {
    let settings = settings_for(&[("zAddrA", "zIssuerA"), ("zAddrB", "zIssuerB")]);
    let host = host_with(&settings).await;
    answering(&host, "zAddrA", "zIssuerA", Vec::new());
    answering(&host, "zAddrB", "zIssuerB", Vec::new());
    host.fail_call_all(ProxyError::Internal("call-all busy: try again".to_string()));

    drive_until(&host, deadline()).await.unwrap();
    let kinds: Vec<HostCallKind> = host.call_log().iter().map(|c| c.kind).collect();
    assert_eq!(kinds, vec![HostCallKind::Batch(2), HostCallKind::Single, HostCallKind::Single]);
    for issuer in ["zIssuerA", "zIssuerB"] {
        let state = load_state(&host, issuer).await.unwrap().unwrap();
        assert!(state.last_ok_secs.is_some(), "{issuer} was read by a plain call");
    }
}

#[tokio::test]
async fn the_own_authority_is_called_alone_before_the_remote_batch() {
    let settings =
        settings_for(&[("zAddrOwn", OWNER), ("zAddrA", "zIssuerA"), ("zAddrB", "zIssuerB")]);
    let host = host_with(&settings).await;
    host.set_signing_id(SigningIdentity {
        signing_did: "did:key:zSigning".to_string(),
        pubkey_hex: String::new(),
        owner_did: Some(OWNER.to_string()),
    });
    answering(&host, "membership", OWNER, Vec::new());
    answering(&host, "zAddrA", "zIssuerA", Vec::new());
    answering(&host, "zAddrB", "zIssuerB", Vec::new());

    drive_until(&host, deadline()).await.unwrap();
    let log = host.call_log();
    let batch_at = log.iter().position(|c| c.kind == HostCallKind::Batch(2)).unwrap();
    assert!(batch_at > 0, "the own authority is read before the batch");
    for call in &log[..batch_at] {
        assert_eq!(call.kind, HostCallKind::Single);
        assert_eq!(addresses(call), vec!["membership"]);
    }
    assert_eq!(log.len(), batch_at + 1, "the own authority is not in the remote batch");
}

#[tokio::test]
async fn a_failed_authority_is_not_called_again_in_the_same_or_the_next_drive() {
    let settings = settings_for(&[("zAddrA", "zIssuerA"), ("zAddrB", "zIssuerB")]);
    let host = host_with(&settings).await;
    failing(&host, "zAddrA");
    let b_calls = Arc::new(AtomicUsize::new(0));
    let b_counter = b_calls.clone();
    host.on_call("zAddrB", "membership.changes", move |_params: String| {
        let call = b_counter.fetch_add(1, Ordering::SeqCst);
        let now = clock::now_secs();
        let out = if call == 0 {
            MembershipChangesOutput {
                issuer_did: "zIssuerB".to_string(),
                members: vec![MemberStatusRow {
                    member_did: "did:key:zMember".to_string(),
                    evidence: MembershipEvidence::default(),
                    updated_at_secs: now,
                }],
                next: Some(MembershipChangesNext {
                    since_secs: now,
                    after_member: Some("did:key:zMember".to_string()),
                }),
                reload: false,
                answered_at_secs: now,
            }
        } else {
            MembershipChangesOutput {
                issuer_did: "zIssuerB".to_string(),
                members: Vec::new(),
                next: None,
                reload: false,
                answered_at_secs: now,
            }
        };
        Ok(serde_json::to_string(&out).unwrap())
    });

    let out = drive_until(&host, deadline()).await.unwrap();
    assert!(!out.again, "{out:?}");
    let calls_to = |service: &str| {
        host.call_log()
            .iter()
            .flat_map(|call| call.calls.iter())
            .filter(|call| match &call.target {
                CallTarget::Service(address) | CallTarget::Dependency(address) => {
                    address == service
                }
            })
            .count()
    };
    assert_eq!(calls_to("zAddrA"), 1, "the failed authority is tried once in the drive");
    assert_eq!(b_calls.load(Ordering::SeqCst), 2, "the working authority still made progress");

    drive_until(&host, deadline()).await.unwrap();
    assert_eq!(calls_to("zAddrA"), 1, "the next drive right away leaves it alone");

    let mut state = load_state(&host, "zIssuerA").await.unwrap().unwrap();
    let now = clock::now_secs();
    state.last_ok_secs = Some(now);
    state.last_full_secs = Some(now);
    state.full_read_started_secs = Some(now);
    state.last_error_secs = Some(now.saturating_sub(FAILED_AUTHORITY_RETRY_SECS + 1));
    put_json(&host, AUTHORITY_STATE, "zIssuerA", &state).await.unwrap();
    drive_until(&host, deadline()).await.unwrap();
    assert_eq!(calls_to("zAddrA"), 2, "after the retry wait it is tried again");
}

#[tokio::test]
async fn an_authority_that_left_the_policy_loses_its_rows_and_state() {
    let settings = settings_for(&[("zAddrA", "zIssuerA")]);
    let host = host_with(&settings).await;
    answering(&host, "zAddrA", "zIssuerA", Vec::new());
    let now = clock::now_secs();
    put_json(&host, AUTHORITY_STATE, "zGone", &AuthorityState::new("zAddrGone", now))
        .await
        .unwrap();
    let row = CacheRow {
        issuer_did: "zGone".to_string(),
        member_did: "did:key:zM".to_string(),
        evidence: MembershipEvidence::default(),
        authority_updated_at_secs: now,
        read_at_secs: now,
        listed_windows_synced: true,
        valid_from_secs: 0,
        valid_until_secs: 0,
        intent_suspensions: Vec::new(),
    };
    put_json(&host, STATUS_CACHE, &cache_key("zGone", "did:key:zM"), &row).await.unwrap();

    rounds::remove_dropped_authorities(&host, &settings).await.unwrap();
    assert!(load_state(&host, "zGone").await.unwrap().is_none());
    assert!(host.stored_rows(STATUS_CACHE).is_empty());
}
