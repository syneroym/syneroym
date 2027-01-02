//! `obligation.drive`: one bounded pass over the outbox and the counters.

mod cleanup;
mod outbox;
pub(crate) mod transfer;

use serde_json::{Value, json};
use syneroym_app_host::{
    AppDataLayer, AppHost, AppQueued,
    types::queued::{CallStatus, QueuedState, ReceiverMailbox},
};
use syneroym_roym_core::{
    clock,
    eep::{CLAIM_HOLD_AFTER_QUOTE_EXPIRY_SECS, EepAcknowledgementPayload},
    envelope::Response,
    method::{NoParams, Reply, obligation::DriveOutput},
    paging, record,
};

pub(crate) use self::outbox::OUTBOX_ORPHAN_TTL_SECS;
use self::{
    cleanup::GcRow,
    outbox::{
        enqueue_out_row, queue_pending_declines, queue_pending_splits, read_outbox,
        send_outbox_index,
    },
};
use super::{
    ledger, limits, records,
    store::{
        self, AckRow, ClaimRow, ConfirmedRow, EEPS, FreeRow, FreeWhy, HELD, HeldRow,
        HolderDemandRow, HolderHoldingsRow, HolderSplitRow, MailboxOfRow, OPEN_CLAIMS, OUTBOX,
        OpenClaimRow, OutRow, OwnRequestRow, PendingAckRow, PendingOutboxRow, PollOutboxRow,
        SendState, SentRow, TakeRow, ack_key, confirmed_key, free_key, gc_key, held_key,
        mailbox_of_key, out_key, pending_outbox_key, sent_key,
    },
};

/// The most calls the drive hands to the queue in one run.
const MAX_SENT: usize = 50;
/// The most acknowledgements it reads the status of in one run.
const MAX_POLLED: usize = 50;
/// The most counter rows it deletes in one run.
const MAX_DELETED: usize = 500;
/// The most acknowledgements it signs for wire calls in one run.
const MAX_PENDING_ACKS: usize = 50;
/// The most lapsed unconfirmed claims it frees in one run.
const MAX_LAPSED: usize = 100;

pub(crate) async fn drive<H: AppHost>(host: &H, _: NoParams) -> Reply<DriveOutput> {
    drive_at(host, clock::now_secs()).await
}

pub(crate) async fn drive_at<H: AppHost>(host: &H, now: u64) -> Reply<DriveOutput> {
    store::ensure_eeps(host).await.map_err(Response::internal_error)?;
    store::ensure_held(host).await.map_err(Response::internal_error)?;
    store::ensure_settings(host).await.map_err(Response::internal_error)?;
    store::ensure_open_claims(host).await.map_err(Response::internal_error)?;
    store::ensure_outbox(host).await.map_err(Response::internal_error)?;
    let held = read_held(host).await?;
    let (_queued_acks, queued_acks_more) =
        queue_pending_acks(host, now, &held.pending_acks).await?;
    let initial_outbox = read_outbox(host).await?;
    let pending_declines_more =
        queue_pending_declines(host, now, &initial_outbox.declines, MAX_SENT).await?;
    let pending_splits_more =
        queue_pending_splits(host, now, &initial_outbox.splits, MAX_SENT).await?;
    let outbox = if initial_outbox.declines.is_empty() && initial_outbox.splits.is_empty() {
        initial_outbox
    } else {
        read_outbox(host).await?
    };
    let (held_sent, held_more) = send_outbox(host, now, &held.out, &held.sent).await?;
    let remaining_sent = MAX_SENT.saturating_sub(held_sent as usize);
    let (outbox_sent, outbox_more) =
        send_outbox_index(host, now, &outbox.pending, remaining_sent).await?;
    let (ack_polled, ack_more) = poll_acks(host, now, &held.acks, &held.sent).await?;
    let remaining_after_acks = MAX_POLLED.saturating_sub(ack_polled as usize);
    let (demand_polled, demand_more) =
        poll_holder_rows(host, now, &held.demands, true, &held.sent, remaining_after_acks).await?;
    let remaining_after_demands = remaining_after_acks.saturating_sub(demand_polled as usize);
    let (split_polled, split_more) =
        poll_holder_rows(host, now, &held.splits, false, &held.sent, remaining_after_demands)
            .await?;
    let remaining_after_splits = remaining_after_demands.saturating_sub(split_polled as usize);
    let (holdings_polled, holdings_more) =
        poll_holder_rows(host, now, &held.holdings, false, &held.sent, remaining_after_splits)
            .await?;
    let remaining_after_holdings = remaining_after_splits.saturating_sub(holdings_polled as usize);
    let (take_polled, take_more) =
        poll_holder_rows(host, now, &held.takes, true, &held.sent, remaining_after_holdings)
            .await?;
    let remaining_after_takes = remaining_after_holdings.saturating_sub(take_polled as usize);
    let (ask_polled, ask_more) =
        poll_holder_rows(host, now, &held.asks, true, &held.sent, remaining_after_takes).await?;
    let remaining_polled = remaining_after_takes.saturating_sub(ask_polled as usize);
    let (issuer_polled, issuer_more) =
        poll_issuer_sends(host, now, &outbox.polls, remaining_polled).await?;
    let deleted = limits::delete_old_counters(host, now, MAX_DELETED).await?;
    let lapsed_more = lapse_claims(host, now).await?;
    let known_out: std::collections::HashSet<String> =
        held.out.iter().map(|(id, _)| id.clone()).collect();
    let known_pending: std::collections::HashSet<String> =
        outbox.pending.iter().map(|(id, _)| id.clone()).collect();
    let (transfer_more, transfer_errors) = transfer::process(host, now).await?;
    let held2 = read_held(host).await?;
    let new_out: Vec<_> =
        held2.out.iter().filter(|(id, _)| !known_out.contains(id)).cloned().collect();
    let (held_extra_sent, _) = send_outbox(host, now, &new_out, &held2.sent).await?;
    let outbox2 = read_outbox(host).await?;
    let new_pending: Vec<_> =
        outbox2.pending.iter().filter(|(id, _)| !known_pending.contains(id)).cloned().collect();
    let remaining2 = MAX_SENT.saturating_sub(held_extra_sent as usize);
    let (outbox_extra_sent, outbox_more2) =
        send_outbox_index(host, now, &new_pending, remaining2).await?;
    let (cleaned, cleaned_more, cleanup_errors) = cleanup::run(host, now, &held2, &outbox2).await;
    Ok(DriveOutput {
        sent: held_sent + outbox_sent + held_extra_sent + outbox_extra_sent,
        polled: ack_polled
            + demand_polled
            + split_polled
            + holdings_polled
            + take_polled
            + ask_polled
            + issuer_polled,
        deleted,
        cleaned,
        cleanup_errors,
        transfer_errors,
        again: queued_acks_more
            || held_more
            || outbox_more
            || ack_more
            || demand_more
            || split_more
            || holdings_more
            || take_more
            || ask_more
            || issuer_more
            || pending_declines_more
            || pending_splits_more
            || lapsed_more
            || transfer_more
            || outbox_more2
            || cleaned_more,
    })
}

/// The rows of `held` one run needs, read once and split by id prefix.
#[derive(Default)]
struct HeldRows {
    out: Vec<(String, OutRow)>,
    sent: Vec<(String, SentRow)>,
    acks: Vec<(String, AckRow)>,
    demands: Vec<(String, HolderDemandRow)>,
    splits: Vec<(String, HolderSplitRow)>,
    holdings: Vec<(String, HolderHoldingsRow)>,
    pending_acks: Vec<(String, PendingAckRow)>,
    takes: Vec<(String, TakeRow)>,
    asks: Vec<(String, OwnRequestRow)>,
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
            if let Ok(row) = serde_json::from_slice::<SentRow>(&payload) {
                held.sent.push((id, row));
            }
        } else if id.starts_with("ack:") {
            if let Ok(row) = serde_json::from_slice::<AckRow>(&payload) {
                held.acks.push((id, row));
            }
        } else if id.starts_with("demand:")
            && let Ok(row) = serde_json::from_slice::<HolderDemandRow>(&payload)
        {
            held.demands.push((id, row));
        } else if id.starts_with("split:")
            && let Ok(row) = serde_json::from_slice::<HolderSplitRow>(&payload)
        {
            held.splits.push((id, row));
        } else if id.starts_with("holdings:")
            && let Ok(row) = serde_json::from_slice::<HolderHoldingsRow>(&payload)
        {
            held.holdings.push((id, row));
        } else if id.starts_with("pendingack:")
            && let Ok(row) = serde_json::from_slice::<PendingAckRow>(&payload)
        {
            held.pending_acks.push((id, row));
        } else if id.starts_with("take:")
            && let Ok(row) = serde_json::from_slice::<TakeRow>(&payload)
        {
            held.takes.push((id, row));
        } else if id.starts_with("ask:")
            && let Ok(row) = serde_json::from_slice::<OwnRequestRow>(&payload)
        {
            held.asks.push((id, row));
        }
    }
    held.acks.sort_by_key(|(_, row)| row.send.last_read_at_secs);
    held.demands.sort_by_key(|(_, row)| row.send.last_read_at_secs);
    held.splits.sort_by_key(|(_, row)| row.send.last_read_at_secs);
    held.holdings.sort_by_key(|(_, row)| row.send.last_read_at_secs);
    held.takes.sort_by_key(|(_, row)| row.send.last_read_at_secs);
    held.asks.sort_by_key(|(_, row)| row.send.last_read_at_secs);
    Ok(held)
}

/// Hands each `out:` row that has no `sent:` row to the queue. A full hourly
/// pace to one target leaves the row for a later run.
async fn send_outbox<H: AppHost>(
    host: &H,
    now: u64,
    rows: &[(String, OutRow)],
    sent_rows: &[(String, SentRow)],
) -> Reply<(u32, bool)> {
    let mut sent = 0u32;
    let mut more = false;
    for (row_id, out) in rows {
        if sent as usize >= MAX_SENT {
            more = true;
            break;
        }
        let Some(key) = row_id.strip_prefix("out:") else { continue };
        if sent_rows.iter().any(|(id, _)| id == &sent_key(key)) {
            continue;
        }
        if !limits::take_send(host, &out.target, now).await? {
            continue;
        }
        if !enqueue_out_row(host, key, out).await {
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

struct PollTarget<'a> {
    poll_id: &'a str,
    key: &'a str,
    sent_at_secs: u64,
    answer_row_id: &'a str,
}

async fn finish_poll<H: AppHost>(
    host: &H,
    poll_id: &str,
    key: &str,
    sent_at_secs: Option<u64>,
) -> Reply<()> {
    if let Some(sent_at_secs) = sent_at_secs {
        let gc = GcRow { collection: EEPS.to_string(), sent_at_secs };
        store::put_row(host, OUTBOX, &gc_key(key), &gc).await.map_err(Response::internal_error)?;
    }
    store::delete_row(host, OUTBOX, poll_id).await.map_err(Response::internal_error)
}

async fn poll_issuer_sends<H: AppHost>(
    host: &H,
    now: u64,
    entries: &[(String, PollOutboxRow)],
    max_polled: usize,
) -> Reply<(u32, bool)> {
    let mut polled = 0u32;
    let mut more = false;
    for (poll_id, poll) in entries {
        let Some(key) = poll_id.strip_prefix("poll:") else { continue };
        let sent_at_secs = store::get_row::<H, SentRow>(host, EEPS, &sent_key(key))
            .await
            .map_err(Response::internal_error)?
            .map(|row| row.sent_at_secs);
        let Some(mut value) = store::get_row::<H, Value>(host, EEPS, &poll.answer_row_id)
            .await
            .map_err(Response::internal_error)?
        else {
            finish_poll(host, poll_id, key, sent_at_secs).await?;
            continue;
        };
        let Ok(mut send) = serde_json::from_value::<SendState>(value.clone()) else {
            finish_poll(host, poll_id, key, sent_at_secs).await?;
            continue;
        };
        if is_final(&send.state) && send.final_read {
            finish_poll(host, poll_id, key, sent_at_secs).await?;
            continue;
        }
        let Some(sent_at_secs) = sent_at_secs else {
            continue;
        };
        if polled as usize >= max_polled {
            more = true;
            break;
        }
        let status = AppQueued::queued_status(host, key.to_string())
            .await
            .map_err(|e| Response::internal_error(e.to_string()))?;
        polled += 1;
        let target = PollTarget { poll_id, key, sent_at_secs, answer_row_id: &poll.answer_row_id };
        apply_issuer_poll_outcome(host, &target, &mut value, &mut send, status, now).await?;
    }
    Ok((polled, more))
}

async fn apply_issuer_poll_outcome<H: AppHost>(
    host: &H,
    target: &PollTarget<'_>,
    value: &mut Value,
    send: &mut SendState,
    status: Option<CallStatus>,
    now: u64,
) -> Reply<()> {
    match status {
        Some(status) => {
            apply_send_status(send, &status, false, now);
            write_send_fields(host, EEPS, target.answer_row_id, value, send).await?;
        }
        None if is_final(&send.state) => {
            send.state = "status-lost".to_string();
            send.final_read = true;
            if send.final_at_secs.is_none() {
                send.final_at_secs = Some(now);
            }
            write_send_fields(host, EEPS, target.answer_row_id, value, send).await?;
        }
        None => {
            let pending = PendingOutboxRow {
                collection: EEPS.to_string(),
                answer_row_id: target.answer_row_id.to_string(),
                created_at_secs: now,
            };
            store::put_row(host, OUTBOX, &pending_outbox_key(&send.idempotency_key), &pending)
                .await
                .map_err(Response::internal_error)?;
            store::delete_row(host, EEPS, &sent_key(&send.idempotency_key))
                .await
                .map_err(Response::internal_error)?;
            return Ok(());
        }
    }
    if send.final_read {
        finish_poll(host, target.poll_id, target.key, Some(target.sent_at_secs)).await?;
    }
    Ok(())
}

async fn write_send_fields<H: AppHost>(
    host: &H,
    collection: &str,
    row_id: &str,
    value: &mut Value,
    send: &SendState,
) -> Reply<()> {
    let Some(map) = value.as_object_mut() else {
        return Err(Response::internal_error("issuer answer row is not a json object"));
    };
    map.insert("state".to_string(), json!(send.state));
    map.insert("last_read_at_secs".to_string(), json!(send.last_read_at_secs));
    map.insert("proofs".to_string(), json!(send.proofs));
    map.insert("final_read".to_string(), json!(send.final_read));
    store::put_row(host, collection, row_id, value).await.map_err(Response::internal_error)
}

pub(crate) fn apply_send_status(
    send: &mut SendState,
    status: &CallStatus,
    demand_states: bool,
    now: u64,
) {
    let was_final = is_final(&send.state);
    send.state =
        if demand_states { demand_state_word(&status.state) } else { state_word(&status.state) };
    send.last_read_at_secs = now;
    send.final_read = was_final;
    if !was_final && is_final(&send.state) {
        send.final_at_secs = Some(now);
    }
    for proof in &status.deposit_proofs {
        if !send.proofs.contains(proof) {
            send.proofs.push(proof.clone());
        }
    }
}

/// Reads the status of each acknowledgement that is not final, oldest read
/// first, and copies each new proof and the issuer's mailbox state.
async fn poll_acks<H: AppHost>(
    host: &H,
    now: u64,
    rows: &[(String, AckRow)],
    sent_rows: &[(String, SentRow)],
) -> Reply<(u32, bool)> {
    let mut polled = 0u32;
    let mut more = false;
    for (ack_id, row) in rows {
        let mut row = row.clone();
        if is_final(&row.send.state) && row.send.final_read {
            continue;
        }
        if polled as usize >= MAX_POLLED {
            more = true;
            break;
        }
        let sent_id = sent_key(&row.send.idempotency_key);
        if !sent_rows.iter().any(|(id, _)| id == &sent_id) {
            continue;
        }
        let status = AppQueued::queued_status(host, row.send.idempotency_key.clone())
            .await
            .map_err(|e| Response::internal_error(e.to_string()))?;
        polled += 1;
        let issuer = ack_issuer(host, &row).await?;
        if apply_send_outcome(host, &mut row.send, issuer.as_deref(), false, status, now).await? {
            store::put_row(host, HELD, ack_id, &row).await.map_err(Response::internal_error)?;
        }
    }
    Ok((polled, more))
}

trait HolderSendRow: Clone + serde::Serialize {
    fn issuer(&self) -> &str;
    fn send_mut(&mut self) -> &mut SendState;
}

impl HolderSendRow for HolderDemandRow {
    fn issuer(&self) -> &str {
        &self.issuer_did
    }

    fn send_mut(&mut self) -> &mut SendState {
        &mut self.send
    }
}

impl HolderSendRow for HolderSplitRow {
    fn issuer(&self) -> &str {
        &self.issuer_did
    }

    fn send_mut(&mut self) -> &mut SendState {
        &mut self.send
    }
}

impl HolderSendRow for HolderHoldingsRow {
    fn issuer(&self) -> &str {
        &self.issuer_did
    }

    fn send_mut(&mut self) -> &mut SendState {
        &mut self.send
    }
}

impl HolderSendRow for TakeRow {
    fn issuer(&self) -> &str {
        &self.issuer_did
    }

    fn send_mut(&mut self) -> &mut SendState {
        &mut self.send
    }
}

impl HolderSendRow for OwnRequestRow {
    fn issuer(&self) -> &str {
        &self.issuer_did
    }

    fn send_mut(&mut self) -> &mut SendState {
        &mut self.send
    }
}

async fn poll_holder_rows<H: AppHost, R: HolderSendRow>(
    host: &H,
    now: u64,
    rows: &[(String, R)],
    demand_states: bool,
    sent_rows: &[(String, SentRow)],
    max_polled: usize,
) -> Reply<(u32, bool)> {
    let mut polled = 0u32;
    let mut more = false;
    let mut budget = PollBudget { sent_rows, polled: &mut polled, max_polled };
    for (row_id, row) in rows {
        let mut row = row.clone();
        let issuer_did = row.issuer().to_string();
        match poll_holder_send(host, row.send_mut(), &issuer_did, demand_states, &mut budget, now)
            .await?
        {
            PollAction::Updated => {
                store::put_row(host, HELD, row_id, &row).await.map_err(Response::internal_error)?;
            }
            PollAction::Unchanged => {}
            PollAction::Stop => {
                more = true;
                break;
            }
        }
    }
    Ok((polled, more))
}

/// The shared poll budget and sent set for one drive pass.
struct PollBudget<'a> {
    sent_rows: &'a [(String, SentRow)],
    polled: &'a mut u32,
    max_polled: usize,
}

enum PollAction {
    Updated,
    Unchanged,
    Stop,
}

async fn poll_holder_send<H: AppHost>(
    host: &H,
    send: &mut SendState,
    issuer_did: &str,
    demand_states: bool,
    budget: &mut PollBudget<'_>,
    now: u64,
) -> Reply<PollAction> {
    if is_final(&send.state) && send.final_read {
        return Ok(PollAction::Unchanged);
    }
    if *budget.polled as usize >= budget.max_polled {
        return Ok(PollAction::Stop);
    }
    let sent_id = sent_key(&send.idempotency_key);
    if !budget.sent_rows.iter().any(|(id, _)| id == &sent_id) {
        return Ok(PollAction::Unchanged);
    }
    let status = AppQueued::queued_status(host, send.idempotency_key.clone())
        .await
        .map_err(|e| Response::internal_error(e.to_string()))?;
    *budget.polled += 1;
    let changed =
        apply_send_outcome(host, send, Some(issuer_did), demand_states, status, now).await?;
    Ok(if changed { PollAction::Updated } else { PollAction::Unchanged })
}

async fn apply_send_outcome<H: AppHost>(
    host: &H,
    send: &mut SendState,
    issuer_did: Option<&str>,
    demand_states: bool,
    status: Option<CallStatus>,
    now: u64,
) -> Reply<bool> {
    match status {
        Some(status) => {
            apply_send_status(send, &status, demand_states, now);
            if let Some(issuer) = issuer_did {
                record_mailbox_fact(host, issuer, &status.receiver_mailbox, now).await?;
            }
            Ok(true)
        }
        None if is_final(&send.state) => {
            send.state = "status-lost".to_string();
            send.final_read = true;
            if send.final_at_secs.is_none() {
                send.final_at_secs = Some(now);
            }
            Ok(true)
        }
        None => {
            AppDataLayer::delete(host, HELD.to_string(), sent_key(&send.idempotency_key))
                .await
                .map_err(|e| Response::internal_error(e.to_string()))?;
            Ok(false)
        }
    }
}

async fn record_mailbox_fact<H: AppHost>(
    host: &H,
    issuer: &str,
    receiver_mailbox: &ReceiverMailbox,
    now: u64,
) -> Reply<()> {
    let value = match receiver_mailbox {
        ReceiverMailbox::Mailbox(did) => Some(did.clone()),
        ReceiverMailbox::NoMailbox => Some("none".to_string()),
        ReceiverMailbox::Unknown => None,
    };
    if let Some(value) = value {
        let mailbox = MailboxOfRow { value, read_at_secs: now };
        store::put_row(host, HELD, &mailbox_of_key(issuer), &mailbox)
            .await
            .map_err(Response::internal_error)?;
    }
    Ok(())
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

/// The wire word of a queued demand's state.
#[must_use]
pub(crate) fn demand_state_word(state: &QueuedState) -> String {
    match state {
        QueuedState::Pending => "pending",
        QueuedState::Deposited => "deposited",
        QueuedState::Delivered => "delivered",
        QueuedState::Rejected(r) if !r.signed && r.code == "call_failed" => "call-failed",
        QueuedState::Rejected(_) => "undeliverable",
        QueuedState::GivenUp => "given-up",
    }
    .to_string()
}

/// A state that no later run polls again.
#[must_use]
pub(crate) fn is_final(state: &str) -> bool {
    matches!(
        state,
        "delivered" | "rejected" | "call-failed" | "undeliverable" | "given-up" | "status-lost"
    )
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
        let Some((eep_id, version, round)) = ledger::parse_claim_suffix(suffix) else { continue };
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

#[cfg(test)]
mod tests;

/// Signs the acknowledgements a wire `deliver` could not sign: that call ran
/// under the sender's session, and this node signs only its own records.
async fn queue_pending_acks<H: AppHost>(
    host: &H,
    now: u64,
    rows: &[(String, PendingAckRow)],
) -> Reply<(u32, bool)> {
    let mut queued = 0u32;
    for (key, pending) in rows.iter().take(MAX_PENDING_ACKS) {
        let payload = EepAcknowledgementPayload {
            acknowledges: pending.decline_record_id.clone(),
            record_type: pending.record_type,
            eep_id: pending.eep_id.clone(),
            version: pending.version,
            issuer_did: pending.issuer_did.clone(),
            holder_did: pending.holder_did.clone(),
        };
        let ack_envelope = records::sign_acknowledgement(host, &payload).await?;
        let idempotency_key =
            record::content_digest("ack_", &json!({ "acks": [pending.decline_record_id] }))
                .map_err(|e| Response::internal_error(e.to_string()))?;
        let versions: Vec<String> = pending.version_envelope.iter().cloned().collect();
        let request = json!({
            "method": "obligation.acknowledge",
            "params": {
                "acknowledgements": [ack_envelope.clone()],
                "versions": versions,
            },
        })
        .to_string();
        let ack = AckRow {
            ack_envelope,
            send: SendState {
                idempotency_key: idempotency_key.clone(),
                state: "pending".to_string(),
                receiver_mailbox: None,
                last_read_at_secs: 0,
                proofs: vec![],
                final_read: false,
                final_at_secs: None,
            },
        };
        let out = OutRow {
            target: pending.issuer_address.clone(),
            method: "obligation.acknowledge".to_string(),
            request,
            retry_until_secs: now.saturating_add(30 * 24 * 60 * 60),
            deposit_first: true,
        };
        let rows = vec![
            (
                ack_key(&pending.decline_record_id),
                store::row_bytes(&ack).map_err(Response::internal_error)?,
            ),
            (out_key(&idempotency_key), store::row_bytes(&out).map_err(Response::internal_error)?),
        ];
        let _ = store::create_rows(host, HELD, rows).await.map_err(Response::internal_error)?;
        store::delete_row(host, HELD, key).await.map_err(Response::internal_error)?;
        queued = queued.saturating_add(1);
    }
    Ok((queued, rows.len() > MAX_PENDING_ACKS))
}
