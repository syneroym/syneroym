use serde_json::{Value, json};
use syneroym_app_host::types::{
    invocation::CallerOrigin,
    proxy::{CallRequest, CallTarget, ProxyError},
};
use syneroym_roym_core::{
    clock,
    exchange::MAX_FEED_ANSWER_BYTES,
    membership::MembershipEvidence,
    method::membership::{
        MemberStatusRow, MembershipChangesOutput, MembershipInfoOutput, StatusOutput,
    },
    testing::{HostCallKind, TestHost},
};

use super::test_settings;
use crate::app::{
    AUTHORITY_STATE, STATUS_CACHE,
    status_cache::{
        batch::{
            AnswerError, CallFailure, answer_error_code, call_many, check_issuer, membership_call,
            parse_membership_answer,
        },
        ensure_status_cache, load_state,
    },
};

fn request(n: usize) -> CallRequest {
    membership_call(
        CallTarget::Dependency("membership".to_string()),
        "membership.info",
        json!({ "n": n }),
    )
}

#[tokio::test]
async fn call_many_runs_none_one_or_three_calls() {
    let host = TestHost::default();
    assert!(call_many(&host, vec![]).await.is_empty());
    assert!(host.call_log().is_empty());

    host.on_call("membership", "membership.info", |_| Ok(json!({ "result": {} }).to_string()));
    let one = call_many(&host, vec![request(0)]).await;
    assert_eq!(one.len(), 1);
    let log = host.call_log();
    assert_eq!(log.len(), 1);
    assert_eq!(log[0].kind, HostCallKind::Single);

    let three = call_many(&host, vec![request(0), request(1), request(2)]).await;
    assert_eq!(three.len(), 3);
    assert!(three.iter().all(Result::is_ok));
    let log = host.call_log();
    assert_eq!(log.len(), 2);
    assert_eq!(log[1].kind, HostCallKind::Batch(3));
}

#[tokio::test]
async fn a_whole_batch_failure_fills_every_slot() {
    let host = TestHost::default();
    host.fail_call_all(ProxyError::Internal("call-all busy: try again".to_string()));
    let busy = call_many(&host, vec![request(0), request(1), request(2)]).await;
    assert_eq!(busy.len(), 3);
    assert!(busy.iter().all(|r| matches!(r, Err(CallFailure::BatchBusy))));

    host.fail_call_all(ProxyError::UnsupportedTarget(
        "call-all takes at most 2 calls, got 3".to_string(),
    ));
    let too_many = call_many(&host, vec![request(0), request(1), request(2)]).await;
    assert_eq!(too_many.len(), 3);
    assert!(too_many.iter().all(|r| matches!(r, Err(CallFailure::BatchTooMany))));
}

fn error_raw(code: i64, data: Value) -> String {
    json!({ "error": { "code": code, "message": "m", "data": data } }).to_string()
}

#[test]
fn answer_faults_map_to_code_words() {
    let large = "x".repeat(MAX_FEED_ANSWER_BYTES + 1);
    let too_large =
        parse_membership_answer::<MembershipChangesOutput>(&large, MAX_FEED_ANSWER_BYTES)
            .unwrap_err();
    assert_eq!(answer_error_code(&too_large), "answer-too-large");
    assert!(matches!(too_large, AnswerError::TooLarge));

    let bad_json =
        parse_membership_answer::<MembershipChangesOutput>("not json", 1024).unwrap_err();
    assert_eq!(answer_error_code(&bad_json), "bad-answer");

    let not_reader =
        parse_membership_answer::<MembershipChangesOutput>(&error_raw(-32013, json!({})), 1024)
            .unwrap_err();
    assert_eq!(answer_error_code(&not_reader), "not-a-reader");

    let no_authority = parse_membership_answer::<MembershipChangesOutput>(
        &error_raw(-32602, json!({ "code": "no-authority" })),
        1024,
    )
    .unwrap_err();
    assert_eq!(answer_error_code(&no_authority), "no-authority");

    let missing_issuer = json!({
        "result": {
            "members": [],
            "reload": false,
            "answered_at_secs": 1
        }
    })
    .to_string();
    let missing =
        parse_membership_answer::<MembershipChangesOutput>(&missing_issuer, 1024).unwrap_err();
    assert_eq!(answer_error_code(&missing), "bad-answer");
}

#[test]
fn optional_issuer_absence_is_an_issuer_mismatch() {
    let status: StatusOutput = parse_membership_answer(
        &json!({
            "result": { "member_did": "did:key:zM", "answered_at_secs": 1 }
        })
        .to_string(),
        1024,
    )
    .unwrap();
    assert_eq!(
        check_issuer(status.issuer_did.as_deref(), "did:key:zAuthority"),
        Err("issuer-mismatch")
    );
    let info: MembershipInfoOutput = parse_membership_answer(
        &json!({
            "result": { "name": "Guild", "member_count": 0 }
        })
        .to_string(),
        1024,
    )
    .unwrap();
    assert_eq!(
        check_issuer(info.issuer_did.as_deref(), "did:key:zAuthority"),
        Err("issuer-mismatch")
    );
    assert_eq!(check_issuer(Some("did:key:zOther"), "did:key:zAuthority"), Err("issuer-mismatch"));
    assert_eq!(check_issuer(Some("did:key:zAuthority"), "did:key:zAuthority"), Ok(()));
}

#[tokio::test]
async fn another_issuer_stores_no_row_and_writes_the_issuer_word() {
    let host = TestHost::default();
    host.set_caller_origin(CallerOrigin::Internal);
    host.set_service_id("did:key:zExchange");
    let now = clock::now_secs();
    host.set_now(now);
    let issuer = "did:key:zAuthority".to_string();
    let settings = test_settings(false, &[issuer.as_str()]);
    let authority = settings.policy.authorities[0].clone();
    let views = super::super::load_views(&host, &settings, now).await.unwrap();
    ensure_status_cache(&host).await.unwrap();
    host.on_call("membership", "membership.changes", move |_params: String| {
        let out = MembershipChangesOutput {
            issuer_did: "did:key:zOther".to_string(),
            members: vec![MemberStatusRow {
                member_did: "did:key:zMember".to_string(),
                evidence: MembershipEvidence::default(),
                updated_at_secs: now.saturating_sub(10),
            }],
            next: None,
            reload: false,
            answered_at_secs: now.saturating_sub(10),
        };
        Ok(serde_json::to_string(&out).unwrap())
    });
    let request = membership_call(
        CallTarget::Dependency("membership".to_string()),
        "membership.changes",
        json!({ "since_secs": 0, "after_member": null, "limit": 100 }),
    );
    let mut results = call_many(&host, vec![request]).await;
    let raw = results.pop().unwrap_or(Err(CallFailure::BatchBusy));
    let mut state = crate::app::status_cache::AuthorityState::new(&authority.address, now);
    let outcome = crate::app::status_cache::apply_initial_page(
        &host,
        &settings,
        &views,
        &authority,
        &mut state,
        crate::app::status_cache::PageAsk {
            limit: 100,
            since_secs: 0,
            after_member: None,
            deadline_ms: clock::now_ms() as u64 + 60_000,
        },
        raw,
    )
    .await
    .unwrap();
    assert!(outcome.failed);
    assert!(host.stored_rows(STATUS_CACHE).is_empty());
    let saved = load_state(&host, &issuer).await.unwrap().expect("state written with the fault");
    assert_eq!(saved.last_error.as_deref(), Some("issuer-mismatch"));
    assert_eq!(host.stored_rows(AUTHORITY_STATE).len(), 1);
}
