//! The exchange's membership status cache, its changes-feed reads and
//! listed-window rules.

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use syneroym_app_host::{
    AppDataLayer, AppHost,
    types::{
        data_layer::QueryOptions,
        proxy::{CallOptions, CallTarget},
    },
};
use syneroym_roym_core::{
    clock,
    directory::DEFAULT_SOURCE_TIMEOUT_MS,
    envelope::Response,
    membership::{self, CheckInput, IntentRef, MembershipEvidence, MembershipVerdict},
    method::{
        directory::{AuthorityRef, ExchangeSettings, PolicyMode, PublishingPolicy, StandingOutput},
        membership::{MemberStatusRow, MembershipChangesOutput},
    },
    paging, services,
};

use super::{
    AUTHORITY_STATE, NODE_STATE, SEARCH_INDEX, STATUS_CACHE, ensure_coll, get_json, hide_ops,
    put_json, search_ops,
};

pub(in crate::app) const DRIVE_WORK_MS: u64 = 3_000;
pub(in crate::app) const MAX_DRIVE_ROUNDS: u32 = 5;
pub(in crate::app) const FULL_READ_INTERVAL_SECS: u64 = 86_400;
/// A listed window that ends below 2^53 so JSON keeps it exact.
pub(in crate::app) const OPEN_LISTED_UNTIL_SECS: u64 = (1u64 << 53) - 1;
const FEED_PAGE_LIMIT: u32 = 100;
const POLICY_REWRITE_KEY: &str = "policy_rewrite";

mod feed;

pub(in crate::app) use feed::{AuthorityState, read_feed_round};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(in crate::app) struct CacheRow {
    pub(in crate::app) issuer_did: String,
    pub(in crate::app) member_did: String,
    #[serde(default)]
    pub(in crate::app) evidence: MembershipEvidence,
    pub(in crate::app) authority_updated_at_secs: u64,
    pub(in crate::app) read_at_secs: u64,
    /// False until the index windows for this evidence have been written.
    /// A crash between the cache write and the rewrite leaves it false, so
    /// the next read of the same evidence finishes the rewrite.
    #[serde(default)]
    pub(in crate::app) listed_windows_synced: bool,
}

pub(in crate::app) fn cache_key(issuer_did: &str, member_did: &str) -> String {
    format!("{issuer_did}|{member_did}")
}

pub(in crate::app) async fn ensure_status_cache<H: AppHost>(host: &H) -> Result<(), String> {
    ensure_coll(host, STATUS_CACHE, &[]).await?;
    ensure_coll(host, AUTHORITY_STATE, &[]).await
}

pub(in crate::app) async fn load_cache_row<H: AppHost>(
    host: &H,
    issuer_did: &str,
    member_did: &str,
) -> Result<Option<CacheRow>, String> {
    ensure_status_cache(host).await?;
    get_json(host, STATUS_CACHE, &cache_key(issuer_did, member_did)).await
}

pub(in crate::app) async fn load_state<H: AppHost>(
    host: &H,
    issuer_did: &str,
) -> Result<Option<AuthorityState>, String> {
    ensure_status_cache(host).await?;
    get_json(host, AUTHORITY_STATE, issuer_did).await
}

async fn save_state<H: AppHost>(
    host: &H,
    issuer_did: &str,
    state: &AuthorityState,
) -> Result<(), String> {
    put_json(host, AUTHORITY_STATE, issuer_did, state).await
}

fn evidence_is_empty(evidence: &MembershipEvidence) -> bool {
    evidence.credentials.is_empty()
        && evidence.revocations.is_empty()
        && evidence.decisions.is_empty()
}

fn member_verdict(
    evidence: &MembershipEvidence,
    issuer_did: &str,
    member_did: &str,
    offering: Option<IntentRef<'_>>,
    now: u64,
    evidence_as_of_secs: u64,
) -> MembershipVerdict {
    membership::evaluate(
        evidence,
        &CheckInput {
            pinned_issuer: Some(issuer_did),
            member_did,
            offering,
            now_secs: now,
            evidence_as_of_secs,
        },
    )
}

fn window_for_authority(
    row: &CacheRow,
    issuer_did: &str,
    member_did: &str,
    intent_id: &str,
    now: u64,
) -> Option<(u64, u64)> {
    let window = membership::listed_window(&row.evidence, issuer_did, member_did, intent_id, now);
    (window.0 < window.1).then_some(window)
}

pub(in crate::app) async fn listed_window_for<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    member_did: &str,
    intent_id: &str,
    now: u64,
) -> Result<(u64, u64), String> {
    let base = match settings.policy.mode {
        PolicyMode::Open => (0, OPEN_LISTED_UNTIL_SECS),
        PolicyMode::Members => {
            let mut windows = Vec::new();
            for authority in &settings.policy.authorities {
                if let Some(row) = load_cache_row(host, &authority.issuer_did, member_did).await?
                    && let Some(window) = window_for_authority(
                        &row,
                        &authority.issuer_did,
                        member_did,
                        intent_id,
                        now,
                    )
                {
                    windows.push(window);
                }
            }
            windows
                .into_iter()
                .fold(None::<(u64, u64)>, |acc, win| match acc {
                    None => Some(win),
                    Some((from, until)) => Some((from.min(win.0), until.max(win.1))),
                })
                .unwrap_or_default()
        }
    };
    hide_ops::cut(host, intent_id, base, now).await
}

/// Membership only, offering-scoped suspension included, scope not judged
/// (the index row carries no payload to judge it against). This is the
/// guest-side second guard: the host filter has already removed rows
/// outside their listed window, so this re-checks the returned hits against
/// the cached signed evidence the hit will carry, and the stored window can
/// never admit a hit the evidence does not support.
pub(in crate::app) async fn listed<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    issuer: &str,
    intent_id: &str,
    listed_from_secs: u64,
    listed_until_secs: u64,
    now: u64,
) -> Result<bool, String> {
    if settings.policy.mode == PolicyMode::Open {
        return Ok(listed_from_secs <= now && now < listed_until_secs);
    }
    for authority in &settings.policy.authorities {
        if let Some(row) = load_cache_row(host, &authority.issuer_did, issuer).await? {
            let offering = IntentRef { intent_id, categories: None, areas: None };
            let verdict = member_verdict(
                &row.evidence,
                &authority.issuer_did,
                issuer,
                Some(offering),
                now,
                row.read_at_secs,
            );
            if matches!(verdict, MembershipVerdict::Valid { .. }) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// Recomputes the listed window on every index row of `member_did`'s
/// offerings. Rows are rewritten with `put` (same key), never deleted, so
/// a crash half-way leaves some rows with an old window and a later pass or
/// rebuild fixes them.
pub(in crate::app) async fn rewrite_listed_windows<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    member_did: &str,
    now: u64,
) -> Result<(), String> {
    ensure_coll(host, SEARCH_INDEX, &[]).await?;
    let filter = json!({ "issuer": member_did }).to_string();
    let rows: Vec<(String, search_ops::BrowseIndexRow)> =
        paging::query_all_with_ids(host, SEARCH_INDEX, Some(filter)).await?;
    for (key, mut row) in rows {
        let (from, until) =
            listed_window_for(host, settings, member_did, &row.intent_id, now).await?;
        if row.listed_from_secs != from || row.listed_until_secs != until {
            row.listed_from_secs = from;
            row.listed_until_secs = until;
            put_json(host, SEARCH_INDEX, &key, &row).await?;
        }
    }
    Ok(())
}

/// Recomputes the listed window on every index row of one intent.
pub(in crate::app) async fn rewrite_intent_windows<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    intent_id: &str,
    now: u64,
) -> Result<(), String> {
    ensure_coll(host, SEARCH_INDEX, &[]).await?;
    let filter = json!({ "intent_id": intent_id }).to_string();
    let rows: Vec<(String, search_ops::BrowseIndexRow)> =
        paging::query_all_with_ids(host, SEARCH_INDEX, Some(filter)).await?;
    for (key, mut row) in rows {
        let (from, until) =
            listed_window_for(host, settings, &row.issuer, &row.intent_id, now).await?;
        if row.listed_from_secs != from || row.listed_until_secs != until {
            row.listed_from_secs = from;
            row.listed_until_secs = until;
            put_json(host, SEARCH_INDEX, &key, &row).await?;
        }
    }
    Ok(())
}

async fn call_membership<H: AppHost, O: DeserializeOwned>(
    host: &H,
    target: &CallTarget,
    method: &str,
    params: Value,
) -> Result<O, String> {
    let frame = json!({ "method": method, "params": params }).to_string();
    let raw = host
        .call(
            target.clone(),
            services::MEMBERSHIP.interface.to_string(),
            "invoke".to_string(),
            json!([frame]).to_string(),
            Some(CallOptions {
                protocol: None,
                idempotent: true,
                timeout_ms: Some(DEFAULT_SOURCE_TIMEOUT_MS),
                routing_key: None,
                idempotency_key: None,
            }),
        )
        .await
        .map_err(|e| format!("{e:?}"))?;
    let resp: Response = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    if let Some(err) = resp.error {
        return Err(err.message);
    }
    let value = resp.result.unwrap_or(Value::Null);
    serde_json::from_value(value).map_err(|e| e.to_string())
}

fn own_membership_target() -> CallTarget {
    CallTarget::Dependency(services::MEMBERSHIP.name.to_string())
}

/// Reads one member's membership status at its authority for publish-time
/// admission. Stores a cache row only when the answer carries evidence.
/// This read is not the feed: it neither advances nor creates feed state.
pub(in crate::app) async fn read_member_status<H: AppHost>(
    host: &H,
    authority: &AuthorityRef,
    member_did: &str,
    now: u64,
) -> Result<Option<MembershipEvidence>, String> {
    let out: StandingOutput = match call_membership(
        host,
        &own_membership_target(),
        "membership.status",
        json!({ "member_did": member_did }),
    )
    .await
    {
        Ok(out) => out,
        Err(e) => {
            if let Some(mut state) = load_state(host, &authority.issuer_did).await? {
                state.last_error = Some(e);
                save_state(host, &authority.issuer_did, &state).await?;
            }
            return Err("membership.status failed".to_string());
        }
    };
    if let Some(mut state) = load_state(host, &authority.issuer_did).await? {
        state.address = authority.address.clone();
        state.last_error = None;
        save_state(host, &authority.issuer_did, &state).await?;
    }
    if evidence_is_empty(&out.evidence) {
        return Ok(None);
    }
    let key = cache_key(&authority.issuer_did, member_did);
    put_json(
        host,
        STATUS_CACHE,
        &key,
        &CacheRow {
            issuer_did: authority.issuer_did.clone(),
            member_did: member_did.to_string(),
            evidence: out.evidence.clone(),
            authority_updated_at_secs: out.answered_at_secs,
            read_at_secs: now,
            listed_windows_synced: false,
        },
    )
    .await?;
    Ok(Some(out.evidence))
}

async fn call_changes<H: AppHost>(
    host: &H,
    target: &CallTarget,
    since_secs: u64,
    after_member: Option<&str>,
    limit: u32,
) -> Result<MembershipChangesOutput, String> {
    call_membership(
        host,
        target,
        "membership.changes",
        json!({
            "since_secs": since_secs,
            "after_member": after_member,
            "limit": limit,
        }),
    )
    .await
}

async fn store_member_row<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    issuer_did: &str,
    member: &MemberStatusRow,
    now: u64,
) -> Result<(), String> {
    let key = cache_key(issuer_did, &member.member_did);
    let existing: Option<CacheRow> = get_json(host, STATUS_CACHE, &key).await?;
    if let Some(mut row) = existing {
        if row.evidence == member.evidence {
            row.read_at_secs = now;
            if row.listed_windows_synced {
                put_json(host, STATUS_CACHE, &key, &row).await?;
                return Ok(());
            }
            rewrite_listed_windows(host, settings, &member.member_did, now).await?;
            row.listed_windows_synced = true;
            put_json(host, STATUS_CACHE, &key, &row).await?;
            return Ok(());
        }
        row.evidence = member.evidence.clone();
        row.authority_updated_at_secs = member.updated_at_secs;
        row.read_at_secs = now;
        row.listed_windows_synced = false;
        put_json(host, STATUS_CACHE, &key, &row).await?;
        rewrite_listed_windows(host, settings, &member.member_did, now).await?;
        row.listed_windows_synced = true;
        put_json(host, STATUS_CACHE, &key, &row).await?;
        return Ok(());
    }
    let mut row = CacheRow {
        issuer_did: issuer_did.to_string(),
        member_did: member.member_did.clone(),
        evidence: member.evidence.clone(),
        authority_updated_at_secs: member.updated_at_secs,
        read_at_secs: now,
        listed_windows_synced: false,
    };
    put_json(host, STATUS_CACHE, &key, &row).await?;
    rewrite_listed_windows(host, settings, &member.member_did, now).await?;
    row.listed_windows_synced = true;
    put_json(host, STATUS_CACHE, &key, &row).await
}

/// Stores one page of members while the time budget allows. Returns how
/// many members were finished.
async fn store_members<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    issuer_did: &str,
    members: &[MemberStatusRow],
    deadline_ms: u64,
) -> Result<usize, String> {
    let mut done = 0;
    for member in members {
        if clock::now_ms() >= deadline_ms as i64 {
            break;
        }
        store_member_row(host, settings, issuer_did, member, clock::now_secs()).await?;
        done += 1;
    }
    Ok(done)
}

/// The authorities the drive reads in F1a: the own authority when it is in
/// the listed policy.
pub(in crate::app) fn own_authority<'a>(
    settings: &'a ExchangeSettings,
    own_issuer: Option<&str>,
) -> Option<&'a AuthorityRef> {
    let own_issuer = own_issuer?;
    settings.policy.authorities.iter().find(|a| a.issuer_did == own_issuer)
}

/// Has the authority's state gone stale for this member's cache row?
pub(in crate::app) fn cache_needs_read(
    row: Option<&CacheRow>,
    state: Option<&AuthorityState>,
    status_cache_secs: u64,
    now: u64,
) -> bool {
    let missing_row = row.is_none_or(|r| evidence_is_empty(&r.evidence));
    let missing_ok = state
        .and_then(|s| s.last_ok_secs)
        .is_none_or(|at| now.saturating_sub(at) > status_cache_secs);
    missing_row || missing_ok
}

pub(in crate::app) fn policy_authority_verdict(
    row: Option<&CacheRow>,
    authority: &AuthorityRef,
    member_did: &str,
    offering: Option<IntentRef<'_>>,
    now: u64,
) -> MembershipVerdict {
    match row {
        Some(row) => member_verdict(
            &row.evidence,
            &authority.issuer_did,
            member_did,
            offering,
            now,
            row.read_at_secs,
        ),
        None => member_verdict(
            &MembershipEvidence::default(),
            &authority.issuer_did,
            member_did,
            offering,
            now,
            now,
        ),
    }
}

/// Valid cached pairs for one member, at most two authorities in policy
/// order.
pub(in crate::app) async fn valid_pairs_for<H: AppHost>(
    host: &H,
    policy: &PublishingPolicy,
    member_did: &str,
    now: u64,
) -> Result<Vec<(AuthorityRef, MembershipEvidence)>, String> {
    let mut out = Vec::new();
    for authority in &policy.authorities {
        if out.len() >= 2 {
            break;
        }
        let Some(row) = load_cache_row(host, &authority.issuer_did, member_did).await? else {
            continue;
        };
        let verdict = member_verdict(
            &row.evidence,
            &authority.issuer_did,
            member_did,
            None,
            now,
            row.read_at_secs,
        );
        if matches!(verdict, MembershipVerdict::Valid { .. }) {
            out.push((authority.clone(), row.evidence));
        }
    }
    Ok(out)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PolicyRewrite {
    after: Option<String>,
}

pub(in crate::app) async fn mark_policy_rewrite<H: AppHost>(host: &H) -> Result<(), String> {
    ensure_coll(host, NODE_STATE, &[]).await?;
    put_json(host, NODE_STATE, POLICY_REWRITE_KEY, &PolicyRewrite { after: None }).await
}

/// Rewrites index windows under the time bound. Returns true when more
/// rows remain for a later drive.
pub(in crate::app) async fn finish_policy_rewrite<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    deadline_ms: u64,
) -> Result<bool, String> {
    ensure_coll(host, NODE_STATE, &[]).await?;
    let Some(mut marker): Option<PolicyRewrite> =
        get_json(host, NODE_STATE, POLICY_REWRITE_KEY).await?
    else {
        return Ok(false);
    };
    ensure_coll(host, SEARCH_INDEX, &[]).await?;
    loop {
        let page = AppDataLayer::query(
            host,
            SEARCH_INDEX.to_string(),
            QueryOptions { filter: None, limit: Some(100), cursor: marker.after.clone() },
        )
        .await
        .map_err(|e| e.to_string())?;
        if page.records.is_empty() {
            AppDataLayer::delete(host, NODE_STATE.to_string(), POLICY_REWRITE_KEY.to_string())
                .await
                .map_err(|e| e.to_string())?;
            return Ok(false);
        }
        let mut last_key: Option<String> = None;
        let mut stopped = false;
        for record in &page.records {
            if (clock::now_ms() as u64) >= deadline_ms {
                stopped = true;
                break;
            }
            if let Ok(mut row) =
                serde_json::from_slice::<search_ops::BrowseIndexRow>(&record.payload)
            {
                let (from, until) = listed_window_for(
                    host,
                    settings,
                    &row.issuer,
                    &row.intent_id,
                    clock::now_secs(),
                )
                .await?;
                if row.listed_from_secs != from || row.listed_until_secs != until {
                    row.listed_from_secs = from;
                    row.listed_until_secs = until;
                    put_json(host, SEARCH_INDEX, &record.id, &row).await?;
                }
            }
            last_key = Some(record.id.clone());
        }
        if stopped {
            if let Some(key) = last_key {
                marker.after = Some(key);
            }
            put_json(host, NODE_STATE, POLICY_REWRITE_KEY, &marker).await?;
            return Ok(true);
        }
        match page.next_cursor {
            Some(next) => {
                marker.after = Some(next);
                put_json(host, NODE_STATE, POLICY_REWRITE_KEY, &marker).await?;
                if (clock::now_ms() as u64) >= deadline_ms {
                    return Ok(true);
                }
            }
            None => {
                AppDataLayer::delete(host, NODE_STATE.to_string(), POLICY_REWRITE_KEY.to_string())
                    .await
                    .map_err(|e| e.to_string())?;
                return Ok(false);
            }
        }
    }
}

#[cfg(test)]
mod tests;
