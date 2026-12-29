//! Asks the home exchanges about the ended deals whose question is due, the
//! oldest first, and removes the watches that ended long ago.

use serde_json::json;
use syneroym_app_host::{
    AppDataLayer, AppHost,
    types::data_layer::{QueryOptions, SqlValue},
};
use syneroym_roym_core::{clock, method::exchange::opinions::OpinionStanding};

use super::record_calls::has_time;
use crate::app::reputation_client::{
    opinion_state,
    watches::{self, DEAL_WATCHES},
};

#[cfg(test)]
mod tests;

const LATE_AFTER_SECS: u64 = 86_400;
const KEEP_ENDED_SECS: u64 = 30 * 86_400;
const MAX_REMOVED_PER_DRIVE: u32 = 100;

/// The watch whose question is more than a day late, the oldest of them.
pub(super) async fn late<H: AppHost>(host: &H, now: u64) -> Result<Option<String>, String> {
    watches::ensure(host).await?;
    let before = now.saturating_sub(LATE_AFTER_SECS);
    Ok(due(host, before, 1).await?.pop())
}

/// The deals whose question was due at `at`, the oldest first.
async fn due<H: AppHost>(host: &H, at: u64, limit: u32) -> Result<Vec<String>, String> {
    // A query gives rows in no order, so the grouping step sorts them.
    let pipeline = json!({
        "$match": { "next_ask_at_secs": { "$lte": at } },
        "$group": { "_id": "agreement", "due": { "$min": "next_ask_at_secs" } },
        "$sort": { "due": 1 },
        "$limit": limit,
    });
    let answer = AppDataLayer::aggregate(host, DEAL_WATCHES.to_string(), pipeline.to_string())
        .await
        .map_err(|e| e.to_string())?;
    Ok(answer
        .rows
        .into_iter()
        .filter_map(|row| match row.into_iter().next() {
            Some(SqlValue::Text(agreement)) => Some(agreement),
            _ => None,
        })
        .collect())
}

/// Asks about one deal, or ends its watch when the time to write is over.
/// Answers whether a call was made.
pub(super) async fn ask<H: AppHost>(host: &H, agreement: &str) -> Result<bool, String> {
    let Some(mut row) = watches::load(host, agreement).await? else { return Ok(false) };
    let now = clock::now_secs();
    if row.is_over(now) {
        row.end(now);
        watches::store(host, &row).await?;
        return Ok(false);
    }
    match opinion_state::ask_state(host, agreement, &row.watch.home_exchange).await {
        Ok((answer, _)) => row.answered(&OpinionStanding::from(&answer), now),
        // A node that is off is normal. The question is asked again.
        Err(_) => row.failed(now),
    }
    watches::store(host, &row).await?;
    Ok(true)
}

/// The questions at the end of a drive, at most `left` of them.
pub(super) async fn run<H: AppHost>(
    host: &H,
    deadline_ms: u64,
    left: u32,
    warnings: &mut Vec<String>,
) {
    if let Err(e) = step(host, deadline_ms, left).await {
        warnings.push(format!("deal-watches: {e}"));
    }
}

async fn step<H: AppHost>(host: &H, deadline_ms: u64, left: u32) -> Result<(), String> {
    watches::ensure(host).await?;
    let now = clock::now_secs();
    remove_old(host, now).await?;
    if left == 0 {
        return Ok(());
    }
    for agreement in due(host, now, left).await? {
        if !has_time(deadline_ms) {
            break;
        }
        ask(host, &agreement).await?;
    }
    Ok(())
}

async fn remove_old<H: AppHost>(host: &H, now: u64) -> Result<(), String> {
    let filter = json!({ "ended_at_secs": { "$lt": now.saturating_sub(KEEP_ENDED_SECS) } });
    let opts = QueryOptions {
        filter: Some(filter.to_string()),
        limit: Some(MAX_REMOVED_PER_DRIVE),
        cursor: None,
    };
    let page = AppDataLayer::query(host, DEAL_WATCHES.to_string(), opts)
        .await
        .map_err(|e| e.to_string())?;
    for record in page.records {
        watches::remove(host, &record.id).await?;
    }
    Ok(())
}
