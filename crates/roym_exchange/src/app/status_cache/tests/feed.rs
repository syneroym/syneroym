use serde_json::json;
use syneroym_app_host::types::proxy::ProxyError;
use syneroym_roym_core::{
    clock,
    exchange::{
        FEED_PAGE_LIMIT, MAX_CACHE_ROWS_PER_AUTHORITY, MAX_FEED_ANSWER_BYTES,
        MAX_FEED_MEMBERS_PER_PASS, MIN_FEED_PAGE_LIMIT,
    },
    membership::MembershipEvidence,
    method::{
        exchange::ExchangeSettings,
        membership::{MemberStatusRow, MembershipChangesNext, MembershipChangesOutput},
    },
    testing::TestHost,
};

use super::{cache_row, test_settings};
use crate::app::{
    AUTHORITY_STATE, STATUS_CACHE,
    status_cache::{
        AuthorityState, PageAsk, apply_change_page, apply_full_page, apply_initial_page,
        batch::CallFailure, cache_key, change_due, change_request, ensure_status_cache, load_state,
        load_views, put_json,
    },
};

const ISSUER: &str = "did:key:zAuthority";

fn member(did: &str, updated_at_secs: u64, evidence: MembershipEvidence) -> MemberStatusRow {
    MemberStatusRow { member_did: did.to_string(), evidence, updated_at_secs }
}

fn answer(
    members: Vec<MemberStatusRow>,
    next: Option<MembershipChangesNext>,
) -> Result<String, CallFailure> {
    let out = MembershipChangesOutput {
        issuer_did: ISSUER.to_string(),
        members,
        next,
        reload: false,
        answered_at_secs: clock::now_secs(),
    };
    Ok(json!({ "result": out }).to_string())
}

fn timed_out() -> Result<String, CallFailure> {
    Err(CallFailure::Answer(ProxyError::TimedOut))
}

struct Fixture {
    host: TestHost,
    settings: ExchangeSettings,
}

impl Fixture {
    async fn new() -> Self {
        let host = TestHost::default();
        ensure_status_cache(&host).await.unwrap();
        Self { host, settings: test_settings(false, &[ISSUER]) }
    }

    /// Applies one change page and returns `(more, failed)`.
    async fn apply(
        &self,
        state: &mut AuthorityState,
        raw: Result<String, CallFailure>,
    ) -> (bool, bool) {
        let views = load_views(&self.host, &self.settings, clock::now_secs()).await.unwrap();
        let authority = &self.settings.policy.authorities[0];
        let (since_secs, after, limit) = change_request(state);
        let ask =
            PageAsk { limit, since_secs, after_member: after.as_deref(), deadline_ms: u64::MAX };
        let outcome =
            apply_change_page(&self.host, &self.settings, &views, authority, state, ask, raw)
                .await
                .unwrap();
        (outcome.more, outcome.failed)
    }

    fn cache_rows(&self) -> usize {
        self.host.stored_rows(STATUS_CACHE).len()
    }
}

fn fresh_state() -> AuthorityState {
    let mut state = AuthorityState::new(ISSUER, clock::now_secs());
    state.last_full_secs = Some(clock::now_secs());
    state
}

#[tokio::test]
async fn the_page_limit_halves_on_timeouts_and_climbs_back_on_success() {
    let fixture = Fixture::new().await;
    let mut state = fresh_state();
    let mut sent = Vec::new();
    for _ in 0..2 {
        sent.push(change_request(&state).2);
        let (_, failed) = fixture.apply(&mut state, timed_out()).await;
        assert!(failed);
    }
    assert_eq!(sent, vec![FEED_PAGE_LIMIT, FEED_PAGE_LIMIT / 2]);
    assert_eq!(state.page_limit, FEED_PAGE_LIMIT / 4);
    assert_eq!(state.last_error.as_deref(), Some("timed-out"));

    // The handler now answers for the limit of 25 that is sent.
    assert_eq!(change_request(&state).2, 25);
    let rows = vec![member("did:key:zA", 10, MembershipEvidence::default())];
    let (_, failed) = fixture.apply(&mut state, answer(rows, None)).await;
    assert!(!failed);
    assert_eq!(state.page_limit, 50);
    assert_eq!(state.last_error, None);
    fixture.apply(&mut state, answer(Vec::new(), None)).await;
    assert_eq!(state.page_limit, FEED_PAGE_LIMIT);
    fixture.apply(&mut state, answer(Vec::new(), None)).await;
    assert_eq!(state.page_limit, FEED_PAGE_LIMIT, "never above the top limit");
}

#[tokio::test]
async fn the_page_limit_never_falls_below_the_minimum() {
    let fixture = Fixture::new().await;
    let mut state = fresh_state();
    for _ in 0..8 {
        fixture.apply(&mut state, timed_out()).await;
    }
    assert_eq!(state.page_limit, MIN_FEED_PAGE_LIMIT);
}

async fn assert_refused_and_stored_nothing(
    fixture: &Fixture,
    state: &mut AuthorityState,
    raw: Result<String, CallFailure>,
    code: &str,
) {
    let before = fixture.cache_rows();
    let (more, failed) = fixture.apply(state, raw).await;
    assert!(failed, "{code}: the page is refused");
    assert!(!more, "{code}: a refused page asks for no more work");
    assert_eq!(state.last_error.as_deref(), Some(code));
    let saved = load_state(&fixture.host, ISSUER).await.unwrap().unwrap();
    assert_eq!(saved.last_error.as_deref(), Some(code));
    assert_eq!(fixture.cache_rows(), before, "{code}: nothing is stored");
}

fn evidence_with_credentials(count: usize) -> MembershipEvidence {
    MembershipEvidence { credentials: vec!["{}".to_string(); count], ..Default::default() }
}

#[tokio::test]
async fn a_hostile_feed_page_is_refused_with_a_code_word_and_stores_nothing() {
    let fixture = Fixture::new().await;
    let mut state = fresh_state();
    state.since_secs = 100;
    state.after_member = Some("did:key:zB".to_string());
    put_json(&fixture.host, AUTHORITY_STATE, ISSUER, &state).await.unwrap();

    let oversize = json!({ "result": { "pad": "x".repeat(MAX_FEED_ANSWER_BYTES) } }).to_string();
    assert_refused_and_stored_nothing(&fixture, &mut state, Ok(oversize), "answer-too-large").await;

    let repeating = answer(
        Vec::new(),
        Some(MembershipChangesNext {
            since_secs: 100,
            after_member: Some("did:key:zB".to_string()),
        }),
    );
    assert_refused_and_stored_nothing(&fixture, &mut state, repeating, "bad-answer").await;

    let limit = change_request(&state).2 as usize;
    let too_many: Vec<MemberStatusRow> = (0..=limit)
        .map(|i| member(&format!("did:key:zM{i:04}"), 200, MembershipEvidence::default()))
        .collect();
    assert_refused_and_stored_nothing(&fixture, &mut state, answer(too_many, None), "bad-answer")
        .await;

    let heavy = vec![member("did:key:zHeavy", 200, evidence_with_credentials(5))];
    assert_refused_and_stored_nothing(&fixture, &mut state, answer(heavy, None), "bad-answer")
        .await;

    let future = clock::now_secs() + 10 * 86_400;
    let ahead = vec![member("did:key:zAhead", future, MembershipEvidence::default())];
    assert_refused_and_stored_nothing(&fixture, &mut state, answer(ahead, None), "bad-answer")
        .await;
}

#[tokio::test]
async fn a_pass_at_its_member_bound_ends_and_starts_over_later() {
    let fixture = Fixture::new().await;
    let mut state = fresh_state();
    state.change_members = MAX_FEED_MEMBERS_PER_PASS;
    state.pass_started_at = Some(clock::now_secs() - 100);
    state.last_ok_secs = Some(clock::now_secs() - 100);
    let rows = vec![member("did:key:zA", 10, MembershipEvidence::default())];
    assert_refused_and_stored_nothing(&fixture, &mut state, answer(rows, None), "too-many-pages")
        .await;
    let saved = load_state(&fixture.host, ISSUER).await.unwrap().unwrap();
    assert_eq!(saved.change_members, 0);
    assert_eq!(saved.pass_started_at, None);
    assert_eq!(saved.after_member, None);
    assert!(saved.last_ok_secs.is_some());
    assert!(
        !change_due(&saved, clock::now_secs(), 900),
        "the pass starts over at its next due time"
    );
}

#[tokio::test]
async fn a_page_past_the_row_cap_ends_the_pass_and_keeps_updates_allowed() {
    let fixture = Fixture::new().await;
    let mut state = fresh_state();
    state.full_read_started_secs = Some(clock::now_secs());
    let now = clock::now_secs();
    let existing = member("did:key:zExisting", now - 50, MembershipEvidence::default());
    let row = cache_row(ISSUER, &existing.member_did, existing.evidence.clone(), now);
    fixture.host.set_storage_row(STATUS_CACHE, &cache_key(ISSUER, &existing.member_did), &row);
    state.rows_counted = Some(MAX_CACHE_ROWS_PER_AUTHORITY as u32);
    let authority = fixture.settings.policy.authorities[0].clone();
    let views = load_views(&fixture.host, &fixture.settings, now).await.unwrap();
    let ask = PageAsk {
        limit: 100,
        since_secs: 0,
        after_member: None,
        deadline_ms: clock::now_ms() as u64 + 60_000,
    };
    let update = apply_full_page(
        &fixture.host,
        &fixture.settings,
        &views,
        &authority,
        &mut state,
        ask,
        answer(vec![existing.clone()], None),
    )
    .await
    .unwrap();
    assert!(!update.failed, "a page that only updates an existing row is stored");
    assert!(load_state(&fixture.host, ISSUER).await.unwrap().unwrap().last_error.is_none());

    let mut state = fresh_state();
    state.full_read_started_secs = Some(now);
    state.rows_counted = Some(MAX_CACHE_ROWS_PER_AUTHORITY as u32);
    let views = load_views(&fixture.host, &fixture.settings, now).await.unwrap();
    let outcome = apply_full_page(
        &fixture.host,
        &fixture.settings,
        &views,
        &authority,
        &mut state,
        ask,
        answer(vec![member("did:key:zNew", now - 50, MembershipEvidence::default())], None),
    )
    .await
    .unwrap();
    assert!(outcome.failed);
    let saved = load_state(&fixture.host, ISSUER).await.unwrap().unwrap();
    assert_eq!(saved.last_error.as_deref(), Some("too-many-rows"));
    assert_eq!(saved.full_read_started_secs, None);
    assert_eq!(saved.full_members, 0);
    assert!(saved.rows_counted.is_none());
    assert!(
        fixture.cache_rows() == 1,
        "the new row past the cap is not stored: {}",
        fixture.cache_rows()
    );
}

#[tokio::test]
async fn a_first_page_that_stored_nobody_does_not_skip_its_members() {
    let fixture = Fixture::new().await;
    let authority = fixture.settings.policy.authorities[0].clone();
    let views = load_views(&fixture.host, &fixture.settings, clock::now_secs()).await.unwrap();
    let mut state = AuthorityState::new(&authority.address, clock::now_secs());
    let rows = vec![
        member("did:key:zA", 10, MembershipEvidence::default()),
        member("did:key:zB", 20, MembershipEvidence::default()),
    ];
    let next =
        MembershipChangesNext { since_secs: 20, after_member: Some("did:key:zB".to_string()) };
    // The time budget is spent before the first member is stored.
    let ask = PageAsk { limit: 2, since_secs: 0, after_member: None, deadline_ms: 0 };

    let outcome = apply_initial_page(
        &fixture.host,
        &fixture.settings,
        &views,
        &authority,
        &mut state,
        ask,
        answer(rows, Some(next)),
    )
    .await
    .unwrap();

    assert!(outcome.more && !outcome.failed);
    assert_eq!(fixture.cache_rows(), 0);
    assert!(state.full_read_started_secs.is_some());
    assert_eq!(state.full_after_member, None, "the full read starts over at the first member");
}
