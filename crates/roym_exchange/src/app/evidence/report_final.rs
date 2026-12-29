//! `exchange.report-final`: a party shows that the work of a deal ended, so
//! that the time to write about it ends too. Only the times are kept.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    admit, clock,
    envelope::Response,
    method::{
        Reply,
        exchange::reputation::{ReceiptOutput, WriteRecordInput},
    },
    presentation::PresentationView,
    reputation::{
        check::{self, OpenedFinalProof},
        records::deal_key,
    },
    transaction::DealRole,
};

use super::{
    check_refusal, publishers, receipts, refused,
    rows::{self, DEAL_TIMES},
    settings, store,
    times::{self, FinalProofSlot, Noted, TimesRow},
};

pub(crate) async fn report_final<H: AppHost>(
    host: &H,
    input: WriteRecordInput,
) -> Reply<ReceiptOutput> {
    report_at(host, input, clock::now_secs()).await
}

/// The report as it is taken at `now`. A signer whose records were removed may
/// still report: it shows nothing, and it helps only the other party.
pub(super) async fn report_at<H: AppHost>(
    host: &H,
    input: WriteRecordInput,
    now: u64,
) -> Reply<ReceiptOutput> {
    settings(host).await?;
    rows::ensure(host).await.map_err(Response::internal_error)?;
    let opened = check::open_final_proof(&input.envelope, now).map_err(check_refusal)?;
    let view = checked(host, &opened, now).await?;
    let other = if opened.signer_did == view.deal.quote_author_did {
        &view.deal.counterparty_did
    } else {
        &view.deal.quote_author_did
    };
    let key = deal_key(&opened.payload.agreement, &opened.signer_did, other);
    let Some(row) = store::read::<H, TimesRow>(host, DEAL_TIMES, &key).await? else {
        return Err(refused("agreement-unknown"));
    };
    let role = row.role_of(&opened.signer_did);
    let slot = match row.final_proof(role) {
        Some(slot) => slot.clone(),
        None => keep(host, &key, &opened, &view, role, now).await?,
    };
    times::settle(host, &key).await?;
    if slot.receipt.is_empty() {
        receipts::ask_for_signing(host, &slot.record_id).await;
        return Err(store::retry_later("receipt-pending"));
    }
    Ok(ReceiptOutput { receipt: slot.receipt })
}

/// The checks of the record itself, and that one of the parties is here.
async fn checked<H: AppHost>(
    host: &H,
    opened: &OpenedFinalProof,
    now: u64,
) -> Result<PresentationView, Response> {
    let exchange = admit::service_id(host).await;
    let view = check::check_final_proof(opened, &exchange, now).map_err(check_refusal)?;
    let parties = [view.deal.quote_author_did.as_str(), view.deal.counterparty_did.as_str()];
    if !publishers::any_listed(host, parties, now).await.map_err(Response::internal_error)? {
        return Err(refused("no-publication-here"));
    }
    Ok(view)
}

/// Stores the times and the place of the receipt. An exchange that cannot sign
/// stores nothing.
async fn keep<H: AppHost>(
    host: &H,
    key: &str,
    opened: &OpenedFinalProof,
    view: &PresentationView,
    role: DealRole,
    now: u64,
) -> Result<FinalProofSlot, Response> {
    receipts::require_signing(host, now).await?;
    let noted =
        Noted { deal_key: key, signer_did: &opened.signer_did, proof: Some(view), wrote: false };
    times::note(host, &noted, now).await?;
    let slot = FinalProofSlot {
        record_id: opened.record_id.clone(),
        received_at_secs: now,
        receipt: String::new(),
    };
    store::patch(host, DEAL_TIMES, key, &times::slot_patch(role, &slot, true)?).await?;
    Ok(slot)
}
