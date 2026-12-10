//! `obligation.drive`: one bounded pass over the outbox and the counters.

use syneroym_app_host::{
    AppHost, AppQueued,
    types::{
        proxy::{CallOptions, CallTarget},
        queued::{CallStatus, QueueOptions, QueuedState, ReceiverMailbox},
    },
};
use syneroym_roym_core::{
    clock,
    eep::EepAcknowledgementPayload,
    envelope::Response,
    method::{NoParams, Reply, obligation::DriveOutput},
    paging, record, services,
};

use super::{
    limits,
    store::{
        self, AckRow, HELD, HeldRow, MailboxOfRow, OutRow, SentRow, held_key, mailbox_of_key,
        sent_key,
    },
};

/// The most calls the drive hands to the queue in one run.
const MAX_SENT: usize = 50;
/// The most acknowledgements it reads the status of in one run.
const MAX_POLLED: usize = 50;
/// The most counter rows it deletes in one run.
const MAX_DELETED: usize = 500;

pub(crate) async fn drive<H: AppHost>(host: &H, _: NoParams) -> Reply<DriveOutput> {
    let now = clock::now_secs();
    let (sent, sent_more) = send_outbox(host, now).await?;
    let (polled, polled_more) = poll_acks(host, now).await?;
    let deleted = limits::delete_old_counters(host, now, MAX_DELETED).await?;
    Ok(DriveOutput { sent, polled, deleted, again: sent_more || polled_more })
}

/// Hands each `out:` row that has no `sent:` row to the queue. A full hourly
/// pace to one target leaves the row for a later run.
async fn send_outbox<H: AppHost>(host: &H, now: u64) -> Reply<(u32, bool)> {
    store::ensure_held(host).await.map_err(Response::internal_error)?;
    let rows: Vec<(String, OutRow)> =
        paging::query_all_with_ids(host, HELD, None).await.map_err(Response::internal_error)?;
    let sent_rows: Vec<String> = paging::query_all_with_ids::<H, SentRow>(host, HELD, None)
        .await
        .map_err(Response::internal_error)?
        .into_iter()
        .map(|(id, _)| id)
        .collect();

    let mut sent = 0u32;
    let mut more = false;
    for (row_id, out) in rows {
        if !row_id.starts_with("out:") {
            continue;
        }
        if sent as usize >= MAX_SENT {
            more = true;
            break;
        }
        let Some(key) = row_id.strip_prefix("out:") else { continue };
        if sent_rows.iter().any(|id| id == &sent_key(key)) {
            continue;
        }
        if !limits::take_send(host, &out.target, now).await? {
            continue;
        }
        let params = serde_json::json!([out.request]).to_string();
        let result = AppQueued::enqueue_tracked(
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
        .await;
        if result.is_err() {
            // The queue refused it; the next run tries again.
            continue;
        }
        store::put_row(host, HELD, &sent_key(key), &SentRow { sent_at_secs: now })
            .await
            .map_err(Response::internal_error)?;
        sent += 1;
    }
    Ok((sent, more))
}

/// Reads the status of each acknowledgement that is not final, oldest read
/// first, and copies each new proof and the issuer's mailbox state.
async fn poll_acks<H: AppHost>(host: &H, now: u64) -> Reply<(u32, bool)> {
    let mut rows: Vec<(String, AckRow)> = paging::query_all_with_ids(host, HELD, None)
        .await
        .map_err(Response::internal_error)?
        .into_iter()
        .filter(|(id, _)| id.starts_with("ack:"))
        .collect();
    rows.sort_by_key(|(_, row)| row.last_read_at_secs);

    let sent_ids: Vec<String> = paging::query_all_with_ids::<H, SentRow>(host, HELD, None)
        .await
        .map_err(Response::internal_error)?
        .into_iter()
        .map(|(id, _)| id)
        .collect();

    let mut polled = 0u32;
    let mut more = false;
    for (ack_id, mut row) in rows {
        // A final call gets one more read, so a late final receipt is still
        // copied; after that its row costs nothing.
        if is_final(&row.state) && row.final_read {
            continue;
        }
        if polled as usize >= MAX_POLLED {
            more = true;
            break;
        }
        let sent_id = sent_key(&row.idempotency_key);
        if !sent_ids.iter().any(|id| id == &sent_id) {
            // Not sent yet: step 1 still has the call.
            continue;
        }
        let status = match AppQueued::queued_status(host, row.idempotency_key.clone()).await {
            Ok(status) => status,
            Err(e) => return Err(Response::internal_error(e.to_string())),
        };
        polled += 1;
        match status {
            Some(status) => apply_status(host, &ack_id, &mut row, &status, now).await?,
            None if is_final(&row.state) => {
                // The extra read after a delivered call found no row. Keep
                // the final state and the proofs.
                row.state = "status-lost".to_string();
                row.final_read = true;
                store::put_row(host, HELD, &ack_id, &row)
                    .await
                    .map_err(Response::internal_error)?;
            }
            None => {
                // A status row lives until 14 days after the call ends, so a
                // missing row after a non-final state means the router lost
                // it. Send the same call again under the same key; the
                // issuer's fence makes the repeat a no-op.
                syneroym_app_host::AppDataLayer::delete(host, HELD.to_string(), sent_id)
                    .await
                    .map_err(|e| Response::internal_error(e.to_string()))?;
            }
        }
    }
    Ok((polled, more))
}

async fn apply_status<H: AppHost>(
    host: &H,
    ack_id: &str,
    row: &mut AckRow,
    status: &CallStatus,
    now: u64,
) -> Reply<()> {
    row.state = state_word(&status.state);
    row.last_read_at_secs = now;
    if !is_final(&row.state) {
        row.final_read = false;
    }
    for proof in &status.deposit_proofs {
        if !row.proofs.contains(proof) {
            row.proofs.push(proof.clone());
        }
    }
    if let Some(issuer) = ack_issuer(host, row).await? {
        let value = match &status.receiver_mailbox {
            ReceiverMailbox::Mailbox(did) => Some(did.clone()),
            ReceiverMailbox::NoMailbox => Some("none".to_string()),
            ReceiverMailbox::Unknown => None,
        };
        if let Some(value) = value {
            let mailbox = MailboxOfRow { value, read_at_secs: now };
            store::put_row(host, HELD, &mailbox_of_key(&issuer), &mailbox)
                .await
                .map_err(Response::internal_error)?;
        }
    }
    store::put_row(host, HELD, ack_id, row).await.map_err(Response::internal_error)
}

/// The issuer of the version an acknowledgement names, read from the held
/// row so the mailbox fact lands on the right issuer.
async fn ack_issuer<H: AppHost>(host: &H, row: &AckRow) -> Reply<Option<String>> {
    let Ok(env) = record::Envelope::from_json(&row.ack_envelope) else { return Ok(None) };
    let Ok(payload) = serde_json::from_value::<EepAcknowledgementPayload>(env.payload) else {
        return Ok(None);
    };
    let held =
        store::get_row::<H, HeldRow>(host, HELD, &held_key(&payload.eep_id, payload.version))
            .await
            .map_err(Response::internal_error)?;
    Ok(held.map(|row| row.issuer_did))
}

/// The wire word of a queued call's state.
#[must_use]
pub(crate) fn state_word(state: &QueuedState) -> String {
    match state {
        QueuedState::Pending => "pending",
        QueuedState::Deposited => "deposited",
        QueuedState::Delivered => "delivered",
        QueuedState::Rejected(_) => "rejected",
        QueuedState::GivenUp => "given-up",
    }
    .to_string()
}

/// A state that no later run polls again.
#[must_use]
pub(crate) fn is_final(state: &str) -> bool {
    matches!(state, "delivered" | "rejected" | "given-up" | "status-lost")
}

#[cfg(test)]
mod tests;
