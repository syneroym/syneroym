use syneroym_app_host::types::proxy::ProxyError;
use syneroym_roym_core::{
    clock, exchange::STATUS_STALE_SECS, method::membership::MembershipChangesOutput,
    testing::TestHost,
};

use super::test_settings;
use crate::app::{
    AUTHORITY_STATE,
    status_cache::{
        AuthorityState, PageAsk, apply_change_page, apply_initial_page,
        batch::CallFailure,
        ensure_status_cache, load_state, put_json,
        stale::{is_stale, load_views, refresh_staleness},
    },
};

const CACHE_SECS: u64 = 900;

fn state_answered(at: u64) -> AuthorityState {
    let mut state = AuthorityState::new("did:key:zAuthority", 0);
    state.first_seen_secs = None;
    state.last_ok_secs = Some(at);
    state
}

#[test]
fn no_state_is_never_stale() {
    assert!(!is_stale(None, 10 * STATUS_STALE_SECS, CACHE_SECS));
}

#[test]
fn an_answer_older_than_a_day_is_stale_and_a_day_exactly_is_not() {
    let now = 1_000_000u64;
    let at_limit = state_answered(now - STATUS_STALE_SECS);
    assert!(!is_stale(Some(&at_limit), now, CACHE_SECS));
    let past_limit = state_answered(now - STATUS_STALE_SECS - 1);
    assert!(is_stale(Some(&past_limit), now, CACHE_SECS));
}

#[test]
fn an_authority_that_never_answered_counts_from_first_seen() {
    let now = 1_000_000u64;
    let mut state = AuthorityState::new("did:key:zAuthority", now - STATUS_STALE_SECS);
    assert!(!is_stale(Some(&state), now, CACHE_SECS));
    state.first_seen_secs = Some(now - STATUS_STALE_SECS - 1);
    assert!(is_stale(Some(&state), now, CACHE_SECS));
}

#[test]
fn a_cache_time_near_a_day_uses_twice_the_cache_time_as_the_limit() {
    let now = 10_000_000u64;
    let cache_secs = STATUS_STALE_SECS - 60;
    let limit = cache_secs * 2;
    let inside = state_answered(now - limit);
    assert!(!is_stale(Some(&inside), now, cache_secs));
    let outside = state_answered(now - limit - 1);
    assert!(is_stale(Some(&outside), now, cache_secs));
}

#[tokio::test]
async fn a_first_failed_call_still_saves_first_seen_and_goes_stale_a_day_later() {
    let host = TestHost::default();
    let settings = test_settings(false, &["did:key:zAuthority"]);
    let authority = settings.policy.authorities[0].clone();
    ensure_status_cache(&host).await.unwrap();
    let start = clock::now_secs();
    let mut state = AuthorityState::new(&authority.address, start);
    let views = load_views(&host, &settings, start).await.unwrap();
    let ask = PageAsk { limit: 100, since_secs: 0, after_member: None, deadline_ms: u64::MAX };
    let outcome = apply_initial_page(
        &host,
        &settings,
        &views,
        &authority,
        &mut state,
        ask,
        Err(CallFailure::Answer(ProxyError::TimedOut)),
    )
    .await
    .unwrap();
    assert!(outcome.failed);
    let saved = load_state(&host, &authority.issuer_did).await.unwrap().unwrap();
    assert_eq!(saved.first_seen_secs, Some(start));
    assert_eq!(saved.last_ok_secs, None);
    assert!(saved.last_error.is_some());

    let later = start + STATUS_STALE_SECS + 1;
    assert!(is_stale(Some(&saved), later, CACHE_SECS));
    assert!(!is_stale(Some(&saved), start + STATUS_STALE_SECS, CACHE_SECS));
}

#[tokio::test]
async fn a_state_with_no_times_gets_first_seen_instead_of_staying_fresh() {
    let host = TestHost::default();
    let settings = test_settings(false, &["did:key:zAuthority"]);
    ensure_status_cache(&host).await.unwrap();
    let mut state = AuthorityState::new("did:key:zAuthority", 0);
    state.first_seen_secs = None;
    put_json(&host, AUTHORITY_STATE, "did:key:zAuthority", &state).await.unwrap();
    let now = clock::now_secs();
    assert!(!refresh_staleness(&host, &settings, now).await.unwrap());
    let saved = load_state(&host, "did:key:zAuthority").await.unwrap().unwrap();
    assert_eq!(saved.first_seen_secs, Some(now));
    assert!(!saved.stale);
}

#[tokio::test]
async fn an_answer_clears_the_stale_flag_and_a_flip_starts_the_window_rewrite() {
    let host = TestHost::default();
    let issuer = "did:key:zAuthority".to_string();
    let settings = test_settings(false, &[issuer.as_str()]);
    let authority = settings.policy.authorities[0].clone();
    ensure_status_cache(&host).await.unwrap();
    let now = clock::now_secs();
    let old = state_answered(now - STATUS_STALE_SECS - 5);
    put_json(&host, AUTHORITY_STATE, &issuer, &old).await.unwrap();

    assert!(refresh_staleness(&host, &settings, now).await.unwrap());
    let flagged = load_state(&host, &issuer).await.unwrap().unwrap();
    assert!(flagged.stale);
    assert!(!refresh_staleness(&host, &settings, now).await.unwrap(), "no second flip");

    let answer = MembershipChangesOutput {
        issuer_did: issuer.clone(),
        members: Vec::new(),
        next: None,
        reload: false,
        answered_at_secs: now,
    };
    let views = load_views(&host, &settings, now).await.unwrap();
    let mut state = flagged;
    let ask = PageAsk { limit: 100, since_secs: 0, after_member: None, deadline_ms: u64::MAX };
    let outcome = apply_change_page(
        &host,
        &settings,
        &views,
        &authority,
        &mut state,
        ask,
        Ok(serde_json::json!({ "result": answer }).to_string()),
    )
    .await
    .unwrap();
    assert!(!outcome.failed);
    assert!(refresh_staleness(&host, &settings, clock::now_secs()).await.unwrap());
    let cleared = load_state(&host, &issuer).await.unwrap().unwrap();
    assert!(!cleared.stale);
}
