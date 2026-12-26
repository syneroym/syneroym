//! Reads what became of the calls that were sent.

use serde_json::json;
use syneroym_app_host::{
    AppHost, AppQueued,
    types::queued::{CallStatus, QueuedState},
};
use syneroym_roym_core::{clock, method::exchange::MatchingCounts, paging};

use super::{
    super::super::{NOTIFY_QUEUE, put_json},
    MAX_POLLS_PER_DRIVE, QueueRow, QueueState, delete_row, write_stop,
};

/// Rows read per page while choosing which sent rows to poll.
const POLL_PAGE: u32 = 100;

fn poll_order(row: &QueueRow) -> (u64, &str) {
    (row.last_polled_secs, row.key.as_str())
}

fn keep_oldest(candidates: &mut Vec<QueueRow>, row: QueueRow) {
    if candidates.len() < MAX_POLLS_PER_DRIVE {
        candidates.push(row);
        return;
    }
    let mut worst = 0;
    for i in 1..candidates.len() {
        if poll_order(&candidates[i]) > poll_order(&candidates[worst]) {
            worst = i;
        }
    }
    if poll_order(&row) < poll_order(&candidates[worst]) {
        candidates[worst] = row;
    }
}

pub(super) async fn poll_sent<H: AppHost>(
    host: &H,
    now: u64,
    deadline_ms: u64,
    counts: &mut MatchingCounts,
    warnings: &mut Vec<String>,
) -> Result<(), String> {
    let filter = json!({
        "$and": [
            { "state": "sent" },
            { "stopped": false },
        ]
    })
    .to_string();
    let mut candidates: Vec<QueueRow> = Vec::with_capacity(MAX_POLLS_PER_DRIVE);
    let mut pages = paging::Pages::new(host, NOTIFY_QUEUE, Some(filter)).with_page_size(POLL_PAGE);
    while let Some(records) = pages.next_page().await? {
        for record in records {
            if let Ok(row) = serde_json::from_slice::<QueueRow>(&record.payload) {
                keep_oldest(&mut candidates, row);
            }
        }
    }
    candidates.sort_by(|a, b| poll_order(a).cmp(&poll_order(b)));
    for mut row in candidates {
        if clock::now_ms().max(0) as u64 >= deadline_ms {
            break;
        }
        let status = match AppQueued::queued_status(host, row.key.clone()).await {
            Ok(status) => status,
            Err(e) => {
                warnings.push(format!("queue status {}: {e}", row.key));
                row.last_polled_secs = now;
                if let Err(put_err) = put_json(host, NOTIFY_QUEUE, &row.key, &row).await {
                    warnings.push(format!("queue status row {}: {put_err}", row.key));
                }
                continue;
            }
        };
        if let Err(e) = poll_one(host, &mut row, status, now, counts).await {
            warnings.push(format!("poll {}: {e}", row.key));
        }
    }
    Ok(())
}

async fn poll_one<H: AppHost>(
    host: &H,
    row: &mut QueueRow,
    status: Option<CallStatus>,
    now: u64,
    counts: &mut MatchingCounts,
) -> Result<(), String> {
    let Some(status) = status else {
        row.state = QueueState::Done;
        row.matched_envelope = None;
        row.last_polled_secs = now;
        put_json(host, NOTIFY_QUEUE, &row.key, row).await?;
        return Ok(());
    };
    match status.state {
        QueuedState::Delivered => {
            row.state = QueueState::Done;
            row.matched_envelope = None;
            row.last_polled_secs = now;
            put_json(host, NOTIFY_QUEUE, &row.key, row).await?;
        }
        QueuedState::Rejected { .. } => {
            write_stop(host, &row.inbox_address, &row.own_intent_id, &row.own_record_id, now)
                .await?;
            row.stopped = true;
            row.matched_envelope = None;
            row.last_polled_secs = now;
            put_json(host, NOTIFY_QUEUE, &row.key, row).await?;
            counts.notifications_stopped = counts.notifications_stopped.saturating_add(1);
        }
        QueuedState::GivenUp => {
            delete_row(host, &row.key).await?;
        }
        QueuedState::Pending | QueuedState::Deposited => {
            row.last_polled_secs = now;
            put_json(host, NOTIFY_QUEUE, &row.key, row).await?;
        }
    }
    Ok(())
}
