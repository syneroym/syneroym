//! The outbox rows that wait at a receiver's mailbox: the poll pass, and
//! the one settle that writes a call's status and its queue change together.

use syneroym_async_queue::Parked;
use syneroym_mailbox_format::Receipt;
use syneroym_rpc::{DepositTicket, ReceiverMailbox};

use super::{mailbox::DepositContext, *};
use crate::proxy_outbox::queued_status::{self, StatusChange};

/// What happens to the queue row of one settle.
pub(super) enum RowOp {
    /// Delete the row, with no metric: an undeployed service's leftover.
    Complete,
    /// Delete the row because the call was delivered.
    Delivered,
    Fail {
        message: String,
        terminal: bool,
    },
    /// Push the row back without charging an attempt: it waits at the
    /// backoff ceiling while "retry until" still allows attempts.
    Defer {
        visible_at: i64,
    },
    Park {
        ticket: DepositTicket,
    },
    Unpark {
        visible_at: i64,
    },
}

/// One settle: the status change and the queue change it commits with.
pub(super) struct Settle {
    pub id: i64,
    pub key: String,
    pub created_at: i64,
    pub now: i64,
    pub change: Option<StatusChange>,
    pub receiver: Option<ReceiverMailbox>,
    pub raise_deposits: bool,
    /// `(deposit_id, proof JSON text)` of a deposit this attempt made.
    pub proof: Option<(String, String)>,
    /// `(deposit_id, receipt)` of a final receipt that came for a deposit.
    pub final_receipt: Option<(String, Receipt)>,
    pub op: RowOp,
}

/// What a committed settle did, so its counters grow only after the commit.
#[derive(Debug, Default)]
struct SettleMetrics {
    delivered: bool,
    dead_lettered: bool,
    proof_not_kept: bool,
}

/// Writes one settle in one transaction, so the status never says more than
/// the queue did. A key with no status row (an untracked call) makes the
/// status statement a no-op.
pub(super) async fn settle_row(queue: &Queue, settle: Settle) {
    let id = settle.id;
    let queue = queue.clone();
    let result = task::spawn_blocking(move || -> anyhow::Result<SettleMetrics> {
        queue.transaction(|tx, txq| {
            let mut metrics = SettleMetrics::default();
            if let Some(change) = &settle.change {
                queued_status::apply(
                    tx,
                    &settle.key,
                    change,
                    settle.receiver.as_ref(),
                    settle.raise_deposits,
                    settle.now,
                )?;
            }
            if let Some((deposit_id, proof_json)) = &settle.proof
                && !queued_status::add_proof(tx, &settle.key, deposit_id, proof_json)?
            {
                metrics.proof_not_kept = true;
            }
            if let Some((deposit_id, receipt)) = &settle.final_receipt {
                queued_status::add_final_receipt(tx, &settle.key, deposit_id, receipt)?;
            }
            match &settle.op {
                RowOp::Complete => txq.complete(tx, settle.id)?,
                RowOp::Delivered => {
                    txq.complete(tx, settle.id)?;
                    metrics.delivered = true;
                }
                RowOp::Fail { message, terminal } => {
                    let outcome = txq.fail(tx, settle.id, settle.now, message, *terminal)?;
                    metrics.dead_lettered = matches!(outcome, FailOutcome::DeadLettered { .. });
                }
                RowOp::Defer { visible_at } => txq.defer(tx, settle.id, *visible_at)?,
                RowOp::Park { ticket } => {
                    park_on(tx, txq, &settle, ticket)?;
                }
                RowOp::Unpark { visible_at } => txq.unpark(tx, settle.id, *visible_at)?,
            }
            Ok(metrics)
        })
    })
    .await;
    match result {
        Ok(Ok(metrics)) => {
            if metrics.delivered {
                metrics::counter!("substrate.proxy.outbox.delivered").increment(1);
            }
            if metrics.dead_lettered {
                metrics::counter!("substrate.proxy.outbox.dead_lettered").increment(1);
            }
            if metrics.proof_not_kept {
                metrics::counter!("substrate.proxy.mailbox.proof_not_kept").increment(1);
            }
        }
        Ok(Err(error)) => {
            warn!(id, error = %error, "could not settle a queued call; it will come back");
        }
        Err(error) => {
            warn!(id, error = %error, "could not settle a queued call; it will come back");
        }
    }
}

/// Parks a row for the deposit `ticket` describes. The deadline never goes
/// past the row's age limit. When the row cannot be parked it stays claimed
/// and comes back after the visibility timeout; a second deposit is safe,
/// because the receiver fence runs the call once.
fn park_on(
    tx: &rusqlite::Transaction<'_>,
    txq: &syneroym_async_queue::TxQueue<'_>,
    settle: &Settle,
    ticket: &DepositTicket,
) -> anyhow::Result<()> {
    let age_limit = settle.created_at.saturating_add(proxy_outbox::MAX_ROW_AGE_MS);
    let deadline_at = ticket.deadline_at_ms.min(age_limit).max(settle.now + 1);
    let poll_ms = u64::try_from(ticket.poll_interval.as_millis()).unwrap_or(u64::MAX);
    txq.park(tx, settle.id, settle.now, poll_ms, deadline_at, &ticket.context)
}

/// Parks a row again with the poll schedule it already had.
pub(super) fn repark_ticket(parked: &Parked) -> DepositTicket {
    DepositTicket {
        context: parked.context.clone(),
        poll_interval: Duration::from_millis(parked.poll_interval_ms),
        deadline_at_ms: parked.deadline_at,
    }
}

impl ProxyRouter {
    /// Asks the mailboxes about every parked row that is due. Returns how
    /// many rows it looked at.
    pub(super) async fn drain_parked_outbox(
        &self,
        queue: &Queue,
        service_id: &str,
        still_deployed: bool,
    ) -> usize {
        let now = proxy_outbox::now_ms();
        let claimed = {
            let queue = queue.clone();
            match task::spawn_blocking(move || {
                queue.claim_parked_due(now, proxy_outbox::CLAIM_LIMIT_PER_TICK)
            })
            .await
            {
                Ok(Ok(items)) => items,
                _ => return 0,
            }
        };
        let count = claimed.len();
        if !still_deployed {
            for item in claimed {
                settle_row(
                    queue,
                    Settle {
                        id: item.id,
                        key: item.queue_key,
                        created_at: item.created_at,
                        now,
                        change: Some(StatusChange::GivenUp),
                        receiver: None,
                        raise_deposits: false,
                        proof: None,
                        final_receipt: None,
                        op: RowOp::Complete,
                    },
                )
                .await;
            }
            return count;
        }
        let rows: Vec<(QueueItem, Parked)> = claimed
            .into_iter()
            .filter_map(|item| item.parked.clone().map(|parked| (item, parked)))
            .collect();
        let contexts = rows.iter().map(|(_, parked)| parked.context.clone()).collect::<Vec<_>>();
        let answers = self.poll_receipts(service_id, &contexts).await;
        for ((item, parked), (status, receipt)) in rows.into_iter().zip(answers) {
            Self::settle_parked(queue, &item, &parked, status, receipt, now).await;
        }
        count
    }

    /// One parked row and what its mailbox said. Never calls a non-terminal
    /// `fail` on a parked row: that would clear the parked state.
    async fn settle_parked(
        queue: &Queue,
        item: &QueueItem,
        parked: &Parked,
        status: DepositStatus,
        receipt: Option<Receipt>,
        now: i64,
    ) {
        let context = serde_json::from_slice::<DepositContext>(&parked.context).ok();
        let deposit_id = context.as_ref().map(|c| c.sent.deposit_id.to_string());
        let final_receipt = match (receipt, deposit_id) {
            (Some(receipt), Some(deposit_id)) => Some((deposit_id, receipt)),
            _ => None,
        };
        let settle = |change, op, final_receipt| Settle {
            id: item.id,
            key: item.queue_key.clone(),
            created_at: item.created_at,
            now,
            change,
            receiver: None,
            raise_deposits: false,
            proof: None,
            final_receipt,
            op,
        };
        let too_old = now - item.created_at > proxy_outbox::MAX_ROW_AGE_MS;
        match status {
            DepositStatus::Delivered => {
                let op = RowOp::Delivered;
                settle_row(queue, settle(Some(StatusChange::Delivered), op, final_receipt)).await;
            }
            DepositStatus::Rejected { code } => {
                let message = format!("the receiver refused the call: {code}");
                let change = StatusChange::Rejected { code, signed: true };
                let op = RowOp::Fail { message, terminal: true };
                settle_row(queue, settle(Some(change), op, final_receipt)).await;
            }
            _ if too_old => {
                let op = RowOp::Fail {
                    message: "the receiver never took this call".to_string(),
                    terminal: true,
                };
                settle_row(queue, settle(Some(StatusChange::GivenUp), op, None)).await;
            }
            DepositStatus::Retry { reason } => {
                debug!(id = item.id, reason, "a deposit goes back to direct attempts");
                let op = RowOp::Unpark { visible_at: now };
                settle_row(queue, settle(Some(StatusChange::Pending), op, final_receipt)).await;
            }
            DepositStatus::Waiting if parked.is_past_deadline(now) => {
                let op = RowOp::Unpark { visible_at: now };
                settle_row(queue, settle(Some(StatusChange::Pending), op, None)).await;
            }
            DepositStatus::Waiting => {
                // No status change: the row keeps waiting exactly as it did.
                let op = RowOp::Park { ticket: repark_ticket(parked) };
                settle_row(queue, settle(None, op, None)).await;
            }
        }
    }
}
