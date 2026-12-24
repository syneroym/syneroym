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
    let mut rows: Vec<QueueRow> = paging::query_all(host, NOTIFY_QUEUE, Some(filter)).await?;
    rows.sort_by(|a, b| {
        a.last_polled_secs.cmp(&b.last_polled_secs).then_with(|| a.key.cmp(&b.key))
    });
    for mut row in rows.into_iter().take(MAX_POLLS_PER_DRIVE) {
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
        row.last_polled_secs = now;
        put_json(host, NOTIFY_QUEUE, &row.key, row).await?;
        return Ok(());
    };
    match status.state {
        QueuedState::Delivered => {
            row.state = QueueState::Done;
            row.last_polled_secs = now;
            put_json(host, NOTIFY_QUEUE, &row.key, row).await?;
        }
        QueuedState::Rejected { .. } => {
            write_stop(host, &row.inbox_address, &row.own_intent_id, &row.own_record_id, now)
                .await?;
            row.stopped = true;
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
