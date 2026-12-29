//! What the drive removes: records past the retention time of the settings,
//! old removal markers, and the texts that `remove-signer` left.

use serde_json::json;
use syneroym_app_host::{AppDataLayer, AppHost};
use syneroym_roym_core::{
    clock, envelope::Response, exchange::MAX_RETENTION_SECS, method::exchange::ExchangeSettings,
    reputation::records::Target,
};

use super::{
    now_ms,
    opinion_rows::OpinionRow,
    remove::{self, ROWS_PER_STEP},
    rows::{
        self, DEAL_TIMES, DealRecord, EvidenceRow, KEYS, KeyRow, Kind, OPINIONS, PUBLISHERS,
        REPLACED, ROWS, TEXTS, key_row_id,
    },
    store,
    times::TimesRow,
};
use crate::app::put_json;

/// The most records removed in one drive.
const RECORDS_PER_DRIVE: u32 = 100;
/// The most time one drive spends here, so that the feed keeps its turn.
const BUDGET_MS: u64 = 500;
/// How long a times row that must stay is left alone.
const POSTPONE_SECS: u64 = 24 * 60 * 60;

/// Answers whether there is more to do.
pub(in crate::app) async fn run<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    deadline_ms: u64,
    warnings: &mut Vec<String>,
) -> bool {
    let deadline_ms = deadline_ms.min(now_ms().saturating_add(BUDGET_MS));
    match step(host, settings, deadline_ms).await {
        Ok(more) => more,
        Err(resp) => {
            let message = resp.error.map(|error| error.message).unwrap_or_default();
            warnings.push(format!("evidence-retention: {message}"));
            false
        }
    }
}

async fn step<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    deadline_ms: u64,
) -> Result<bool, Response> {
    rows::ensure(host).await.map_err(Response::internal_error)?;
    let (_, mut more) = remove::clear_pending(host, ROWS_PER_STEP, deadline_ms).await?;
    let now = clock::now_secs();
    let floor = now.saturating_sub(settings.retention_secs);
    let expired = json!({ "first_received_at_secs": { "$lte": floor } });
    let (found, left) =
        remove::query::<H, EvidenceRow>(host, ROWS, &expired, RECORDS_PER_DRIVE).await?;
    more |= left;
    for (row_id, row) in found {
        if now_ms() >= deadline_ms {
            return Ok(true);
        }
        let expired =
            Expired { list: ROWS, row_id: &row_id, record_id: &row.record_id, key: &row.key };
        expire(host, &expired, now).await?;
    }
    // A published opinion goes after the retention time. One that was taken
    // away while sealed has no publication time, and goes when its deal closes.
    let published = json!({ "publish_at_secs": { "$lte": floor } });
    let taken = json!({ "taken_sealed": 1, "remove_after_secs": { "$lte": now } });
    for filter in [published, taken] {
        more |= expire_opinions(host, &filter, now, deadline_ms).await?;
    }
    more |= forget_times(host, now, deadline_ms).await?;
    forget_old_markers(host, now).await?;
    Ok(more)
}

async fn expire_opinions<H: AppHost>(
    host: &H,
    filter: &serde_json::Value,
    now: u64,
    deadline_ms: u64,
) -> Result<bool, Response> {
    let (found, more) =
        remove::query::<H, OpinionRow>(host, OPINIONS, filter, RECORDS_PER_DRIVE).await?;
    for (row_id, row) in found {
        if now_ms() >= deadline_ms {
            return Ok(true);
        }
        let expired =
            Expired { list: OPINIONS, row_id: &row_id, record_id: &row.record_id, key: &row.key };
        expire(host, &expired, now).await?;
    }
    Ok(more)
}

/// Removes the times of deals whose windows are closed for ever and that hold
/// no record. A row that must stay is looked at again a day later, so it does
/// not fill every batch.
async fn forget_times<H: AppHost>(host: &H, now: u64, deadline_ms: u64) -> Result<bool, Response> {
    let due = json!({ "remove_after_secs": { "$lte": now } });
    let (found, more) =
        remove::query::<H, TimesRow>(host, DEAL_TIMES, &due, RECORDS_PER_DRIVE).await?;
    for (deal_key, row) in found {
        if now_ms() >= deadline_ms {
            return Ok(true);
        }
        if holds_records(host, &deal_key, &row).await? {
            let later = json!({ "remove_after_secs": now.saturating_add(POSTPONE_SECS) });
            store::patch(host, DEAL_TIMES, &deal_key, &later).await?;
        } else {
            store::delete(host, DEAL_TIMES, &deal_key).await?;
        }
    }
    Ok(more)
}

/// Whether an evidence record or an opinion of the deal is still stored.
async fn holds_records<H: AppHost>(
    host: &H,
    deal_key: &str,
    row: &TimesRow,
) -> Result<bool, Response> {
    for publisher_did in [&row.quote_author_did, &row.counterparty_did] {
        for target in [Target::Evidence, Target::Opinion] {
            let deal = DealRecord {
                deal_key: deal_key.to_string(),
                publisher_did: publisher_did.clone(),
                target,
            };
            let key = store::read::<H, KeyRow>(host, KEYS, &deal.key_row_id(Kind::Record)).await?;
            if key.is_some_and(|key| key.removed_at_secs.is_none()) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// The list row of a record to remove, and what it names.
struct Expired<'a> {
    list: &'static str,
    row_id: &'a str,
    record_id: &'a str,
    key: &'a str,
}

/// Removes one record with all that was added to it. The key row stays as the
/// marker that refuses the deal and publisher again. The list row goes last,
/// so a removal that stops in the middle is found again.
async fn expire<H: AppHost>(host: &H, expired: &Expired<'_>, now: u64) -> Result<(), Response> {
    let marker = KeyRow {
        record_id: expired.record_id.to_string(),
        key: expired.key.to_string(),
        row_id: expired.row_id.to_string(),
        removed_at_secs: Some(now),
    };
    put_json(host, KEYS, &key_row_id(expired.key, Kind::Record), &marker)
        .await
        .map_err(Response::internal_error)?;
    let by_key = json!({ "key": expired.key });
    delete_matching(host, TEXTS, &by_key).await?;
    delete_matching(host, REPLACED, &by_key).await?;
    for kind in [Kind::Response, Kind::Withdrawal] {
        store::delete(host, KEYS, &key_row_id(expired.key, kind)).await?;
    }
    store::delete(host, expired.list, expired.row_id).await
}

/// Markers and publisher rows are kept no longer than the longest retention.
async fn forget_old_markers<H: AppHost>(host: &H, now: u64) -> Result<(), Response> {
    let floor = now.saturating_sub(MAX_RETENTION_SECS);
    delete_matching(host, KEYS, &json!({ "removed_at_secs": { "$lt": floor } })).await?;
    delete_matching(host, PUBLISHERS, &json!({ "last_published_at_secs": { "$lt": floor } })).await
}

async fn delete_matching<H: AppHost>(
    host: &H,
    collection: &str,
    filter: &serde_json::Value,
) -> Result<(), Response> {
    AppDataLayer::delete_many(host, collection.to_string(), filter.to_string())
        .await
        .map(|_| ())
        .map_err(|e| Response::internal_error(e.to_string()))
}
