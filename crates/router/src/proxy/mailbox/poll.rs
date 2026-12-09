//! Asking a mailbox what became of a deposit, and judging the answer.

use std::collections::{BTreeMap, HashMap};

use syneroym_core::{
    dht_registry::RevokedKey,
    mailbox::{self as wire, MAX_STATUS_BATCH, StatusAnswer, StatusParams},
};
use syneroym_mailbox_format::{
    DepositId, MAX_CLOCK_SKEW_SECS, Receipt, SentDeposit, SignedOutcome,
};
use syneroym_rpc::DepositStatus;

use super::*;

/// Reading the receiver master's anchor before a receipt is accepted.
const RECEIVER_ANCHOR_TIMEOUT: Duration = Duration::from_secs(5);

/// The revoked keys of each receiver master read during one poll, or `None`
/// where the anchor could not be read. Most receipts in a poll are from the
/// same receiver, so each master is looked up once, and an anchor that does
/// not answer costs one wait for the whole poll.
pub(crate) type AnchorCache = HashMap<String, Option<Vec<RevokedKey>>>;

fn retry(reason: &str) -> DepositStatus {
    DepositStatus::Retry { reason: reason.to_string() }
}

fn count_polled(result: &'static str) {
    metrics::counter!("substrate.proxy.mailbox.polled", "result" => result).increment(1);
}

impl ProxyRouter {
    /// One status for each stored deposit context, in the same order.
    pub(in crate::proxy) async fn poll_deposits_inner(
        &self,
        sender_service_id: &str,
        contexts: &[Vec<u8>],
    ) -> Vec<DepositStatus> {
        self.poll_receipts(sender_service_id, contexts)
            .await
            .into_iter()
            .map(|(status, _)| status)
            .collect()
    }

    /// One status and, when the mailbox gave a final one, the receipt, for
    /// each stored deposit context, in the same order.
    pub(in crate::proxy) async fn poll_receipts(
        &self,
        sender_service_id: &str,
        contexts: &[Vec<u8>],
    ) -> Vec<(DepositStatus, Option<Receipt>)> {
        let mut out = vec![(DepositStatus::Waiting, None); contexts.len()];
        let mut anchors = AnchorCache::new();
        // A sender with no valid certificate cannot ask now. The supervisor
        // renews it, and the deadline bounds the wait.
        let Some(sender) = self.service_instance(sender_service_id) else { return out };

        let mut by_mailbox: BTreeMap<String, Vec<(usize, SentDeposit)>> = BTreeMap::new();
        for (i, bytes) in contexts.iter().enumerate() {
            match serde_json::from_slice::<DepositContext>(bytes) {
                Ok(ctx) => by_mailbox.entry(ctx.mailbox).or_default().push((i, ctx.sent)),
                Err(_) => out[i].0 = retry("the stored deposit context is unreadable"),
            }
        }
        for (mailbox, entries) in by_mailbox {
            for chunk in entries.chunks(MAX_STATUS_BATCH) {
                self.poll_chunk(&sender, &mailbox, chunk, &mut anchors, &mut out).await;
            }
        }
        for (status, _) in &out {
            count_polled(match status {
                DepositStatus::Waiting => "waiting",
                DepositStatus::Delivered => "delivered",
                DepositStatus::Rejected { .. } => "rejected",
                DepositStatus::Retry { .. } => "retry",
            });
        }
        out
    }

    async fn poll_chunk(
        &self,
        sender: &ServiceInstance,
        mailbox: &str,
        chunk: &[(usize, SentDeposit)],
        anchors: &mut AnchorCache,
        out: &mut [(DepositStatus, Option<Receipt>)],
    ) {
        let params =
            StatusParams { deposit_ids: chunk.iter().map(|(_, s)| s.deposit_id).collect() };
        let Ok(params) = serde_json::to_value(params) else { return };
        let answer = match self.call_mailbox(sender, mailbox, wire::METHOD_STATUS, params).await {
            Ok(value) => value,
            // The mailbox is down or refused us now: ask again later.
            Err(e) => {
                debug!(mailbox, error = %e, "could not ask the mailbox about deposits");
                return;
            }
        };
        let Ok(answer) = serde_json::from_value::<StatusAnswer>(answer) else {
            for (i, _) in chunk {
                out[*i].0 = retry("the mailbox status answer does not parse");
            }
            return;
        };
        let receipts: HashMap<DepositId, Receipt> =
            answer.receipts.into_iter().map(|e| (e.deposit_id, e.receipt)).collect();
        let now = now_secs();
        for (i, sent) in chunk {
            let receipt = receipts.get(&sent.deposit_id);
            let status = self.judge(receipt, sent, now, anchors).await;
            // A `delivered` receipt that passed `judge` is final, and a
            // `rejected` one is kept even unsigned, so a proof can carry it.
            // `stored`, `expired` and `unknown` are not final.
            let final_receipt = match (&status, receipt) {
                (DepositStatus::Delivered | DepositStatus::Rejected { .. }, Some(receipt)) => {
                    Some(receipt.clone())
                }
                (
                    DepositStatus::Retry { .. },
                    Some(receipt @ Receipt::Rejected { proof: None, .. }),
                ) => Some(receipt.clone()),
                _ => None,
            };
            out[*i] = (status, final_receipt);
        }
    }

    /// Turns one receipt into one status. Only a receipt the receiver
    /// signed, for exactly this message, ends the message.
    pub(in crate::proxy) async fn judge(
        &self,
        receipt: Option<&Receipt>,
        sent: &SentDeposit,
        now: u64,
        anchors: &mut AnchorCache,
    ) -> DepositStatus {
        let receipt = match receipt {
            None => return retry("the mailbox has no receipt for this deposit"),
            Some(Receipt::Stored { .. }) => return DepositStatus::Waiting,
            Some(receipt) => receipt,
        };
        let outcome = match receipt.verify_signed(sent, MAX_CLOCK_SKEW_SECS, now) {
            Ok(outcome) => outcome,
            Err(e) => return retry(&format!("receipt not accepted: {e}")),
        };
        match self.receiver_key_revoked(receipt, sent, anchors).await {
            Some(false) => {}
            Some(true) => return retry("the receiver key that signed the receipt is revoked"),
            None => return DepositStatus::Waiting,
        }
        match outcome {
            SignedOutcome::Delivered => DepositStatus::Delivered,
            SignedOutcome::Rejected(code) => {
                DepositStatus::Rejected { code: code.as_str().to_string() }
            }
        }
    }

    /// Whether the instance key that signed `receipt` is in the receiver
    /// master's revoked keys, or `None` when the anchor cannot be read.
    /// `verify_signed` checks only the receipt time against the certificate
    /// window.
    async fn receiver_key_revoked(
        &self,
        receipt: &Receipt,
        sent: &SentDeposit,
        anchors: &mut AnchorCache,
    ) -> Option<bool> {
        let (Receipt::Delivered { proof, .. } | Receipt::Rejected { proof: Some(proof), .. }) =
            receipt
        else {
            return Some(false);
        };
        let revoked = self.revoked_keys(&sent.receiver_service_id, anchors).await?;
        Some(revoked.iter().any(|entry| entry.key == proof.receiver_certificate.temporary_did))
    }

    /// The revoked keys of `master`, read once per `cache`; `None` when the
    /// anchor cannot be read.
    pub(crate) async fn revoked_keys<'a>(
        &self,
        master: &str,
        cache: &'a mut AnchorCache,
    ) -> Option<&'a [RevokedKey]> {
        if !cache.contains_key(master) {
            let read = time::timeout(
                RECEIVER_ANCHOR_TIMEOUT,
                self.anchor_resolver.resolve_master_anchor(master),
            )
            .await;
            let revoked = read.ok().and_then(Result::ok).map(|anchor| anchor.revoked_keys);
            cache.insert(master.to_string(), revoked);
        }
        cache.get(master)?.as_deref()
    }
}
