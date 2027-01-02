//! The `obligation.drive` outbox: the rows that hold work to send, the
//! issuer-side `out:` rows, and the tracking rows the poll reads.

use serde_json::{Value, json};
use syneroym_app_host::{
    AppHost, AppQueued,
    types::{
        proxy::{CallOptions, CallTarget},
        queued::QueueOptions,
    },
};
use syneroym_roym_core::{envelope::Response, method::Reply, paging, services};

use super::{
    super::{
        demand::decline::{self, DeclineTarget},
        limits, split,
        store::{
            self, EEPS, OUTBOX, OutRow, PendingDeclineRow, PendingOutboxRow, PendingRowIndex,
            PendingSplitRow, PollOutboxRow, SentRow, out_key, pending_decline_row_key,
            poll_outbox_key, sent_key,
        },
    },
    cleanup::GcRow,
};

/// An orphaned `outbox` `pending:` row stays one day before cleanup.
pub(crate) const OUTBOX_ORPHAN_TTL_SECS: u64 = 86_400;

#[derive(Default)]
pub(super) struct OutboxRows {
    pub(super) pending: Vec<(String, PendingOutboxRow)>,
    pub(super) polls: Vec<(String, PollOutboxRow)>,
    pub(super) declines: Vec<(String, PendingDeclineRow)>,
    pub(super) splits: Vec<(String, PendingSplitRow)>,
    pub(super) gc: Vec<(String, GcRow)>,
}

pub(super) async fn read_outbox<H: AppHost>(host: &H) -> Reply<OutboxRows> {
    let rows = paging::filter_map(host, OUTBOX, None, |row| Some((row.id, row.payload)))
        .await
        .map_err(Response::internal_error)?;
    let mut outbox = OutboxRows::default();
    for (id, payload) in rows {
        if id.starts_with("pending:") {
            if let Ok(row) = serde_json::from_slice::<PendingOutboxRow>(&payload) {
                outbox.pending.push((id, row));
            }
        } else if id.starts_with("poll:") {
            if let Ok(row) = serde_json::from_slice::<PollOutboxRow>(&payload) {
                outbox.polls.push((id, row));
            }
        } else if id.starts_with("pendingdecline:") {
            if let Ok(index) = serde_json::from_slice::<PendingRowIndex>(&payload) {
                match store::get_row::<H, PendingDeclineRow>(host, EEPS, &index.row_id)
                    .await
                    .map_err(Response::internal_error)?
                {
                    Some(row) => outbox.declines.push((id, row)),
                    None => {
                        store::delete_row(host, OUTBOX, &id)
                            .await
                            .map_err(Response::internal_error)?;
                    }
                }
            }
        } else if id.starts_with("pendingreissue:")
            && let Ok(index) = serde_json::from_slice::<PendingRowIndex>(&payload)
        {
            if store::get_row::<H, Value>(host, EEPS, &index.row_id)
                .await
                .map_err(Response::internal_error)?
                .is_none()
            {
                store::delete_row(host, OUTBOX, &id).await.map_err(Response::internal_error)?;
            }
        } else if id.starts_with("pendingsplit:")
            && let Ok(index) = serde_json::from_slice::<PendingRowIndex>(&payload)
        {
            match store::get_row::<H, PendingSplitRow>(host, EEPS, &index.row_id)
                .await
                .map_err(Response::internal_error)?
            {
                Some(row) => outbox.splits.push((id, row)),
                None => {
                    store::delete_row(host, OUTBOX, &id).await.map_err(Response::internal_error)?;
                }
            }
        } else if id.starts_with("gc:")
            && let Ok(row) = serde_json::from_slice::<GcRow>(&payload)
        {
            outbox.gc.push((id, row));
        }
    }
    Ok(outbox)
}

/// Signs and queues the coded declines an earlier wire call could not sign
/// itself. The cap is the same daily counter the wire handler took. A row
/// whose store or signing fails stays for the next normal pass, so one bad
/// row does not stop the rest of the drive or ask for another run.
pub(super) async fn queue_pending_declines<H: AppHost>(
    host: &H,
    now: u64,
    rows: &[(String, PendingDeclineRow)],
    max: usize,
) -> Reply<bool> {
    for (key, row) in rows.iter().take(max) {
        let target = DeclineTarget {
            record_id: &row.record_id,
            holder_did: &row.holder_did,
            eep_id: &row.eep_id,
            version: row.version,
            reply_to: &row.reply_to,
            answer_by_secs: row.answer_by_secs,
        };
        if decline::store_and_queue(host, target, Some(row.code), None, now).await.is_err() {
            continue;
        }
        store::delete_row(host, OUTBOX, key).await.map_err(Response::internal_error)?;
        store::delete_row(host, EEPS, &pending_decline_row_key(&row.record_id))
            .await
            .map_err(Response::internal_error)?;
    }
    Ok(rows.len() > max)
}

/// Signs the splits an earlier wire call admitted. A row whose signing or
/// store fails stays for the next normal pass, so one bad row does not stop
/// the rest of the drive or ask for another run.
pub(super) async fn queue_pending_splits<H: AppHost>(
    host: &H,
    now: u64,
    rows: &[(String, PendingSplitRow)],
    max: usize,
) -> Reply<bool> {
    for (key, row) in rows.iter().take(max) {
        let _ = split::process_pending_split(host, key, row, now).await;
    }
    Ok(rows.len() > max)
}

pub(super) async fn enqueue_out_row<H: AppHost>(host: &H, key: &str, out: &OutRow) -> bool {
    let params = json!([out.request]).to_string();
    AppQueued::enqueue_tracked(
        host,
        CallTarget::Service(out.target.clone()),
        services::OBLIGATION.interface.to_string(),
        "invoke".to_string(),
        params,
        Some(CallOptions {
            protocol: None,
            idempotent: true,
            timeout_ms: None,
            routing_key: None,
            idempotency_key: Some(key.to_string()),
        }),
        QueueOptions {
            deposit_first: out.deposit_first,
            retry_until_secs: Some(out.retry_until_secs),
        },
    )
    .await
    .is_ok()
}

/// Sends unsent issuer-side `out:` rows pointed to by `outbox` `pending:`
/// entries, writing `poll:` before `sent:` and cleaning up `pending:`.
pub(super) async fn send_outbox_index<H: AppHost>(
    host: &H,
    now: u64,
    rows: &[(String, PendingOutboxRow)],
    max_sent: usize,
) -> Reply<(u32, bool)> {
    let mut sent = 0u32;
    let mut more = false;
    for (pending_id, pending) in rows {
        let Some(key) = pending_id.strip_prefix("pending:") else { continue };
        let Some(out) = store::get_row::<H, OutRow>(host, &pending.collection, &out_key(key))
            .await
            .map_err(Response::internal_error)?
        else {
            if now >= pending.created_at_secs.saturating_add(OUTBOX_ORPHAN_TTL_SECS) {
                store::delete_row(host, OUTBOX, pending_id)
                    .await
                    .map_err(Response::internal_error)?;
            }
            continue;
        };
        if store::get_row::<H, SentRow>(host, &pending.collection, &sent_key(key))
            .await
            .map_err(Response::internal_error)?
            .is_some()
        {
            finish_outbox_send(host, pending_id, key, &pending.answer_row_id, None, now).await?;
            continue;
        }
        if sent as usize >= max_sent {
            more = true;
            break;
        }
        if !limits::take_send(host, &out.target, now).await? {
            continue;
        }
        if !enqueue_out_row(host, key, &out).await {
            continue;
        }
        finish_outbox_send(
            host,
            pending_id,
            key,
            &pending.answer_row_id,
            Some(&pending.collection),
            now,
        )
        .await?;
        sent += 1;
    }
    Ok((sent, more))
}

async fn finish_outbox_send<H: AppHost>(
    host: &H,
    pending_id: &str,
    key: &str,
    answer_row_id: &str,
    write_sent_in: Option<&str>,
    now: u64,
) -> Reply<()> {
    // Write `poll:` before `sent:` so any crash after `sent:` still polls
    // and cleans `pending:` without re-enqueuing.
    let poll = PollOutboxRow { answer_row_id: answer_row_id.to_string() };
    store::put_row(host, OUTBOX, &poll_outbox_key(key), &poll)
        .await
        .map_err(Response::internal_error)?;
    if let Some(collection) = write_sent_in {
        store::put_row(host, collection, &sent_key(key), &SentRow { sent_at_secs: now })
            .await
            .map_err(Response::internal_error)?;
    }
    store::delete_row(host, OUTBOX, pending_id).await.map_err(Response::internal_error)
}
