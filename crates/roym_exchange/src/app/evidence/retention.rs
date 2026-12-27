//! What the drive removes: records past the retention time of the settings,
//! old removal markers, and the texts that `remove-signer` left.

use serde_json::json;
use syneroym_app_host::{AppDataLayer, AppHost};
use syneroym_roym_core::{
    clock, envelope::Response, exchange::MAX_RETENTION_SECS, method::exchange::ExchangeSettings,
};

use super::{
    remove::{self, ROWS_PER_STEP},
    rows::{self, EvidenceRow, KEYS, KeyRow, Kind, PUBLISHERS, REPLACED, ROWS, TEXTS, key_row_id},
    store,
};
use crate::app::put_json;

/// The most records removed in one drive.
const RECORDS_PER_DRIVE: u32 = 100;
/// The most time one drive spends here, so that the feed keeps its turn.
const BUDGET_MS: u64 = 500;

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

fn now_ms() -> u64 {
    clock::now_ms().max(0) as u64
}

async fn step<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    deadline_ms: u64,
) -> Result<bool, Response> {
    rows::ensure(host).await.map_err(Response::internal_error)?;
    let (_, mut more) = remove::clear_pending(host, ROWS_PER_STEP).await?;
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
        expire(host, &row_id, &row, now).await?;
    }
    forget_old_markers(host, now).await?;
    Ok(more)
}

/// Removes one record with all that was added to it. The key row stays as the
/// marker that refuses the deal and publisher again. The list row goes last,
/// so a removal that stops in the middle is found again.
async fn expire<H: AppHost>(
    host: &H,
    row_id: &str,
    row: &EvidenceRow,
    now: u64,
) -> Result<(), Response> {
    let marker = KeyRow {
        record_id: row.record_id.clone(),
        key: row.key.clone(),
        row_id: row_id.to_string(),
        removed_at_secs: Some(now),
    };
    put_json(host, KEYS, &key_row_id(&row.key, Kind::Evidence), &marker)
        .await
        .map_err(Response::internal_error)?;
    let by_key = json!({ "key": row.key });
    delete_matching(host, TEXTS, &by_key).await?;
    delete_matching(host, REPLACED, &by_key).await?;
    for kind in [Kind::Response, Kind::Withdrawal] {
        store::delete(host, KEYS, &key_row_id(&row.key, kind)).await?;
    }
    store::delete(host, ROWS, row_id).await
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
