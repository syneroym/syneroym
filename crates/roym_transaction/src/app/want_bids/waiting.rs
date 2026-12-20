//! Queued automatic declines and their per-sender daily counter.

use serde::{Deserialize, Serialize};
use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{envelope::Response, paging, transaction::decline::DECLINE_CODES};

use super::{
    COUNTER_RETENTION_SECS, DAY_SECS, MAX_COUNTER_PRUNE, MAX_WANT_DECLINE_TRIES,
    MAX_WANT_DECLINES_PER_RUN, WANT_DECLINE_COUNT_KIND, WANT_DECLINE_KIND,
};
use crate::app::{LEDGER, decline_ops, delete_row, get_row, put_row};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct WantDeclineRow {
    pub(crate) kind: String,
    pub(crate) intent_id: String,
    pub(crate) quote_record_id: String,
    pub(crate) code: String,
    #[serde(alias = "at_secs")]
    pub(crate) created_at_secs: u64,
    #[serde(default)]
    pub(crate) tries: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct WantDeclineCountRow {
    pub(crate) kind: String,
    pub(crate) sender_did: String,
    pub(crate) day_start_secs: u64,
    pub(crate) count: u64,
    #[serde(alias = "at_secs")]
    pub(crate) created_at_secs: u64,
}

pub(crate) fn want_decline_id(quote_record_id: &str) -> String {
    format!("want-decline:{quote_record_id}")
}

pub(crate) fn want_decline_count_id(sender_did: &str, day_start_secs: u64) -> String {
    format!("want-decline-count:{sender_did}:{day_start_secs}")
}

pub(crate) fn day_start(now: u64) -> u64 {
    now / DAY_SECS * DAY_SECS
}

/// Writes one want-decline ledger row unless it already exists, and counts
/// the sender's automatic decline for that UTC day. Returns true when this
/// call wrote the row.
pub(crate) async fn queue_want_decline<H: AppHost>(
    host: &H,
    intent_id: &str,
    quote_record_id: &str,
    sender_did: &str,
    code: &str,
    now: u64,
) -> Result<bool, String> {
    if !DECLINE_CODES.contains(&code) {
        return Err(format!("unknown decline code '{code}'"));
    }
    let id = want_decline_id(quote_record_id);
    if get_row::<WantDeclineRow, _>(host, LEDGER, &id).await?.is_some() {
        return Ok(false);
    }
    let row = WantDeclineRow {
        kind: WANT_DECLINE_KIND.to_string(),
        intent_id: intent_id.to_string(),
        quote_record_id: quote_record_id.to_string(),
        code: code.to_string(),
        created_at_secs: now,
        tries: 0,
    };
    put_row(host, LEDGER, &id, &row).await?;
    increment_counter(host, sender_did, now).await?;
    Ok(true)
}

async fn increment_counter<H: AppHost>(host: &H, sender_did: &str, now: u64) -> Result<(), String> {
    let day = day_start(now);
    let id = want_decline_count_id(sender_did, day);
    let existing: Option<WantDeclineCountRow> = get_row(host, LEDGER, &id).await?;
    let count = existing.as_ref().map_or(0, |r| r.count) + 1;
    let created_at_secs = existing.as_ref().map_or(now, |r| r.created_at_secs);
    let row = WantDeclineCountRow {
        kind: WANT_DECLINE_COUNT_KIND.to_string(),
        sender_did: sender_did.to_string(),
        day_start_secs: day,
        count,
        created_at_secs,
    };
    put_row(host, LEDGER, &id, &row).await
}

pub(crate) async fn auto_decline_count<H: AppHost>(
    host: &H,
    sender_did: &str,
    now: u64,
) -> Result<u64, String> {
    let id = want_decline_count_id(sender_did, day_start(now));
    let row: Option<WantDeclineCountRow> = get_row(host, LEDGER, &id).await?;
    Ok(row.map_or(0, |r| r.count))
}

/// Sends up to `MAX_WANT_DECLINES_PER_RUN` queued want-decline cards, oldest
/// first, and returns true while any row remains for the drive.
pub(crate) async fn decline_waiting<H: AppHost>(host: &H, now: u64) -> bool {
    prune_counters(host, now).await;
    let mut rows = match pending_rows(host).await {
        Ok(rows) => rows,
        Err(_) => return false,
    };
    rows.sort_by(|a, b| a.1.created_at_secs.cmp(&b.1.created_at_secs).then_with(|| a.0.cmp(&b.0)));
    let total = rows.len();
    let mut removed = 0usize;
    for (id, mut row) in rows.into_iter().take(MAX_WANT_DECLINES_PER_RUN) {
        match decline_ops::decline_with_code(host, &row.quote_record_id, &row.code, now).await {
            Ok(_) => {
                if delete_row(host, LEDGER, &id).await.is_ok() {
                    removed += 1;
                }
            }
            Err(resp) => {
                if cannot_change(&resp) || row.tries.saturating_add(1) >= MAX_WANT_DECLINE_TRIES {
                    if delete_row(host, LEDGER, &id).await.is_ok() {
                        removed += 1;
                    }
                } else {
                    row.tries = row.tries.saturating_add(1);
                    let _ = put_row(host, LEDGER, &id, &row).await;
                }
            }
        }
    }
    removed < total
}

fn cannot_change(resp: &Response) -> bool {
    resp.error.as_ref().is_some_and(|err| err.code == -32602)
}

pub(crate) async fn pending_declines_for<H: AppHost>(
    host: &H,
    intent_id: &str,
) -> Result<usize, String> {
    let rows = pending_rows(host).await?;
    Ok(rows.into_iter().filter(|(_, row)| row.intent_id == intent_id).count())
}

async fn pending_rows<H: AppHost>(host: &H) -> Result<Vec<(String, WantDeclineRow)>, String> {
    let filter = json!({ "kind": WANT_DECLINE_KIND }).to_string();
    paging::query_all_with_ids(host, LEDGER, Some(filter)).await
}

async fn prune_counters<H: AppHost>(host: &H, now: u64) {
    let filter = json!({ "kind": WANT_DECLINE_COUNT_KIND }).to_string();
    let Ok(mut rows) =
        paging::query_all_with_ids::<_, WantDeclineCountRow>(host, LEDGER, Some(filter)).await
    else {
        return;
    };
    rows.retain(|(_, row)| row.day_start_secs.saturating_add(COUNTER_RETENTION_SECS) < now);
    rows.sort_by_key(|(_, row)| row.day_start_secs);
    for (id, _) in rows.into_iter().take(MAX_COUNTER_PRUNE) {
        let _ = delete_row(host, LEDGER, &id).await;
    }
}
