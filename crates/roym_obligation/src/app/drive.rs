//! `obligation.drive`: one bounded pass over the outbox and the counters.

use syneroym_app_host::{
    AppDataLayer, AppHost, AppQueued,
    types::{
        proxy::{CallOptions, CallTarget},
        queued::{CallStatus, QueueOptions, QueuedState, ReceiverMailbox},
    },
};
use syneroym_roym_core::{
    clock,
    eep::{CLAIM_HOLD_AFTER_QUOTE_EXPIRY_SECS, EepAcknowledgementPayload},
    envelope::Response,
    method::{NoParams, Reply, obligation::DriveOutput},
    paging, record, services,
};

use super::{
    limits,
    store::{
        self, AckRow, ClaimRow, ConfirmedRow, EEPS, FreeRow, FreeWhy, HELD, HeldRow, MailboxOfRow,
        OPEN_CLAIMS, OpenClaimRow, OutRow, SentRow, confirmed_key, free_key, held_key,
        mailbox_of_key, sent_key,
    },
};

/// The most calls the drive hands to the queue in one run.
const MAX_SENT: usize = 50;
/// The most acknowledgements it reads the status of in one run.
const MAX_POLLED: usize = 50;
/// The most counter rows it deletes in one run.
const MAX_DELETED: usize = 500;
/// The most lapsed unconfirmed claims it frees in one run.
const MAX_LAPSED: usize = 100;

pub(crate) async fn drive<H: AppHost>(host: &H, _: NoParams) -> Reply<DriveOutput> {
    let now = clock::now_secs();
    store::ensure_eeps(host).await.map_err(Response::internal_error)?;
    store::ensure_held(host).await.map_err(Response::internal_error)?;
    store::ensure_open_claims(host).await.map_err(Response::internal_error)?;
    let held = read_held(host).await?;
    let (sent, sent_more) = send_outbox(host, now, &held.out, &held.sent).await?;
    let (polled, polled_more) = poll_acks(host, now, &held.acks, &held.sent).await?;
    let deleted = limits::delete_old_counters(host, now, MAX_DELETED).await?;
    let lapsed_more = lapse_claims(host, now).await?;
    Ok(DriveOutput { sent, polled, deleted, again: sent_more || polled_more || lapsed_more })
}

/// The rows of `held` one run needs, read once and split by id prefix.
#[derive(Default)]
struct HeldRows {
    out: Vec<(String, OutRow)>,
    sent: Vec<String>,
    acks: Vec<(String, AckRow)>,
}

async fn read_held<H: AppHost>(host: &H) -> Reply<HeldRows> {
    let rows = paging::filter_map(host, HELD, None, |row| Some((row.id, row.payload)))
        .await
        .map_err(Response::internal_error)?;
    let mut held = HeldRows::default();
    for (id, payload) in rows {
        if id.starts_with("out:") {
            if let Ok(row) = serde_json::from_slice::<OutRow>(&payload) {
                held.out.push((id, row));
            }
        } else if id.starts_with("sent:") {
            held.sent.push(id);
        } else if id.starts_with("ack:")
            && let Ok(row) = serde_json::from_slice::<AckRow>(&payload)
        {
            held.acks.push((id, row));
        }
    }
    held.acks.sort_by_key(|(_, row)| row.last_read_at_secs);
    Ok(held)
}

/// Hands each `out:` row that has no `sent:` row to the queue. A full hourly
/// pace to one target leaves the row for a later run.
async fn send_outbox<H: AppHost>(
    host: &H,
    now: u64,
    rows: &[(String, OutRow)],
    sent_rows: &[String],
) -> Reply<(u32, bool)> {
    let mut sent = 0u32;
    let mut more = false;
    for (row_id, out) in rows {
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
async fn poll_acks<H: AppHost>(
    host: &H,
    now: u64,
    rows: &[(String, AckRow)],
    sent_ids: &[String],
) -> Reply<(u32, bool)> {
    let mut polled = 0u32;
    let mut more = false;
    for (ack_id, row) in rows {
        let mut row = row.clone();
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
            Some(status) => apply_status(host, ack_id.as_str(), &mut row, &status, now).await?,
            None if is_final(&row.state) => {
                // The extra read after a delivered call found no row. Keep
                // the final state and the proofs.
                row.state = "status-lost".to_string();
                row.final_read = true;
                store::put_row(host, HELD, ack_id.as_str(), &row)
                    .await
                    .map_err(Response::internal_error)?;
            }
            None => {
                // A status row lives until 14 days after the call ends, so a
                // missing row after a non-final state means the router lost
                // it. Send the same call again under the same key; the
                // issuer's fence makes the repeat a no-op.
                AppDataLayer::delete(host, HELD.to_string(), sent_id)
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
    // A read that already saw a final state is the one extra read that call
    // gets; after it, the row costs nothing.
    let was_final = is_final(&row.state);
    row.state = state_word(&status.state);
    row.last_read_at_secs = now;
    row.final_read = was_final;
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

/// Frees unconfirmed claims whose quote expiry plus 30 days has passed.
async fn lapse_claims<H: AppHost>(host: &H, now: u64) -> Reply<bool> {
    let open = paging::filter_map(host, OPEN_CLAIMS, None, |row| {
        let parsed = serde_json::from_slice::<OpenClaimRow>(&row.payload).ok()?;
        Some((row.id, parsed))
    })
    .await
    .map_err(Response::internal_error)?;

    let mut lapsed = 0usize;
    let mut more = false;
    for (id, open_row) in open {
        let Some(suffix) = id.strip_prefix("claim:") else { continue };
        let Some((eep_id, version, round)) = parse_claim_suffix(suffix) else { continue };
        let Some(claim) = store::get_row::<H, ClaimRow>(host, EEPS, &id)
            .await
            .map_err(Response::internal_error)?
        else {
            // Delete an orphan pointer only once its own expiry plus 30 days
            // has passed, so a drive run overlapping `claim_at` cannot drop
            // a pointer before `claim_at` creates its `claim:` row.
            if now
                >= open_row.quote_expires_at_secs.saturating_add(CLAIM_HOLD_AFTER_QUOTE_EXPIRY_SECS)
            {
                store::delete_row(host, OPEN_CLAIMS, &id)
                    .await
                    .map_err(Response::internal_error)?;
            }
            continue;
        };
        let already_done =
            store::get_row::<H, FreeRow>(host, EEPS, &free_key(eep_id, version, round))
                .await
                .map_err(Response::internal_error)?
                .is_some()
                || store::get_row::<H, ConfirmedRow>(
                    host,
                    EEPS,
                    &confirmed_key(eep_id, version, round),
                )
                .await
                .map_err(Response::internal_error)?
                .is_some();
        if already_done {
            store::delete_row(host, OPEN_CLAIMS, &id).await.map_err(Response::internal_error)?;
            continue;
        }
        // Read the expiry from the `claim:` fence row rather than `open_row`
        // so a racing loser overwriting the pointer cannot shorten or extend
        // the winner's hold.
        if now < claim.quote_expires_at_secs.saturating_add(CLAIM_HOLD_AFTER_QUOTE_EXPIRY_SECS) {
            continue;
        }
        if lapsed >= MAX_LAPSED {
            more = true;
            break;
        }
        let free = FreeRow { why: FreeWhy::Lapsed, at_secs: now };
        let bytes = store::row_bytes(&free).map_err(Response::internal_error)?;
        let _ = store::create_rows(host, EEPS, vec![(free_key(eep_id, version, round), bytes)])
            .await
            .map_err(Response::internal_error)?;
        store::delete_row(host, OPEN_CLAIMS, &id).await.map_err(Response::internal_error)?;
        lapsed += 1;
    }
    Ok(more)
}

fn parse_claim_suffix(suffix: &str) -> Option<(&str, u32, u32)> {
    let (rest, round_str) = suffix.rsplit_once(':')?;
    let (eep_id, version_str) = rest.rsplit_once(':')?;
    let version = version_str.parse::<u32>().ok()?;
    let round = round_str.parse::<u32>().ok()?;
    Some((eep_id, version, round))
}

#[cfg(test)]
mod tests;
