//! The signed receipt of a stored record. A node signs in the owner's name for
//! the exchange's own work, and not while it answers another person. So a write
//! stores the record first, and `exchange.drive` signs the receipt. The same
//! envelope sent again then gets it.

use serde_json::json;
use syneroym_app_host::{AppEvents, AppHost};
use syneroym_roym_core::{
    admit, clock,
    envelope::Response,
    record::RECORD_EXCHANGE_RECEIPT,
    reputation::records::{EXCHANGE_RECEIPT_VERSION, ExchangeReceiptPayload},
    signing::{self, CertificateError},
    transaction::DealRole,
};

use super::{
    remove,
    rows::{self, DEAL_TIMES, TEXTS, TextRow},
    store,
    times::{self, FinalProofSlot, TimesRow},
};
use crate::app::warning_log;

/// The most receipts signed in one drive. The texts of the records are read
/// with them, so the batch is small.
const RECEIPTS_PER_DRIVE: u32 = 20;
/// The most time one drive spends here, so that the feed keeps its turn.
const BUDGET_MS: u64 = 500;

/// Refuses a write when its receipt could not be signed later, so an exchange
/// that cannot sign stores nothing.
pub(super) async fn require_signing<H: AppHost>(host: &H, now: u64) -> Result<(), Response> {
    let code = match signing::person_principal(host, now).await {
        Ok(_) => return Ok(()),
        Err(CertificateError::NotEnrolled) => "signing-not-enrolled",
        Err(CertificateError::Expired(_)) => "signing-certificate-expired",
        Err(CertificateError::Stale { .. }) => "signing-certificate-stale",
        Err(_) => "receipt-not-signed",
    };
    warning_log::record(host, format!("no receipt can be signed: {code}")).await;
    Err(store::retry_later(code))
}

/// The receipt, or the answer that it is not signed yet.
pub(super) fn answer(text: &TextRow) -> Result<String, Response> {
    if text.unsigned != 0 {
        return Err(store::retry_later("receipt-pending"));
    }
    Ok(text.receipt.clone())
}

/// Wakes the drive. It also runs on a timer, so a lost event only delays the
/// receipt.
pub(super) async fn ask_for_signing<H: AppHost>(host: &H, record_id: &str) {
    let _ = AppEvents::record_event(host, "exchange.job".to_string(), record_id.to_string(), None)
        .await;
}

/// Signs receipts that wait. Answers whether there is more to do.
pub(in crate::app) async fn sign_pending<H: AppHost>(
    host: &H,
    deadline_ms: u64,
    warnings: &mut Vec<String>,
) -> bool {
    let deadline_ms = deadline_ms.min(now_ms().saturating_add(BUDGET_MS));
    match step(host, deadline_ms).await {
        Ok(more) => more,
        Err(resp) => {
            let message = resp.error.map(|error| error.message).unwrap_or_default();
            warnings.push(format!("receipts: {message}"));
            false
        }
    }
}

fn now_ms() -> u64 {
    clock::now_ms().max(0) as u64
}

async fn step<H: AppHost>(host: &H, deadline_ms: u64) -> Result<bool, Response> {
    rows::ensure(host).await.map_err(Response::internal_error)?;
    let mut more = sign_texts(host, deadline_ms).await?;
    for role in [DealRole::QuoteAuthor, DealRole::Counterparty] {
        more |= sign_final_proofs(host, role, deadline_ms).await?;
    }
    Ok(more)
}

async fn sign_texts<H: AppHost>(host: &H, deadline_ms: u64) -> Result<bool, Response> {
    let waiting = json!({ "unsigned": 1 });
    let (found, more) =
        remove::query::<H, TextRow>(host, TEXTS, &waiting, RECEIPTS_PER_DRIVE).await?;
    for (record_id, text) in found {
        if now_ms() >= deadline_ms {
            return Ok(true);
        }
        sign(host, &record_id, &text).await?;
    }
    Ok(more)
}

async fn sign<H: AppHost>(host: &H, record_id: &str, text: &TextRow) -> Result<(), Response> {
    let receipt = signed(host, &text.about).await?;
    store::patch(host, TEXTS, record_id, &json!({ "receipt": receipt, "unsigned": 0 })).await
}

/// Signs the receipts of the final proofs of one side that wait.
async fn sign_final_proofs<H: AppHost>(
    host: &H,
    role: DealRole,
    deadline_ms: u64,
) -> Result<bool, Response> {
    let flag = match role {
        DealRole::QuoteAuthor => "quote_author_unsigned",
        DealRole::Counterparty => "counterparty_unsigned",
    };
    let waiting = json!({ flag: 1 });
    let (found, more) =
        remove::query::<H, TimesRow>(host, DEAL_TIMES, &waiting, RECEIPTS_PER_DRIVE).await?;
    for (deal_key, row) in found {
        if now_ms() >= deadline_ms {
            return Ok(true);
        }
        let Some(slot) = row.final_proof(role) else { continue };
        let about = ExchangeReceiptPayload {
            record_id: slot.record_id.clone(),
            subject_did: row.did_of(role).to_string(),
            agreement: row.agreement.clone(),
            received_at_secs: slot.received_at_secs,
            exchange: admit::service_id(host).await,
        };
        let receipt = signed(host, &about).await?;
        let slot = FinalProofSlot { receipt, ..slot.clone() };
        store::patch(host, DEAL_TIMES, &deal_key, &times::slot_patch(role, &slot, false)?).await?;
    }
    Ok(more)
}

async fn signed<H: AppHost>(host: &H, about: &ExchangeReceiptPayload) -> Result<String, Response> {
    let (receipt, _, _) = signing::sign_synorg_record(
        host,
        RECORD_EXCHANGE_RECEIPT,
        EXCHANGE_RECEIPT_VERSION,
        &about.subject_did,
        about,
        None,
        None,
    )
    .await?;
    Ok(receipt)
}
