//! The exchange's status-cache feed reads: request shapes and page apply.

use serde::{Deserialize, Serialize};
use serde_json::json;
use syneroym_app_host::{
    AppDataLayer, AppHost,
    types::proxy::{CallRequest, CallTarget},
};
use syneroym_roym_core::{
    clock,
    exchange::{
        DEFAULT_SOURCE_TIMEOUT_MS, FEED_PAGE_LIMIT, MAX_CACHE_ROWS_PER_AUTHORITY,
        MAX_FEED_ANSWER_BYTES, MAX_FEED_PAGES_PER_PASS, MIN_FEED_PAGE_LIMIT,
        STATUS_CACHE_DUE_SLACK_SECS, check_feed_page,
    },
    method::{
        exchange::{AuthorityRef, ExchangeSettings},
        membership::{MemberStatusRow, MembershipChangesNext, MembershipChangesOutput},
    },
    paging,
};

use super::{
    AuthorityView, CacheRow, FULL_READ_INTERVAL_SECS, STATUS_CACHE,
    batch::{
        CallFailure, answer_error_code, call_failure_code, check_issuer, membership_call,
        parse_membership_answer,
    },
    load_state, rewrite_listed_windows, save_state, store_members,
};

fn default_page_limit() -> u32 {
    FEED_PAGE_LIMIT
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(in crate::app) struct AuthorityState {
    pub(in crate::app) address: String,
    #[serde(default)]
    pub(in crate::app) since_secs: u64,
    #[serde(default)]
    pub(in crate::app) after_member: Option<String>,
    #[serde(default)]
    pub(in crate::app) full_after_member: Option<String>,
    #[serde(default)]
    pub(in crate::app) last_ok_secs: Option<u64>,
    #[serde(default)]
    pub(in crate::app) last_error: Option<String>,
    #[serde(default)]
    pub(in crate::app) last_full_secs: Option<u64>,
    #[serde(default)]
    pub(in crate::app) pass_started_at: Option<u64>,
    #[serde(default)]
    pub(in crate::app) full_read_started_secs: Option<u64>,
    #[serde(default)]
    pub(in crate::app) first_seen_secs: Option<u64>,
    #[serde(default)]
    pub(in crate::app) stale: bool,
    #[serde(default = "default_page_limit")]
    pub(in crate::app) page_limit: u32,
    #[serde(default)]
    pub(in crate::app) change_pages: u32,
    #[serde(default)]
    pub(in crate::app) full_pages: u32,
}

impl AuthorityState {
    pub(in crate::app) fn new(address: &str, now: u64) -> Self {
        Self {
            address: address.to_string(),
            since_secs: 0,
            after_member: None,
            full_after_member: None,
            last_ok_secs: None,
            last_error: None,
            last_full_secs: None,
            pass_started_at: None,
            full_read_started_secs: None,
            first_seen_secs: Some(now),
            stale: false,
            page_limit: FEED_PAGE_LIMIT,
            change_pages: 0,
            full_pages: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum FeedPage {
    Initial,
    Change,
    Full,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) struct ApplyOutcome {
    pub(in crate::app) more: bool,
    pub(in crate::app) failed: bool,
}

#[derive(Debug, Clone, Copy)]
pub(in crate::app) struct PageAsk<'a> {
    pub(in crate::app) limit: u32,
    pub(in crate::app) since_secs: u64,
    pub(in crate::app) after_member: Option<&'a str>,
    pub(in crate::app) deadline_ms: u64,
}

pub(in crate::app) fn has_time_for_call(deadline_ms: u64) -> bool {
    clock::now_ms() as u64 + u64::from(DEFAULT_SOURCE_TIMEOUT_MS) <= deadline_ms
}

pub(in crate::app) fn change_due(state: &AuthorityState, now: u64, status_cache_secs: u64) -> bool {
    state.pass_started_at.is_some()
        || state.after_member.is_some()
        || state.last_ok_secs.is_none_or(|at| {
            now.saturating_add(STATUS_CACHE_DUE_SLACK_SECS) >= at.saturating_add(status_cache_secs)
        })
}

pub(in crate::app) fn full_due(state: &AuthorityState, now: u64) -> bool {
    state.full_read_started_secs.is_some()
        || state.last_full_secs.is_none_or(|at| now.saturating_sub(at) >= FULL_READ_INTERVAL_SECS)
}

pub(in crate::app) fn initial_request(limit: u32) -> (u64, Option<String>, u32) {
    (0, None, limit)
}

pub(in crate::app) fn change_request(state: &AuthorityState) -> (u64, Option<String>, u32) {
    (state.since_secs, state.after_member.clone(), state.page_limit)
}

pub(in crate::app) fn full_request(state: &AuthorityState) -> (Option<String>, u32) {
    let after =
        if state.full_read_started_secs.is_some() { state.full_after_member.clone() } else { None };
    (after, state.page_limit)
}

pub(in crate::app) fn page_call(
    target: CallTarget,
    since_secs: u64,
    after_member: Option<&str>,
    limit: u32,
) -> CallRequest {
    membership_call(
        target,
        "membership.changes",
        json!({
            "since_secs": since_secs,
            "after_member": after_member,
            "limit": limit,
        }),
    )
}

pub(in crate::app) async fn load_or_create_state<H: AppHost>(
    host: &H,
    authority: &AuthorityRef,
    now: u64,
) -> Result<(AuthorityState, bool), String> {
    if let Some(state) = load_state(host, &authority.issuer_did).await? {
        return Ok((state, false));
    }
    let state = AuthorityState::new(&authority.address, now);
    save_state(host, &authority.issuer_did, &state).await?;
    Ok((state, true))
}

fn page_position(members: &[MemberStatusRow], done: usize) -> Option<(u64, String)> {
    if done == 0 {
        return None;
    }
    let last = &members[done - 1];
    Some((last.updated_at_secs, last.member_did.clone()))
}

fn update_pass_after_page(
    state: &mut AuthorityState,
    resp: &MembershipChangesOutput,
    done: usize,
) -> bool {
    let all_done = done == resp.members.len();
    if !all_done {
        if let Some((updated_at, member_did)) = page_position(&resp.members, done) {
            state.since_secs = updated_at;
            state.after_member = Some(member_did);
        }
        return true;
    }
    if let Some(MembershipChangesNext { since_secs, after_member }) = &resp.next {
        state.since_secs = *since_secs;
        state.after_member = after_member.clone();
        return true;
    }
    let pass_started = state.pass_started_at.unwrap_or(resp.answered_at_secs);
    state.since_secs = pass_started.saturating_sub(60);
    state.after_member = None;
    state.pass_started_at = None;
    false
}

fn decode_feed_answer(
    authority: &AuthorityRef,
    raw: Result<String, CallFailure>,
) -> Result<MembershipChangesOutput, String> {
    match raw {
        Ok(raw) => {
            let out: MembershipChangesOutput = parse_membership_answer(&raw, MAX_FEED_ANSWER_BYTES)
                .map_err(|error| answer_error_code(&error).to_string())?;
            check_issuer(Some(&out.issuer_did), &authority.issuer_did)
                .map_err(|code| code.to_string())?;
            Ok(out)
        }
        Err(failure) => Err(call_failure_code(&failure)),
    }
}

async fn fail_page<H: AppHost>(
    host: &H,
    issuer_did: &str,
    state: &mut AuthorityState,
    code: String,
) -> Result<ApplyOutcome, String> {
    if code == "timed-out" {
        state.page_limit = (state.page_limit / 2).max(MIN_FEED_PAGE_LIMIT);
    }
    state.last_error = Some(code);
    save_state(host, issuer_did, state).await?;
    Ok(ApplyOutcome { more: false, failed: true })
}

fn note_answer_ok(state: &mut AuthorityState) {
    state.page_limit = state.page_limit.saturating_mul(2).min(FEED_PAGE_LIMIT);
}

pub(in crate::app) async fn check_page_limits<H: AppHost>(
    host: &H,
    issuer_did: &str,
    state: &mut AuthorityState,
    page_len: usize,
    kind: FeedPage,
) -> Result<Result<(), &'static str>, String> {
    match kind {
        FeedPage::Change => {
            if state.change_pages >= MAX_FEED_PAGES_PER_PASS {
                return Ok(Err("too-many-pages"));
            }
            state.change_pages += 1;
        }
        FeedPage::Initial | FeedPage::Full => {
            if state.full_pages >= MAX_FEED_PAGES_PER_PASS {
                return Ok(Err("too-many-pages"));
            }
            state.full_pages += 1;
        }
    }
    let filter = json!({ "issuer_did": issuer_did }).to_string();
    let count = paging::count(host, STATUS_CACHE, Some(filter)).await?;
    if count + page_len > MAX_CACHE_ROWS_PER_AUTHORITY {
        return Ok(Err("too-many-rows"));
    }
    Ok(Ok(()))
}

async fn check_feed_answer<H: AppHost>(
    host: &H,
    authority: &AuthorityRef,
    state: &mut AuthorityState,
    out: &MembershipChangesOutput,
    requested_limit: u32,
    asked_position: (u64, Option<&str>),
    kind: FeedPage,
) -> Result<Result<(), ApplyOutcome>, String> {
    if let Err(code) = check_feed_page(out, requested_limit, &authority.issuer_did, asked_position)
    {
        return Ok(Err(fail_page(host, &authority.issuer_did, state, code.to_string()).await?));
    }
    match check_page_limits(host, &authority.issuer_did, state, out.members.len(), kind).await? {
        Err(code) => {
            Ok(Err(fail_page(host, &authority.issuer_did, state, code.to_string()).await?))
        }
        Ok(()) => Ok(Ok(())),
    }
}

pub(in crate::app) async fn apply_initial_page<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    views: &[AuthorityView<'_>],
    authority: &AuthorityRef,
    state: &mut AuthorityState,
    ask: PageAsk<'_>,
    raw: Result<String, CallFailure>,
) -> Result<ApplyOutcome, String> {
    let out = match decode_feed_answer(authority, raw) {
        Ok(out) => out,
        Err(code) => return fail_page(host, &authority.issuer_did, state, code).await,
    };
    if let Err(outcome) =
        check_feed_answer(host, authority, state, &out, ask.limit, (0, None), FeedPage::Initial)
            .await?
    {
        return Ok(outcome);
    }
    note_answer_ok(state);
    let now = clock::now_secs();
    state.address = authority.address.clone();
    state.last_ok_secs = Some(now);
    state.last_error = None;
    let done = match store_members(
        host,
        settings,
        views,
        &authority.issuer_did,
        &out.members,
        ask.deadline_ms,
    )
    .await
    {
        Ok(done) => done,
        Err(_) => {
            return fail_page(host, &authority.issuer_did, state, "store-failed".to_string()).await;
        }
    };
    state.since_secs = out.answered_at_secs.saturating_sub(60);
    state.after_member = None;
    // The full read goes on from the last member stored. A page that stored
    // nobody starts the full read over from the first member, so no member
    // is skipped.
    let finished = done == out.members.len();
    if finished && out.next.is_none() {
        state.last_full_secs = Some(now);
        state.full_read_started_secs = None;
        state.full_after_member = None;
        state.full_pages = 0;
    } else {
        state.full_read_started_secs = Some(now);
        state.full_after_member = if finished {
            out.next.as_ref().and_then(|next| next.after_member.clone())
        } else {
            page_position(&out.members, done).map(|(_, member_did)| member_did)
        };
    }
    save_state(host, &authority.issuer_did, state).await?;
    Ok(ApplyOutcome { more: state.full_read_started_secs.is_some(), failed: false })
}

pub(in crate::app) async fn apply_change_page<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    views: &[AuthorityView<'_>],
    authority: &AuthorityRef,
    state: &mut AuthorityState,
    ask: PageAsk<'_>,
    raw: Result<String, CallFailure>,
) -> Result<ApplyOutcome, String> {
    let out = match decode_feed_answer(authority, raw) {
        Ok(out) => out,
        Err(code) => return fail_page(host, &authority.issuer_did, state, code).await,
    };
    if let Err(outcome) = check_feed_answer(
        host,
        authority,
        state,
        &out,
        ask.limit,
        (ask.since_secs, ask.after_member),
        FeedPage::Change,
    )
    .await?
    {
        return Ok(outcome);
    }
    note_answer_ok(state);
    let now = clock::now_secs();
    state.address = authority.address.clone();
    state.last_ok_secs = Some(now);
    state.last_error = None;
    if out.reload {
        let start = out.answered_at_secs.saturating_sub(60);
        state.since_secs = start;
        state.after_member = None;
        state.pass_started_at = None;
        state.change_pages = 0;
        if state.full_read_started_secs.is_none() {
            state.full_read_started_secs = Some(now);
            state.full_after_member = None;
            state.full_pages = 0;
        }
        if store_members(
            host,
            settings,
            views,
            &authority.issuer_did,
            &out.members,
            ask.deadline_ms,
        )
        .await
        .is_err()
        {
            return fail_page(host, &authority.issuer_did, state, "store-failed".to_string()).await;
        }
        save_state(host, &authority.issuer_did, state).await?;
        return Ok(ApplyOutcome { more: true, failed: false });
    }
    if state.pass_started_at.is_none() {
        state.pass_started_at = Some(out.answered_at_secs);
    }
    let done = match store_members(
        host,
        settings,
        views,
        &authority.issuer_did,
        &out.members,
        ask.deadline_ms,
    )
    .await
    {
        Ok(done) => done,
        Err(_) => {
            return fail_page(host, &authority.issuer_did, state, "store-failed".to_string()).await;
        }
    };
    let more = update_pass_after_page(state, &out, done);
    if !more {
        state.change_pages = 0;
    }
    save_state(host, &authority.issuer_did, state).await?;
    Ok(ApplyOutcome { more, failed: false })
}

pub(in crate::app) async fn apply_full_page<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    views: &[AuthorityView<'_>],
    authority: &AuthorityRef,
    state: &mut AuthorityState,
    ask: PageAsk<'_>,
    raw: Result<String, CallFailure>,
) -> Result<ApplyOutcome, String> {
    let now = clock::now_secs();
    if state.full_read_started_secs.is_none() {
        state.full_read_started_secs = Some(now);
        state.full_after_member = None;
        state.full_pages = 0;
    }
    let out = match decode_feed_answer(authority, raw) {
        Ok(out) => out,
        Err(code) => return fail_page(host, &authority.issuer_did, state, code).await,
    };
    if let Err(outcome) = check_feed_answer(
        host,
        authority,
        state,
        &out,
        ask.limit,
        (0, ask.after_member),
        FeedPage::Full,
    )
    .await?
    {
        return Ok(outcome);
    }
    note_answer_ok(state);
    state.address = authority.address.clone();
    state.last_ok_secs = Some(now);
    state.last_error = None;
    let done = match store_members(
        host,
        settings,
        views,
        &authority.issuer_did,
        &out.members,
        ask.deadline_ms,
    )
    .await
    {
        Ok(done) => done,
        Err(_) => {
            return fail_page(host, &authority.issuer_did, state, "store-failed".to_string()).await;
        }
    };
    let finished = done == out.members.len();
    if !finished {
        if let Some((_, member_did)) = page_position(&out.members, done) {
            state.full_after_member = Some(member_did);
        }
        save_state(host, &authority.issuer_did, state).await?;
        return Ok(ApplyOutcome { more: true, failed: false });
    }
    match &out.next {
        Some(next) => {
            state.full_after_member = next.after_member.clone();
            save_state(host, &authority.issuer_did, state).await?;
            Ok(ApplyOutcome { more: true, failed: false })
        }
        None => {
            let started = state.full_read_started_secs.unwrap_or(now);
            let filter = json!({
                "issuer_did": authority.issuer_did,
                "read_at_secs": { "$lt": started },
            })
            .to_string();
            let removed: Vec<CacheRow> =
                paging::query_all(host, STATUS_CACHE, Some(filter.clone())).await?;
            AppDataLayer::delete_many(host, STATUS_CACHE.to_string(), filter)
                .await
                .map_err(|e| e.to_string())?;
            for row in removed {
                rewrite_listed_windows(host, settings, views, &row.member_did, now).await?;
            }
            state.full_read_started_secs = None;
            state.full_after_member = None;
            state.last_full_secs = Some(now);
            state.full_pages = 0;
            save_state(host, &authority.issuer_did, state).await?;
            Ok(ApplyOutcome { more: false, failed: false })
        }
    }
}
