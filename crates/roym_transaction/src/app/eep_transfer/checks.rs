//! Quote transfer checks: what this party checks before Accept, and how
//! Check again updates a received quote.

use serde_json::{Value, json};
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    deal::{CommitmentKind, DealTerms},
    eep,
    method::{SiblingError, call_sibling},
    paging, services,
    transaction::DealRole,
};

use super::super::{
    QUOTES, RecordPointerRow, disclosures, get_row, put_row, quote_ops::checks::TransferCheck,
};

/// Runs the receiver-side (or this party's side) transfer check for each
/// `eep-transfer` line of a quote.
pub(crate) async fn quote_transfer_checks<H: AppHost>(
    host: &H,
    terms: &DealTerms,
    quote_author_did: &str,
    counterparty_did: &str,
    owner: &str,
    now: u64,
) -> Vec<TransferCheck> {
    use syneroym_roym_core::method::obligation::{
        TransferCheckInput, TransferCheckOutput, TransferSide,
    };
    let mut out = Vec::new();
    for commitment in terms.commitments.iter().filter(|c| c.kind == CommitmentKind::EepTransfer) {
        let Some(value) = commitment.eep.as_ref() else { continue };
        let Ok(eep::CommitmentEep::Transfer(transfer)) =
            eep::parse_commitment_eep(commitment.kind, value)
        else {
            continue;
        };
        let giver_did = match commitment.giver {
            DealRole::QuoteAuthor => quote_author_did,
            DealRole::Counterparty => counterparty_did,
        };
        let side = if giver_did == owner { TransferSide::Giver } else { TransferSide::Receiver };
        let input = TransferCheckInput {
            side,
            terms: transfer,
            currency: terms.currency.clone(),
            giver_did: giver_did.to_string(),
        };
        let check = match call_sibling::<_, TransferCheckInput, TransferCheckOutput>(
            host,
            services::OBLIGATION,
            "obligation.transfer-check",
            &input,
        )
        .await
        {
            Ok(out) => {
                let mut warnings = Vec::new();
                if out.issuer_mailbox.as_deref() == Some("none") {
                    warnings.push("issuer-mailbox-none".to_string());
                }
                if out.home_exchange.is_none() {
                    warnings.push("no-home-exchange".to_string());
                }
                if out.expires_at_secs < now.saturating_add(30 * 24 * 3600) {
                    warnings.push("expires-soon".to_string());
                }
                if out.revocation != "good" {
                    warnings.push("revocation-not-good".to_string());
                }
                TransferCheck {
                    commitment_id: commitment.commitment_id.clone(),
                    result: "good".to_string(),
                    warnings,
                }
            }
            Err(SiblingError::Refused(e)) => {
                let code = e
                    .data
                    .as_ref()
                    .and_then(|d| d.get("code"))
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .or_else(|| {
                        (e.code == -32602 && !e.message.is_empty()).then(|| e.message.clone())
                    })
                    .unwrap_or_else(|| "not-checked".to_string());
                TransferCheck {
                    commitment_id: commitment.commitment_id.clone(),
                    result: code,
                    warnings: Vec::new(),
                }
            }
            Err(_) => TransferCheck {
                commitment_id: commitment.commitment_id.clone(),
                result: "not-checked".to_string(),
                warnings: Vec::new(),
            },
        };
        out.push(check);
    }
    out
}

pub(crate) async fn merge_transfer_checks<H: AppHost>(
    host: &H,
    quote_id: &str,
    checks: Vec<TransferCheck>,
) -> Result<(), String> {
    if checks.is_empty() {
        return Ok(());
    }
    let Some(mut pointer) = get_row::<RecordPointerRow, _>(host, QUOTES, quote_id).await? else {
        return Ok(());
    };
    let mut all = pointer.checks.take().unwrap_or_default();
    all.transfers = checks;
    pointer.checks = Some(all);
    put_row(host, QUOTES, quote_id, &pointer).await
}

/// Re-runs received-quote transfer checks that are not `good`, so the Hub's
/// "Check again" action can call `transaction.sync`.
pub(crate) async fn recheck_quotes<H: AppHost>(
    host: &H,
    conversation: &str,
    owner: &str,
    now: u64,
) {
    let filter = json!({ "conversation": conversation }).to_string();
    let Ok(pointers) = paging::query_all::<_, crate::app::RecordPointerRow>(
        host,
        crate::app::QUOTES,
        Some(filter),
    )
    .await
    else {
        return;
    };
    for mut pointer in pointers {
        if pointer.mine {
            continue;
        }
        let needs =
            pointer.checks.as_ref().is_none_or(|c| c.transfers.iter().any(|t| t.result != "good"));
        if !needs {
            continue;
        }
        let Ok(held) = disclosures::load_quote(host, &pointer.record_id, now).await else {
            continue;
        };
        let Some(cp) = pointer.counterparty_did.as_deref() else { continue };
        let checks =
            quote_transfer_checks(host, &held.terms, &pointer.issuer, cp, owner, now).await;
        if checks.is_empty() {
            continue;
        }
        let mut all = pointer.checks.take().unwrap_or_default();
        if all.transfers != checks {
            all.transfers = checks;
            pointer.checks = Some(all);
            let _ = put_row(host, QUOTES, &pointer.id, &pointer).await;
        }
    }
}
