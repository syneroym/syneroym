//! `exchange.forward-want`: a friend passes one of its wants on, and this
//! exchange looks for offerings that match it. The want is kept apart from
//! the publications, so no search shows it.

use serde::{Deserialize, Serialize};
use serde_json::json;
use syneroym_app_host::{
    AppDataLayer, AppHost,
    types::data_layer::{IndexType, QueryOptions},
};
use syneroym_roym_core::{
    browse::BrowseQuery,
    clock,
    envelope::Response,
    exchange::category_tokens,
    intent::{self, IntentKind, IntentPayload, IntentStatus},
    matching,
    method::{Reply, exchange::friends::ForwardWantInput, inbox::OkOutput},
    paging,
};

use super::{caller_friend, forwarded_key, refusal, sends};
use crate::app::{
    FORWARDED_WANTS, ensure_coll, get_json, idx, matching_jobs,
    publication_ops::{self, marks, marks::StoredVersion},
    put_json,
};

/// The most wants one friend may keep here.
pub(in crate::app) const MAX_WANTS_PER_FRIEND: usize = 1_000;
const MAX_PRUNED_PER_DRIVE: u32 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(in crate::app) enum WantStatus {
    Active,
    /// Kept until the close time, so that an older version that arrives late
    /// cannot bring the want back.
    Withdrawn,
    /// The person no longer asks to be told. Kept for the same reason.
    Paused,
}

/// One friend's want. It holds no envelope: it is never sent on.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(in crate::app) struct ForwardedWant {
    pub forwarder: String,
    pub intent_id: String,
    pub record_id: String,
    pub issued_at_secs: u64,
    pub issuer: String,
    pub status: WantStatus,
    pub closes_at_secs: u64,
    pub categories: String,
    pub query: BrowseQuery,
    pub received_at_secs: u64,
}

struct ReceivedWant {
    payload: IntentPayload,
    record_id: String,
    issuer: String,
    issued_at_secs: u64,
    supersedes: Option<String>,
}

pub(in crate::app) async fn ensure_wants<H: AppHost>(host: &H) -> Result<(), String> {
    ensure_coll(
        host,
        FORWARDED_WANTS,
        &[
            idx("forwarder", IndexType::String),
            idx("status", IndexType::String),
            idx("closes_at_secs", IndexType::Numeric),
            idx("categories", IndexType::String),
        ],
    )
    .await
}

pub(crate) async fn forward_want<H: AppHost>(host: &H, input: ForwardWantInput) -> Reply<OkOutput> {
    let (forwarder, _) = caller_friend(host).await?;
    let now = clock::now_secs();
    let want = read_want(&input.envelope, now)?;
    ensure_wants(host).await.map_err(Response::internal_error)?;
    let key = forwarded_key(&forwarder, &want.payload.intent_id);
    let held: Option<ForwardedWant> =
        get_json(host, FORWARDED_WANTS, &key).await.map_err(Response::internal_error)?;
    let stored = held
        .as_ref()
        .map(|row| StoredVersion { record_id: &row.record_id, issued_at_secs: row.issued_at_secs });
    marks::check_not_stale(
        stored,
        None,
        &want.record_id,
        want.issued_at_secs,
        want.supersedes.as_deref(),
        now,
        0,
    )?;
    if held.as_ref().is_some_and(|row| row.record_id == want.record_id) {
        return Ok(OkOutput {});
    }
    publication_ops::validate_publishable(&want.payload, now)?;
    if held.is_none() {
        check_room(host, &forwarder).await?;
    }
    store(host, &key, row_of(forwarder, want, now)).await.map_err(Response::internal_error)?;
    Ok(OkOutput {})
}

fn read_want(envelope: &str, now: u64) -> Result<ReceivedWant, Response> {
    let verdict = intent::verify_envelope(envelope, now);
    if !verdict.verified {
        return Err(publication_ops::verify_refusal(&verdict));
    }
    let (Some(payload), Some(record_id), Some(issuer), Some(issued_at_secs)) =
        (verdict.payload, verdict.record_id, verdict.issuer, verdict.issued_at_secs)
    else {
        return Err(Response::internal_error(
            "a verified verdict carried no payload, record id or issuer",
        ));
    };
    if payload.kind != IntentKind::Want {
        return Err(refusal("not-a-want"));
    }
    Ok(ReceivedWant { payload, record_id, issuer, issued_at_secs, supersedes: verdict.supersedes })
}

async fn check_room<H: AppHost>(host: &H, forwarder: &str) -> Result<(), Response> {
    let filter = json!({ "forwarder": forwarder }).to_string();
    let held = paging::count(host, FORWARDED_WANTS, Some(filter))
        .await
        .map_err(Response::internal_error)?;
    if held >= MAX_WANTS_PER_FRIEND {
        return Err(refusal("too-many-wants"));
    }
    Ok(())
}

fn row_of(forwarder: String, want: ReceivedWant, now: u64) -> ForwardedWant {
    let payload = want.payload;
    let status = if matches!(payload.status, IntentStatus::Withdrawn) {
        WantStatus::Withdrawn
    } else if payload.inbox_address.is_none() {
        WantStatus::Paused
    } else {
        WantStatus::Active
    };
    ForwardedWant {
        forwarder,
        record_id: want.record_id,
        issued_at_secs: want.issued_at_secs,
        issuer: want.issuer,
        status,
        closes_at_secs: payload.closes_at_secs().unwrap_or_default(),
        categories: category_tokens(&payload.categories),
        query: matching::query_for_want(&payload),
        intent_id: payload.intent_id,
        received_at_secs: now,
    }
}

async fn store<H: AppHost>(host: &H, key: &str, row: ForwardedWant) -> Result<(), String> {
    if row.status != WantStatus::Active {
        matching_jobs::forget_forwarded(host, &row.forwarder, &row.intent_id).await?;
        sends::delete_matches(host, &row.forwarder, Some(&row.intent_id)).await?;
        return put_json(host, FORWARDED_WANTS, key, &row).await;
    }
    // The two rows are in different collections, so they cannot share one
    // batch. The job is written first; a drive that sees it before the row
    // leaves it to retry until the row arrives.
    matching_jobs::queue_forwarded(host, &row).await?;
    put_json(host, FORWARDED_WANTS, key, &row).await?;
    let _ = host.record_event("exchange.job".to_string(), row.intent_id, Some(row.record_id)).await;
    Ok(())
}

pub(in crate::app) async fn delete_for_friend<H: AppHost>(
    host: &H,
    forwarder: &str,
) -> Result<(), String> {
    ensure_wants(host).await?;
    let filter = json!({ "forwarder": forwarder }).to_string();
    AppDataLayer::delete_many(host, FORWARDED_WANTS.to_string(), filter)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Deletes wants past their close time, a few in each drive.
pub(in crate::app) async fn prune_closed<H: AppHost>(host: &H, now: u64) -> Result<(), String> {
    ensure_wants(host).await?;
    let filter = json!({ "closes_at_secs": { "$lte": now } }).to_string();
    let page = AppDataLayer::query(
        host,
        FORWARDED_WANTS.to_string(),
        QueryOptions { filter: Some(filter), limit: Some(MAX_PRUNED_PER_DRIVE), cursor: None },
    )
    .await
    .map_err(|e| e.to_string())?;
    for record in page.records {
        AppDataLayer::delete(host, FORWARDED_WANTS.to_string(), record.id)
            .await
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
