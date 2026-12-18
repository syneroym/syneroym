//! The exchange's status-cache feed reads and drive state.

use serde::{Deserialize, Serialize};
use serde_json::json;
use syneroym_app_host::{AppDataLayer, AppHost};
use syneroym_roym_core::{
    clock,
    exchange::DEFAULT_SOURCE_TIMEOUT_MS,
    method::{
        exchange::{AuthorityRef, ExchangeSettings},
        membership::{MemberStatusRow, MembershipChangesNext, MembershipChangesOutput},
    },
    paging,
};

use super::{
    CacheRow, FEED_PAGE_LIMIT, FULL_READ_INTERVAL_SECS, STATUS_CACHE, call_changes,
    ensure_status_cache, load_state, rewrite_listed_windows, save_state, store_members, target_for,
};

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
}

impl AuthorityState {
    pub(in crate::app) fn new(address: &str) -> Self {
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
        }
    }
}

fn has_time_for_call(deadline_ms: u64) -> bool {
    clock::now_ms() as u64 + u64::from(DEFAULT_SOURCE_TIMEOUT_MS) <= deadline_ms
}

async fn record_error<H: AppHost>(
    host: &H,
    issuer_did: &str,
    state: &mut AuthorityState,
    error: String,
) -> Result<String, String> {
    state.last_error = Some(error.clone());
    save_state(host, issuer_did, state).await?;
    Ok(error)
}

fn page_position(members: &[MemberStatusRow], done: usize) -> Option<(u64, String)> {
    if done == 0 {
        return None;
    }
    let last = &members[done - 1];
    Some((last.updated_at_secs, last.member_did.clone()))
}

pub(in crate::app) async fn read_one_full_page<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    authority: &AuthorityRef,
    state: &mut AuthorityState,
    deadline_ms: u64,
) -> Result<bool, String> {
    if !has_time_for_call(deadline_ms) {
        return Ok(true);
    }
    let now = clock::now_secs();
    if state.full_read_started_secs.is_none() {
        state.full_read_started_secs = Some(now);
        state.full_after_member = None;
    }
    let target = target_for(authority, Some(authority.issuer_did.as_str()));
    let resp = match call_changes(
        host,
        &target,
        0,
        state.full_after_member.as_deref(),
        FEED_PAGE_LIMIT,
        &authority.issuer_did,
    )
    .await
    {
        Ok(resp) => resp,
        Err(e) => {
            return Err(record_error(host, &authority.issuer_did, state, e).await?);
        }
    };
    let done = match store_members(
        host,
        settings,
        &authority.issuer_did,
        &resp.members,
        deadline_ms,
    )
    .await
    {
        Ok(done) => done,
        Err(e) => {
            return Err(record_error(host, &authority.issuer_did, state, e).await?);
        }
    };
    let finished = done == resp.members.len();
    if !finished {
        if let Some((_, member_did)) = page_position(&resp.members, done) {
            state.full_after_member = Some(member_did);
        }
        save_state(host, &authority.issuer_did, state).await?;
        return Ok(true);
    }
    match resp.next {
        Some(next) => {
            state.full_after_member = next.after_member;
            save_state(host, &authority.issuer_did, state).await?;
            Ok(true)
        }
        None => {
            let started = state.full_read_started_secs.unwrap_or(now);
            let filter =
                json!({ "issuer_did": authority.issuer_did, "read_at_secs": { "$lt": started } })
                    .to_string();
            let removed: Vec<CacheRow> =
                paging::query_all(host, STATUS_CACHE, Some(filter.clone())).await?;
            AppDataLayer::delete_many(host, STATUS_CACHE.to_string(), filter)
                .await
                .map_err(|e| e.to_string())?;
            for row in removed {
                rewrite_listed_windows(host, settings, &row.member_did, now).await?;
            }
            state.full_read_started_secs = None;
            state.full_after_member = None;
            state.last_full_secs = Some(now);
            save_state(host, &authority.issuer_did, state).await?;
            Ok(false)
        }
    }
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

async fn read_one_change_page<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    authority: &AuthorityRef,
    state: &mut AuthorityState,
    deadline_ms: u64,
) -> Result<bool, String> {
    if !has_time_for_call(deadline_ms) {
        return Ok(true);
    }
    let target = target_for(authority, Some(authority.issuer_did.as_str()));
    let resp = match call_changes(
        host,
        &target,
        state.since_secs,
        state.after_member.as_deref(),
        FEED_PAGE_LIMIT,
        &authority.issuer_did,
    )
    .await
    {
        Ok(resp) => resp,
        Err(e) => {
            return Err(record_error(host, &authority.issuer_did, state, e).await?);
        }
    };
    state.last_ok_secs = Some(clock::now_secs());
    state.last_error = None;
    if resp.reload {
        let start = resp.answered_at_secs.saturating_sub(60);
        state.since_secs = start;
        state.after_member = None;
        state.pass_started_at = None;
        if state.full_read_started_secs.is_none() {
            state.full_read_started_secs = Some(clock::now_secs());
            state.full_after_member = None;
        }
        if let Err(e) =
            store_members(host, settings, &authority.issuer_did, &resp.members, deadline_ms).await
        {
            return Err(record_error(host, &authority.issuer_did, state, e).await?);
        }
        save_state(host, &authority.issuer_did, state).await?;
        return Ok(true);
    }
    if state.pass_started_at.is_none() {
        state.pass_started_at = Some(resp.answered_at_secs);
    }
    let done = match store_members(
        host,
        settings,
        &authority.issuer_did,
        &resp.members,
        deadline_ms,
    )
    .await
    {
        Ok(done) => done,
        Err(e) => {
            return Err(record_error(host, &authority.issuer_did, state, e).await?);
        }
    };
    let more = update_pass_after_page(state, &resp, done);
    save_state(host, &authority.issuer_did, state).await?;
    Ok(more)
}

/// One feed round for one authority: a change page and, when due, one full
/// read page. Returns whether more work remains.
pub(in crate::app) async fn read_feed_round<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    authority: &AuthorityRef,
    deadline_ms: u64,
) -> Result<bool, String> {
    if !has_time_for_call(deadline_ms) {
        return Ok(true);
    }
    ensure_status_cache(host).await?;
    let now = clock::now_secs();
    let mut state = match load_state(host, &authority.issuer_did).await? {
        Some(state) => state,
        None => {
            let mut fresh = AuthorityState::new(&authority.address);
            let target = target_for(authority, Some(authority.issuer_did.as_str()));
            let resp =
                match call_changes(host, &target, 0, None, FEED_PAGE_LIMIT, &authority.issuer_did)
                    .await
                {
                    Ok(resp) => resp,
                    Err(e) => {
                        return Err(record_error(host, &authority.issuer_did, &mut fresh, e).await?);
                    }
                };
            fresh.address = authority.address.clone();
            fresh.last_ok_secs = Some(now);
            fresh.since_secs = resp.answered_at_secs.saturating_sub(60);
            fresh.after_member = None;
            fresh.full_read_started_secs = Some(now);
            fresh.full_after_member = None;
            if let Some(next) = &resp.next {
                fresh.full_after_member = next.after_member.clone();
            } else {
                fresh.last_full_secs = Some(now);
                fresh.full_read_started_secs = None;
            }
            let done = match store_members(
                host,
                settings,
                &authority.issuer_did,
                &resp.members,
                deadline_ms,
            )
            .await
            {
                Ok(done) => done,
                Err(e) => {
                    return Err(record_error(host, &authority.issuer_did, &mut fresh, e).await?);
                }
            };
            if done < resp.members.len()
                && let Some((_, member_did)) = page_position(&resp.members, done)
            {
                fresh.full_after_member = Some(member_did);
                fresh.full_read_started_secs = Some(now);
            }
            save_state(host, &authority.issuer_did, &fresh).await?;
            fresh
        }
    };
    state.address = authority.address.clone();
    let mut more = read_one_change_page(host, settings, authority, &mut state, deadline_ms).await?;
    if has_time_for_call(deadline_ms) {
        let full_due = state.full_read_started_secs.is_some()
            || state
                .last_full_secs
                .is_none_or(|at| now.saturating_sub(at) >= FULL_READ_INTERVAL_SECS);
        if full_due
            && read_one_full_page(host, settings, authority, &mut state, deadline_ms).await?
        {
            more = true;
        }
    } else if state.full_read_started_secs.is_some() {
        more = true;
    }
    Ok(more)
}
