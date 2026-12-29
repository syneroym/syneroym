//! The final proofs of this node's ended deals.
//!
//! A home exchange gives a party more time to write an opinion only when it
//! holds the signed report that the work ended. The other party may need that
//! time. So the drive has the exchange service of this node watch each ended
//! deal, and signs the report when that service says it is needed.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    deal::transition,
    envelope::Response,
    method::{
        call_sibling,
        exchange::opinions::{
            DealToWatch, DealWatch, DealWatchesOutput, MAX_WATCHED_DEALS, WatchDealsInput,
        },
    },
    record::RECORD_FINAL_PROOF,
    reputation::{
        check::{self, OpenedFinalProof},
        records::{FINAL_PROOF_VERSION, FinalProofPayload},
        windows::OPINION_CAP_SECS,
    },
    services, signing,
};

use super::{
    collect,
    state::{self, Draft, OutcomeKind, OutcomeRow, OutcomeState},
};
use crate::app::{
    AGREEMENT_PROGRESS, AgreementRow, OUTCOMES,
    decide::{SnapshotRow, snapshot_id},
    get_row,
    refusal::refusal,
    resolve_principal_and_owner,
};

const MAX_PROOFS_PER_RUN: usize = 5;
/// The code of a row whose watch ended with nothing to sign. The deal is not
/// asked about again.
const WATCH_ENDED: &str = "watch-ended";

/// One run's part: the next ended deals of `agreements`, from `cursor` on.
pub(crate) async fn watch<H: AppHost>(
    host: &H,
    agreements: &[AgreementRow],
    cursor: &mut usize,
    now: u64,
    warnings: &mut Vec<String>,
) {
    let batch = next_batch(ended_deals(agreements), cursor);
    if batch.is_empty() {
        return;
    }
    let owner = match signing::owner_did(host).await {
        Ok(owner) => owner,
        Err(e) => return warnings.push(format!("final-proofs: {e}")),
    };
    let mut deals = Vec::new();
    for row in batch {
        match watched(host, row, &owner, now).await {
            Ok(deal) => deals.extend(deal),
            Err(refused) => warnings.push(warning(&row.quote_record_id, &refused)),
        }
    }
    if let Err(e) = ask(host, deals, now, warnings).await {
        warnings.push(format!("final-proofs: {e}"));
    }
}

/// The deals that can have a report that the work ended, in an order that
/// stays between runs.
fn ended_deals(agreements: &[AgreementRow]) -> Vec<&AgreementRow> {
    let mut ended: Vec<&AgreementRow> = agreements
        .iter()
        .filter(|row| row.state.as_ref().is_some_and(|state| state.is_terminal()))
        .filter(|row| row.terms.home_exchange.is_some())
        .filter(|row| row.quote_author.is_some() && row.counterparty.is_some())
        .collect();
    ended.sort_unstable_by(|a, b| a.quote_record_id.cmp(&b.quote_record_id));
    ended
}

/// Every deal gets its turn, whatever the number of them.
fn next_batch<'a>(deals: Vec<&'a AgreementRow>, cursor: &mut usize) -> Vec<&'a AgreementRow> {
    if deals.is_empty() {
        return deals;
    }
    let start = if *cursor < deals.len() { *cursor } else { 0 };
    let take = MAX_WATCHED_DEALS.min(deals.len());
    *cursor = (start + take) % deals.len();
    (0..take).map(|i| deals[(start + i) % deals.len()]).collect()
}

/// The deal as the exchange service watches it, or nothing when there is no
/// report to sign for it any more. A deal gets its row here, on the first run
/// that finds its report complete.
async fn watched<H: AppHost>(
    host: &H,
    agreement: &AgreementRow,
    owner: &str,
    now: u64,
) -> Result<Option<DealToWatch>, Response> {
    let halves = [&agreement.quote_author, &agreement.counterparty];
    let formed_at_secs =
        halves.into_iter().flatten().map(|h| h.issued_at_secs).max().unwrap_or_default();
    let id = state::row_id(&agreement.quote_record_id, OutcomeKind::FinalProof);
    let held: Option<OutcomeRow> =
        get_row(host, OUTCOMES, &id).await.map_err(Response::internal_error)?;
    match held {
        Some(row) if row.state == OutcomeState::Watching && row.code.is_none() => {}
        Some(_) => return Ok(None),
        None => {
            let over = now >= formed_at_secs.saturating_add(OPINION_CAP_SECS);
            if over || !holds_a_complete_report(host, agreement).await? {
                return Ok(None);
            }
            let deal = collect::load_deal(host, &agreement.quote_record_id, owner, now).await?;
            if collect::final_report(host, &deal, now).await?.is_none() {
                return Ok(None);
            }
            let row = OutcomeRow::watching(&deal, now);
            state::save(host, &row).await.map_err(Response::internal_error)?;
        }
    }
    Ok(agreement.terms.home_exchange.clone().map(|home_exchange| DealToWatch {
        agreement: agreement.quote_record_id.clone(),
        home_exchange,
        formed_at_secs,
    }))
}

/// Whether the newest report that this node stored says that the work ended.
/// It reads what the report says and checks no signature, which the node did
/// before it stored it. So a deal with nothing to prove costs no check, in any
/// run.
async fn holds_a_complete_report<H: AppHost>(
    host: &H,
    agreement: &AgreementRow,
) -> Result<bool, Response> {
    let Some(seq) = agreement.seq else { return Ok(false) };
    let row: Option<SnapshotRow> =
        get_row(host, AGREEMENT_PROGRESS, &snapshot_id(&agreement.quote_record_id, seq))
            .await
            .map_err(Response::internal_error)?;
    Ok(row.is_some_and(|row| {
        agreement.terms.commitments.iter().all(|commitment| {
            row.snapshot.commitments.iter().any(|reported| {
                reported.commitment_id == commitment.commitment_id
                    && transition::is_final(reported.state)
            })
        })
    }))
}

/// Hands the deals to the exchange service, and does what it says about each.
async fn ask<H: AppHost>(
    host: &H,
    deals: Vec<DealToWatch>,
    now: u64,
    warnings: &mut Vec<String>,
) -> Result<(), String> {
    if deals.is_empty() {
        return Ok(());
    }
    let answer: DealWatchesOutput =
        call_sibling(host, services::EXCHANGE, "exchange.watch-deals", &WatchDealsInput { deals })
            .await
            .map_err(|e| e.to_string())?;
    let mut signed = 0;
    for watch in &answer.watches {
        let done = if watch.final_proof_wanted && signed < MAX_PROOFS_PER_RUN {
            signed += 1;
            sign(host, &watch.agreement, now).await
        } else {
            close_if_over(host, watch).await
        };
        if let Err(refused) = done {
            warnings.push(warning(&watch.agreement, &refused));
        }
    }
    Ok(())
}

/// Signs the final proof of a watched deal in the owner's name and queues it.
async fn sign<H: AppHost>(host: &H, agreement: &str, now: u64) -> Result<(), Response> {
    let (principal, owner) = resolve_principal_and_owner(host, now).await?;
    let deal = collect::load_deal(host, agreement, &owner, now).await?;
    let home_exchange = deal.require_home()?.to_string();
    let report = collect::final_report(host, &deal, now)
        .await?
        .ok_or_else(|| refusal("snapshot-incomplete"))?;
    let prior = state::ready(host, agreement, OutcomeKind::FinalProof).await?;
    let opened = OpenedFinalProof {
        record_id: String::new(),
        signer_did: deal.owner.clone(),
        issued_at_secs: now,
        payload: FinalProofPayload {
            agreement: deal.agreement.clone(),
            home_exchange: home_exchange.clone(),
            presentation: report.presentation,
        },
    };
    // Refuses before signing what the exchange would refuse after it.
    check::check_final_proof(&opened, &home_exchange, now).map_err(|e| refusal(e.code()))?;
    let draft = Draft::new(
        OutcomeKind::FinalProof,
        (RECORD_FINAL_PROOF, FINAL_PROOF_VERSION),
        deal.owner.clone(),
        &opened.payload,
        None,
    )?;
    state::sign_and_queue(host, &deal, draft, prior, principal, Vec::new()).await?;
    Ok(())
}

async fn close_if_over<H: AppHost>(host: &H, watch: &DealWatch) -> Result<(), Response> {
    if watch.final_proof_wanted || watch.ended_at_secs.is_none() {
        return Ok(());
    }
    let id = state::row_id(&watch.agreement, OutcomeKind::FinalProof);
    let held: Option<OutcomeRow> =
        get_row(host, OUTCOMES, &id).await.map_err(Response::internal_error)?;
    let Some(mut row) = held.filter(|row| row.state == OutcomeState::Watching) else {
        return Ok(());
    };
    row.code = Some(WATCH_ENDED.to_string());
    state::save(host, &row).await.map_err(Response::internal_error)
}

fn warning(agreement: &str, refused: &Response) -> String {
    let message = refused.error.as_ref().map(|e| e.message.as_str());
    format!("final-proofs: {agreement}: {}", message.unwrap_or("refused"))
}
