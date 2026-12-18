//! Feed round planning, remote batches, the own-authority round and
//! dropped-authority cleanup.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::json;
use syneroym_app_host::{AppDataLayer, AppHost, types::proxy::CallRequest};
use syneroym_roym_core::{
    clock,
    exchange::MAX_FEED_CALLS_PER_ROUND,
    method::exchange::{AuthorityRef, ExchangeSettings},
    paging,
};

use crate::app::{
    AUTHORITY_STATE, NODE_STATE, STATUS_CACHE, ensure_coll, get_json, put_json,
    status_cache::{
        self, AuthorityState, AuthorityView, FeedPage, PageAsk, apply_change_page, apply_full_page,
        apply_initial_page,
        batch::{CallFailure, call_many},
        change_due, change_request, ensure_status_cache, full_due, full_request, has_time_for_call,
        initial_request, load_or_create_state, page_call, target_for,
    },
};

const FEED_ROTATION_KEY: &str = "feed_rotation";

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct FeedRotation {
    rotation: u32,
}

pub(super) struct FeedWork {
    pub(super) authority: AuthorityRef,
    pub(super) page: FeedPage,
    pub(super) request: CallRequest,
    pub(super) limit: u32,
    pub(super) asked_since: u64,
    pub(super) asked_after: Option<String>,
}

pub(super) struct OwnRoundResult {
    pub(super) more: bool,
    pub(super) failed: bool,
}

pub(super) struct RemoteRoundResult {
    pub(super) did_work: bool,
    pub(super) failed: HashMap<String, bool>,
}

pub(super) async fn load_rotation<H: AppHost>(host: &H) -> Result<u32, String> {
    ensure_coll(host, NODE_STATE, &[]).await?;
    let row: Option<FeedRotation> = get_json(host, NODE_STATE, FEED_ROTATION_KEY).await?;
    Ok(row.map(|row| row.rotation).unwrap_or(0))
}

pub(super) async fn advance_rotation<H: AppHost>(host: &H, current: u32) -> Result<(), String> {
    ensure_coll(host, NODE_STATE, &[]).await?;
    put_json(
        host,
        NODE_STATE,
        FEED_ROTATION_KEY,
        &FeedRotation { rotation: current.wrapping_add(1) },
    )
    .await
}

pub(super) async fn remove_dropped_authorities<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
) -> Result<(), String> {
    ensure_status_cache(host).await?;
    let keep: HashSet<&str> =
        settings.policy.authorities.iter().map(|a| a.issuer_did.as_str()).collect();
    let rows: Vec<(String, serde_json::Value)> =
        paging::query_all_with_ids(host, AUTHORITY_STATE, None).await?;
    for (issuer_did, _) in rows {
        if keep.contains(issuer_did.as_str()) {
            continue;
        }
        let filter = json!({ "issuer_did": issuer_did }).to_string();
        AppDataLayer::delete_many(host, STATUS_CACHE.to_string(), filter)
            .await
            .map_err(|e| e.to_string())?;
        AppDataLayer::delete(host, AUTHORITY_STATE.to_string(), issuer_did)
            .await
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub(super) fn split_authorities<'a>(
    settings: &'a ExchangeSettings,
    own_issuer: Option<&str>,
) -> (Option<&'a AuthorityRef>, Vec<&'a AuthorityRef>) {
    let mut own = None;
    let mut remote = Vec::new();
    for authority in &settings.policy.authorities {
        if own_issuer == Some(authority.issuer_did.as_str()) {
            if own.is_none() {
                own = Some(authority);
            }
        } else {
            remote.push(authority);
        }
    }
    (own, remote)
}

pub(super) fn rotate(mut remote: Vec<&AuthorityRef>, rotation: u32) -> Vec<&AuthorityRef> {
    if !remote.is_empty() {
        let shift = rotation as usize % remote.len();
        remote.rotate_left(shift);
    }
    remote
}

async fn single_call<H: AppHost>(host: &H, request: CallRequest) -> Result<String, CallFailure> {
    let mut results = call_many(host, vec![request]).await;
    match results.pop() {
        Some(result) => result,
        None => Err(CallFailure::BatchBusy),
    }
}

pub(super) async fn run_own_round<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    views: &[AuthorityView<'_>],
    authority: &AuthorityRef,
    deadline_ms: u64,
) -> Result<Option<OwnRoundResult>, String> {
    if !has_time_for_call(deadline_ms) {
        return Ok(None);
    }
    let now = clock::now_secs();
    let (mut state, is_new) = load_or_create_state(host, authority, now).await?;
    let target = target_for(authority, Some(authority.issuer_did.as_str()));
    let mut more = false;
    if is_new {
        let (since, after, limit) = initial_request(state.page_limit);
        let request = page_call(target.clone(), since, after.as_deref(), limit);
        let raw = single_call(host, request).await;
        let outcome = apply_initial_page(
            host,
            settings,
            views,
            authority,
            &mut state,
            PageAsk { limit, since_secs: since, after_member: after.as_deref(), deadline_ms },
            raw,
        )
        .await?;
        if outcome.failed {
            return Ok(Some(OwnRoundResult { more: false, failed: true }));
        }
        more |= outcome.more;
    }
    if has_time_for_call(deadline_ms) {
        let (since, after, limit) = change_request(&state);
        let request = page_call(target.clone(), since, after.as_deref(), limit);
        let raw = single_call(host, request).await;
        let outcome = apply_change_page(
            host,
            settings,
            views,
            authority,
            &mut state,
            PageAsk { limit, since_secs: since, after_member: after.as_deref(), deadline_ms },
            raw,
        )
        .await?;
        if outcome.failed {
            return Ok(Some(OwnRoundResult { more: false, failed: true }));
        }
        more |= outcome.more;
    }
    if has_time_for_call(deadline_ms) && full_due(&state, clock::now_secs()) {
        let (after, limit) = full_request(&state);
        let request = page_call(target, 0, after.as_deref(), limit);
        let raw = single_call(host, request).await;
        let outcome = apply_full_page(
            host,
            settings,
            views,
            authority,
            &mut state,
            PageAsk { limit, since_secs: 0, after_member: after.as_deref(), deadline_ms },
            raw,
        )
        .await?;
        if outcome.failed {
            return Ok(Some(OwnRoundResult { more: false, failed: true }));
        }
        more |= outcome.more;
    } else if state.full_read_started_secs.is_some() {
        more = true;
    }
    Ok(Some(OwnRoundResult { more, failed: false }))
}

struct PendingWork<'a> {
    authority: &'a AuthorityRef,
    state: AuthorityState,
    kinds: Vec<FeedPage>,
}

fn build_work(
    authority: &AuthorityRef,
    state: &AuthorityState,
    kind: FeedPage,
    own_issuer: Option<&str>,
) -> FeedWork {
    let target = target_for(authority, own_issuer);
    let (asked_since, asked_after, limit, request) = match kind {
        FeedPage::Initial => {
            let (since, after, limit) = initial_request(state.page_limit);
            let request = page_call(target, since, after.as_deref(), limit);
            (since, after, limit, request)
        }
        FeedPage::Change => {
            let (since, after, limit) = change_request(state);
            let request = page_call(target, since, after.as_deref(), limit);
            (since, after, limit, request)
        }
        FeedPage::Full => {
            let (after, limit) = full_request(state);
            let request = page_call(target, 0, after.as_deref(), limit);
            (0, after, limit, request)
        }
    };
    FeedWork { authority: authority.clone(), page: kind, request, limit, asked_since, asked_after }
}

async fn pending_for<'a, H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    authority: &'a AuthorityRef,
    now: u64,
    round: u32,
) -> Result<Option<PendingWork<'a>>, String> {
    let (state, is_new) = load_or_create_state(host, authority, now).await?;
    if is_new {
        return Ok(Some(PendingWork { authority, state, kinds: vec![FeedPage::Initial] }));
    }
    let change = change_due(&state, now, settings.status_cache_secs);
    let full = full_due(&state, now);
    let kinds = match (change, full) {
        (true, true) if round.is_multiple_of(2) => vec![FeedPage::Change, FeedPage::Full],
        (true, true) => vec![FeedPage::Full, FeedPage::Change],
        (true, false) => vec![FeedPage::Change],
        (false, true) => vec![FeedPage::Full],
        (false, false) => Vec::new(),
    };
    if kinds.is_empty() {
        return Ok(None);
    }
    Ok(Some(PendingWork { authority, state, kinds }))
}

pub(super) async fn plan_remote_works<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    remote: &[&AuthorityRef],
    own_issuer: Option<&str>,
    now: u64,
    round: u32,
) -> Result<Vec<FeedWork>, String> {
    let mut pendings = Vec::new();
    for authority in remote {
        if let Some(pending) = pending_for(host, settings, authority, now, round).await? {
            pendings.push(pending);
        }
    }
    let mut works = Vec::new();
    for pending in &pendings {
        if works.len() >= MAX_FEED_CALLS_PER_ROUND {
            break;
        }
        if let Some(kind) = pending.kinds.first() {
            works.push(build_work(pending.authority, &pending.state, *kind, own_issuer));
        }
    }
    for pending in &pendings {
        if works.len() >= MAX_FEED_CALLS_PER_ROUND {
            break;
        }
        if let Some(kind) = pending.kinds.get(1) {
            works.push(build_work(pending.authority, &pending.state, *kind, own_issuer));
        }
    }
    Ok(works)
}

async fn run_remote_round_with_slots<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    views: &[AuthorityView<'_>],
    works: Vec<FeedWork>,
    slots: Vec<Option<Result<String, CallFailure>>>,
    deadline_ms: u64,
) -> Result<RemoteRoundResult, String> {
    let mut more_by_auth: HashMap<String, bool> = HashMap::new();
    let mut failed_by_auth: HashMap<String, bool> = HashMap::new();
    for (work, slot) in works.into_iter().zip(slots) {
        let Some(raw) = slot else {
            continue;
        };
        let issuer_did = work.authority.issuer_did.clone();
        failed_by_auth.entry(issuer_did.clone()).or_insert(false);
        let now = clock::now_secs();
        let mut state = match status_cache::load_state(host, &issuer_did).await? {
            Some(state) => state,
            None => AuthorityState::new(&work.authority.address, now),
        };
        let outcome = match work.page {
            FeedPage::Initial => {
                apply_initial_page(
                    host,
                    settings,
                    views,
                    &work.authority,
                    &mut state,
                    PageAsk {
                        limit: work.limit,
                        since_secs: work.asked_since,
                        after_member: work.asked_after.as_deref(),
                        deadline_ms,
                    },
                    raw,
                )
                .await?
            }
            FeedPage::Change => {
                apply_change_page(
                    host,
                    settings,
                    views,
                    &work.authority,
                    &mut state,
                    PageAsk {
                        limit: work.limit,
                        since_secs: work.asked_since,
                        after_member: work.asked_after.as_deref(),
                        deadline_ms,
                    },
                    raw,
                )
                .await?
            }
            FeedPage::Full => {
                apply_full_page(
                    host,
                    settings,
                    views,
                    &work.authority,
                    &mut state,
                    PageAsk {
                        limit: work.limit,
                        since_secs: 0,
                        after_member: work.asked_after.as_deref(),
                        deadline_ms,
                    },
                    raw,
                )
                .await?
            }
        };
        if outcome.failed {
            failed_by_auth.insert(issuer_did, true);
        } else if outcome.more {
            more_by_auth.insert(work.authority.issuer_did, true);
        }
    }
    let did_work = more_by_auth
        .iter()
        .any(|(issuer, more)| *more && !failed_by_auth.get(issuer).copied().unwrap_or(false));
    Ok(RemoteRoundResult { did_work, failed: failed_by_auth })
}

pub(super) async fn run_remote_round<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    views: &[AuthorityView<'_>],
    works: Vec<FeedWork>,
    deadline_ms: u64,
) -> Result<Option<RemoteRoundResult>, String> {
    if works.is_empty() || !has_time_for_call(deadline_ms) {
        return Ok(None);
    }
    let requests: Vec<CallRequest> = works.iter().map(|w| w.request.clone()).collect();
    let results = call_many(host, requests).await;
    let all_busy = results.iter().all(|result| matches!(result, Err(CallFailure::BatchBusy)));
    let slots: Vec<Option<Result<String, CallFailure>>> = if all_busy {
        let mut slots: Vec<Option<Result<String, CallFailure>>> =
            (0..works.len()).map(|_| None).collect();
        for (index, work) in works.iter().enumerate() {
            if !has_time_for_call(deadline_ms) {
                break;
            }
            slots[index] = Some(single_call(host, work.request.clone()).await);
        }
        slots
    } else {
        results.into_iter().map(Some).collect()
    };
    let result =
        run_remote_round_with_slots(host, settings, views, works, slots, deadline_ms).await?;
    Ok(Some(result))
}

pub(super) async fn any_remote_still_due<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    remote: &[&AuthorityRef],
    failed_last: &HashMap<String, bool>,
    now: u64,
) -> Result<bool, String> {
    for authority in remote {
        if failed_last.get(&authority.issuer_did).copied().unwrap_or(false) {
            continue;
        }
        let Some(state) = status_cache::load_state(host, &authority.issuer_did).await? else {
            return Ok(true);
        };
        if change_due(&state, now, settings.status_cache_secs) || full_due(&state, now) {
            return Ok(true);
        }
    }
    Ok(false)
}
