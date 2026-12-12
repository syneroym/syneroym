//! Resolving a claimed return inside a deal: the issuer signs the close or
//! the reinstatement, and the holder-writer takes the issuer's card.
//!
//! The pass is idempotent and runs after the issue pass on every sync. The
//! ledger row `eep-resolved:<agreement>:<commitment>` is written last, so a
//! crash anywhere before it is repaired by the next pass.

use std::collections::HashSet;

use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    deal::{
        Commitment, CommitmentKind,
        transition::{CommitmentState, EepOutcome, ISSUER_TICK_GRACE_SECS, commitment_track_end},
    },
    eep::{self, CommitmentEep, EepReturnTerms, resolve::Resolution},
    method::{
        SiblingError, call_sibling,
        obligation::{
            ReceiveInput, ReceiveOutput, ResolveReturnInput, ResolveReturnOutput, ReturnOutcome,
        },
    },
    paging,
    progress::{AgreementEvent, AgreementState},
    services,
    transaction::DealRole,
};

use super::{
    AGREEMENTS, AgreementRow, FULFILMENTS, FulfilmentsRow, LEDGER, PAYMENTS, PaymentsRow,
    eep_cards::{self, CardMatch},
    eep_issue, fulfilment_ops, get_row,
    ledger::{LedgerKind, LedgerRow, confirmed_id},
    payment_ops, progress_ops,
};

/// The ledger row that ends the resolve pass for one `eep-return`.
pub(crate) fn eep_resolved_id(agreement: &str, commitment_id: &str) -> String {
    format!("eep-resolved:{agreement}:{commitment_id}")
}

/// One `eep-return` commitment this node must settle.
struct ReturnTarget<'a> {
    agreement: &'a AgreementRow,
    commitment: &'a Commitment,
    role: DealRole,
    terms: EepReturnTerms,
    /// This node is the EEP issuer: it receives the return and claims it.
    issuer: bool,
}

impl ReturnTarget<'_> {
    fn writer(&self) -> bool {
        self.role == DealRole::QuoteAuthor
    }
}

/// Runs the resolve pass over every agreement of `conversation`.
pub(crate) async fn run<H: AppHost>(host: &H, conversation: &str, owner: &str, now: u64) {
    let filter = json!({ "conversation": conversation }).to_string();
    let Ok(rows) = paging::query_all::<_, AgreementRow>(host, AGREEMENTS, Some(filter)).await
    else {
        return;
    };
    for row in rows
        .iter()
        .filter(|r| matches!(r.state, Some(AgreementState::Agreed | AgreementState::Closed)))
    {
        for target in targets(row, owner) {
            // Boxed: the resolve step's future is large, and the sync that
            // runs the pass is already deep.
            let _ = Box::pin(resolve_one(host, &target, now)).await;
        }
    }
}

/// The `eep-return` commitments of a formed agreement that this node must
/// settle: the ones it receives (it is the EEP issuer), and the ones it
/// gives while it is the writer (the holder-writer takes the issuer's card).
fn targets<'a>(row: &'a AgreementRow, owner: &str) -> Vec<ReturnTarget<'a>> {
    let Some(role) = eep_issue::role_of(row, owner) else {
        return Vec::new();
    };
    row.terms
        .commitments
        .iter()
        .filter(|c| c.kind == CommitmentKind::EepReturn)
        .filter_map(|c| {
            let issuer = c.giver != role;
            let holder_writer = c.giver == role && role == DealRole::QuoteAuthor;
            if !issuer && !holder_writer {
                return None;
            }
            let value = c.eep.as_ref()?;
            let CommitmentEep::Return(terms) = eep::parse_commitment_eep(c.kind, value).ok()?
            else {
                return None;
            };
            Some(ReturnTarget { agreement: row, commitment: c, role, terms, issuer })
        })
        .collect()
}

/// One commitment. A storage or sibling fault leaves no ledger row, so the
/// next pass tries again.
async fn resolve_one<H: AppHost>(
    host: &H,
    target: &ReturnTarget<'_>,
    now: u64,
) -> Result<(), String> {
    let agreement = &target.agreement.quote_record_id;
    let commitment_id = &target.commitment.commitment_id;
    let id = eep_resolved_id(agreement, commitment_id);
    if get_row::<LedgerRow, _>(host, LEDGER, &id).await?.is_some() {
        return Ok(());
    }
    let Some(state) = target
        .agreement
        .commitments
        .iter()
        .find(|p| &p.commitment_id == commitment_id)
        .map(|p| p.state)
    else {
        return Ok(());
    };
    match state {
        CommitmentState::Closed => {
            return write_outcome(host, agreement, commitment_id, "closed", now).await;
        }
        CommitmentState::Reinstated => {
            return write_outcome(host, agreement, commitment_id, "reinstated", now).await;
        }
        CommitmentState::Cancelled | CommitmentState::Failed => {
            return write_outcome(host, agreement, commitment_id, "ended", now).await;
        }
        CommitmentState::EndedUnconfirmed => {
            return resolve_ended_unconfirmed(host, target, now).await;
        }
        _ => {}
    }
    if target.agreement.state != Some(AgreementState::Agreed) {
        return Ok(());
    }
    if target.issuer {
        resolve_issuer(host, target, now).await
    } else {
        resolve_holder_writer(host, target, now).await
    }
}

/// The issuer resolves a return while the commitment is still open.
async fn resolve_issuer<H: AppHost>(
    host: &H,
    target: &ReturnTarget<'_>,
    now: u64,
) -> Result<(), String> {
    // The counterparty issuer resolves only after it confirmed its claim.
    if !target.writer() && !claim_confirmed(host, target).await? {
        return Ok(());
    }
    let (last_resort, signed) = issuer_view(host, target, now).await?;
    let resolution = eep::resolve::resolve(
        &target.agreement.terms,
        target.role,
        &target.agreement.commitments,
        last_resort,
        |id| signed.contains(id),
    );
    let Some(outcome) = outcome_of(resolution) else { return Ok(()) };
    sign_and_send(host, target, outcome, now, false).await
}

/// A commitment that already ended `ended-unconfirmed` still gets its
/// version when the issuer holds the claim. The ledger value stays `ended`.
async fn resolve_ended_unconfirmed<H: AppHost>(
    host: &H,
    target: &ReturnTarget<'_>,
    now: u64,
) -> Result<(), String> {
    if !target.issuer {
        return receive_ended(host, target, now).await;
    }
    let (last_resort, signed) = issuer_view(host, target, now).await?;
    let resolution = eep::resolve::resolve(
        &target.agreement.terms,
        target.role,
        &target.agreement.commitments,
        last_resort,
        |id| signed.contains(id),
    );
    let Some(outcome) = outcome_of(resolution) else { return Ok(()) };
    sign_and_send(host, target, outcome, now, true).await
}

async fn claim_confirmed<H: AppHost>(host: &H, target: &ReturnTarget<'_>) -> Result<bool, String> {
    let id = confirmed_id(&target.agreement.quote_record_id, &target.commitment.commitment_id);
    Ok(get_row::<LedgerRow, _>(host, LEDGER, &id).await?.is_some())
}

/// Whether the issuer reads G from its own view, and which giver's halves it
/// signed. Only the counterparty needs the last resort; the writer's decision
/// already made its commitments final.
async fn issuer_view<H: AppHost>(
    host: &H,
    target: &ReturnTarget<'_>,
    now: u64,
) -> Result<(bool, HashSet<String>), String> {
    let signed = signed_own_halves(host, target.agreement, target.role).await?;
    let last_resort = !target.writer()
        && now
            >= commitment_track_end(
                &target.agreement.terms,
                target.commitment,
                target.agreement.agreed_at_secs.unwrap_or(now),
            )
            .saturating_add(ISSUER_TICK_GRACE_SECS);
    Ok((last_resort, signed))
}

fn outcome_of(resolution: Resolution) -> Option<ReturnOutcome> {
    match resolution {
        Resolution::Close => Some(ReturnOutcome::Close),
        Resolution::Reinstate => Some(ReturnOutcome::Reinstate),
        Resolution::NotYet | Resolution::NotReached => None,
    }
}

/// Signs the version through `obligation`, sends it as an `eep` card, and,
/// when this node is the writer, applies the matching `eep-version` event.
async fn sign_and_send<H: AppHost>(
    host: &H,
    target: &ReturnTarget<'_>,
    outcome: ReturnOutcome,
    now: u64,
    ended: bool,
) -> Result<(), String> {
    let agreement = &target.agreement.quote_record_id;
    let commitment_id = &target.commitment.commitment_id;
    let found = find_return_card(host, target).await?;
    let input = ResolveReturnInput {
        agreement: agreement.clone(),
        commitment_id: commitment_id.clone(),
        outcome,
        found_card: found,
    };
    let out = match call_sibling::<_, ResolveReturnInput, ResolveReturnOutput>(
        host,
        services::OBLIGATION,
        "obligation.resolve-return",
        &input,
    )
    .await
    {
        Ok(out) => out,
        // `claim-not-held` and a superseded version leave nothing to send. An
        // ended commitment has no later pass that would finish it.
        Err(SiblingError::Refused(_)) if ended => {
            return write_outcome(host, agreement, commitment_id, "ended", now).await;
        }
        Err(SiblingError::Refused(_)) => return Ok(()),
        Err(SiblingError::Transport(_) | SiblingError::BadReply(_)) => return Ok(()),
    };
    let Some(facts) = eep_issue::return_facts_for(target.agreement, target.commitment) else {
        return Ok(());
    };
    let Ok((verified, checked)) = eep_issue::verify_return_version(&out.envelope, &facts, now)
    else {
        return Ok(());
    };
    if !eep_issue::send_version_card(host, target.agreement, &out.envelope, now).await {
        return Ok(());
    }
    if target.writer() {
        apply_version(host, target.agreement, commitment_id, checked, &verified.record_id, now)
            .await;
    }
    if ended {
        write_outcome(host, agreement, commitment_id, "ended", now).await
    } else {
        write_outcome(
            host,
            agreement,
            commitment_id,
            if outcome == ReturnOutcome::Close { "closed" } else { "reinstated" },
            now,
        )
        .await
    }
}

/// The holder-writer takes the issuer's card, receives it, and applies it.
async fn resolve_holder_writer<H: AppHost>(
    host: &H,
    target: &ReturnTarget<'_>,
    now: u64,
) -> Result<(), String> {
    let Some(envelope) = find_return_card(host, target).await? else {
        return Ok(());
    };
    let Some(facts) = eep_issue::return_facts_for(target.agreement, target.commitment) else {
        return Ok(());
    };
    let (verified, outcome) = match eep_issue::verify_return_version(&envelope, &facts, now) {
        Ok(checked) => checked,
        Err(_) => {
            return write_outcome(
                host,
                &target.agreement.quote_record_id,
                &target.commitment.commitment_id,
                "refused",
                now,
            )
            .await;
        }
    };
    receive_and_apply(host, target, &envelope, outcome, &verified.record_id, now, false).await
}

/// A holder-writer whose commitment already ended `ended-unconfirmed` still
/// receives the issuer's card. The ledger value stays `ended`.
async fn receive_ended<H: AppHost>(
    host: &H,
    target: &ReturnTarget<'_>,
    now: u64,
) -> Result<(), String> {
    let Some(envelope) = find_return_card(host, target).await? else {
        return Ok(());
    };
    let Some(facts) = eep_issue::return_facts_for(target.agreement, target.commitment) else {
        return Ok(());
    };
    let (verified, outcome) = match eep_issue::verify_return_version(&envelope, &facts, now) {
        Ok(checked) => checked,
        Err(_) => {
            return write_outcome(
                host,
                &target.agreement.quote_record_id,
                &target.commitment.commitment_id,
                "ended",
                now,
            )
            .await;
        }
    };
    receive_and_apply(host, target, &envelope, outcome, &verified.record_id, now, true).await
}

async fn receive_and_apply<H: AppHost>(
    host: &H,
    target: &ReturnTarget<'_>,
    envelope: &str,
    outcome: EepOutcome,
    record_id: &str,
    now: u64,
    ended: bool,
) -> Result<(), String> {
    match call_sibling::<_, ReceiveInput, ReceiveOutput>(
        host,
        services::OBLIGATION,
        "obligation.receive",
        &ReceiveInput { envelope: envelope.to_string() },
    )
    .await
    {
        Ok(_) => {}
        Err(SiblingError::Transport(_) | SiblingError::BadReply(_)) => return Ok(()),
        Err(SiblingError::Refused(_)) if ended => {
            return write_outcome(
                host,
                &target.agreement.quote_record_id,
                &target.commitment.commitment_id,
                "ended",
                now,
            )
            .await;
        }
        Err(SiblingError::Refused(_)) => {
            return write_outcome(
                host,
                &target.agreement.quote_record_id,
                &target.commitment.commitment_id,
                "refused",
                now,
            )
            .await;
        }
    }
    apply_version(
        host,
        target.agreement,
        &target.commitment.commitment_id,
        outcome,
        record_id,
        now,
    )
    .await;
    write_outcome(
        host,
        &target.agreement.quote_record_id,
        &target.commitment.commitment_id,
        if ended {
            "ended"
        } else if outcome == EepOutcome::Closed {
            "closed"
        } else {
            "reinstated"
        },
        now,
    )
    .await
}

async fn apply_version<H: AppHost>(
    host: &H,
    row: &AgreementRow,
    commitment_id: &str,
    outcome: EepOutcome,
    record_id: &str,
    now: u64,
) {
    let _ = progress_ops::transition_at(
        host,
        &row.quote_record_id,
        AgreementEvent::EepVersion {
            commitment_id: commitment_id.to_string(),
            outcome,
            record_id: record_id.to_string(),
        },
        now,
    )
    .await;
}

pub(crate) async fn write_outcome<H: AppHost>(
    host: &H,
    agreement: &str,
    commitment_id: &str,
    value: &str,
    now: u64,
) -> Result<(), String> {
    eep_issue::write_ledger(
        host,
        LedgerKind::EepReturn,
        &eep_resolved_id(agreement, commitment_id),
        agreement,
        commitment_id,
        value,
        now,
    )
    .await
}

/// Finds the issuer's `eep` card of version v+1: a close or a reinstatement
/// with this agreement and commitment.
async fn find_return_card<H: AppHost>(
    host: &H,
    target: &ReturnTarget<'_>,
) -> Result<Option<String>, String> {
    let Some(facts) = eep_issue::return_facts_for(target.agreement, target.commitment) else {
        return Ok(None);
    };
    let Some(version) = target.terms.version.checked_add(1) else {
        return Ok(None);
    };
    eep_cards::find_card_envelope(
        host,
        &target.agreement.conversation,
        CardMatch {
            agreement: &target.agreement.quote_record_id,
            commitment_id: &target.commitment.commitment_id,
            version,
            issuer_did: &facts.issuer_did,
            causes: &["returned", "reinstated"],
        },
    )
    .await
}

/// The issuer-given commitments whose giver's half this node signed.
async fn signed_own_halves<H: AppHost>(
    host: &H,
    row: &AgreementRow,
    role: DealRole,
) -> Result<HashSet<String>, String> {
    let mut signed = HashSet::new();
    for c in row.terms.commitments.iter().filter(|c| c.giver == role) {
        match c.kind {
            CommitmentKind::Fulfilment => {
                let id = fulfilment_ops::fulfilment_id(&row.quote_record_id, &c.commitment_id);
                if let Some(f) = get_row::<FulfilmentsRow, _>(host, FULFILMENTS, &id).await?
                    && match role {
                        DealRole::QuoteAuthor => f.quote_author.is_some(),
                        DealRole::Counterparty => f.counterparty.is_some(),
                    }
                {
                    signed.insert(c.commitment_id.clone());
                }
            }
            CommitmentKind::Currency => {
                let id = payment_ops::payment_id(&row.quote_record_id, &c.commitment_id);
                if let Some(p) = get_row::<PaymentsRow, _>(host, PAYMENTS, &id).await?
                    && !match role {
                        DealRole::QuoteAuthor => p.quote_author,
                        DealRole::Counterparty => p.counterparty,
                    }
                    .is_empty()
                {
                    signed.insert(c.commitment_id.clone());
                }
            }
            CommitmentKind::EepIssue | CommitmentKind::EepReturn => {}
        }
    }
    Ok(signed)
}

#[cfg(test)]
mod tests;
