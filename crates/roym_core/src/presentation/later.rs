//! The commitment failures and steps a presentation carries: the checks that
//! tie each one to the deal, and what the view lists of them.

use std::collections::HashSet;

use super::{
    types::{FailureView, PresentationError, StepView},
    verify::DealRecords,
};
use crate::{
    commitment_failure::{self, CommitmentFailurePayload, FailureReason},
    deal::{SettlementRole, sd::SignedCommitment},
    extension,
    step::{self, StepPayload},
    transaction::{DealRole, RecordVerdict},
};

pub(super) type Failure<'a> =
    (&'a RecordVerdict<CommitmentFailurePayload>, &'a CommitmentFailurePayload);
pub(super) type Step<'a> = (&'a RecordVerdict<StepPayload>, &'a StepPayload);

pub(super) fn check<'a>(
    deal: &DealRecords<'a>,
    not_checked: &mut Vec<String>,
) -> Result<(), PresentationError> {
    let mut conversation = deal.conversation;
    check_failures(deal, &mut conversation, not_checked)?;
    check_steps(deal, &mut conversation, not_checked)
}

/// Ties a record to the deal, its conversation and one commitment of its
/// terms.
fn check_place<'a>(
    deal: &DealRecords<'a>,
    conversation: &mut Option<&'a str>,
    agreement: &str,
    named_conversation: &'a str,
    commitment_id: &str,
) -> Result<&'a SignedCommitment, PresentationError> {
    if agreement != deal.header.agreement {
        return Err(PresentationError::MultipleDeals(format!(
            "record agreement '{agreement}' does not match '{}'",
            deal.header.agreement
        )));
    }
    let expected = *conversation.get_or_insert(named_conversation);
    if named_conversation != expected {
        return Err(PresentationError::MultipleDeals(format!(
            "record conversation '{named_conversation}' does not match '{expected}'"
        )));
    }
    deal.signed_terms.commitments.iter().find(|c| c.commitment_id == commitment_id).ok_or_else(
        || {
            PresentationError::CommitmentMismatch(format!(
                "commitment '{commitment_id}' not found in deal terms"
            ))
        },
    )
}

fn party<'d>(deal: &'d DealRecords<'_>, role: DealRole) -> &'d str {
    match role {
        DealRole::QuoteAuthor => &deal.header.quote_author_did,
        DealRole::Counterparty => &deal.header.counterparty_did,
    }
}

fn check_failures<'a>(
    deal: &DealRecords<'a>,
    conversation: &mut Option<&'a str>,
    not_checked: &mut Vec<String>,
) -> Result<(), PresentationError> {
    let mut failed = HashSet::new();
    for (v, p) in &deal.failures {
        let commitment =
            check_place(deal, conversation, &p.agreement, &p.conversation, &p.commitment_id)?;
        if !failed.insert(p.commitment_id.as_str()) {
            return Err(PresentationError::DuplicateRecord("commitment-failure".to_string()));
        }
        let (signer, reason) = failure_signer(commitment, not_checked)?;
        if v.issuer.as_deref() != Some(party(deal, signer)) {
            return Err(PresentationError::PartyMismatch);
        }
        if p.reason != reason {
            return Err(PresentationError::CommitmentMismatch(format!(
                "commitment '{}' cannot fail for this reason",
                p.commitment_id
            )));
        }
    }
    Ok(())
}

/// Who signs a failure of `commitment` and with what reason. For an extension
/// this build does not know, only a lost reservation signed by the giver is
/// possible, and the view says that the extension was not checked.
fn failure_signer(
    commitment: &SignedCommitment,
    not_checked: &mut Vec<String>,
) -> Result<(DealRole, FailureReason), PresentationError> {
    let extension = commitment.extension.as_ref();
    if let Some(rule) =
        commitment_failure::failure_rule(commitment.kind, commitment.giver, extension)
    {
        return Ok(rule);
    }
    if extension.is_none_or(|e| extension::registry().workflow(e).is_some()) {
        return Err(PresentationError::CommitmentMismatch(format!(
            "commitment '{}' holds nothing that can fail",
            commitment.commitment_id
        )));
    }
    not_checked
        .push(format!("commitment_failure[{}].extension_not_known", commitment.commitment_id));
    Ok((commitment.giver, FailureReason::ReservationLost))
}

fn check_steps<'a>(
    deal: &DealRecords<'a>,
    conversation: &mut Option<&'a str>,
    not_checked: &mut Vec<String>,
) -> Result<(), PresentationError> {
    let mut seen = HashSet::new();
    for (v, p) in &deal.steps {
        let commitment =
            check_place(deal, conversation, &p.agreement, &p.conversation, &p.commitment_id)?;
        let record_id = v.record_id.as_deref().unwrap_or_default();
        if !seen.insert(record_id) {
            return Err(PresentationError::DuplicateRecord("step".to_string()));
        }
        let signer = match p.role {
            SettlementRole::Giver => commitment.giver,
            SettlementRole::Receiver => commitment.giver.other(),
        };
        if p.quote_author_did != deal.header.quote_author_did
            || p.counterparty_did != deal.header.counterparty_did
            || v.issuer.as_deref() != Some(party(deal, signer))
        {
            return Err(PresentationError::PartyMismatch);
        }
        if commitment.extension.as_ref() != Some(&p.extension) {
            return Err(PresentationError::CommitmentMismatch(format!(
                "step extension is not the extension of commitment '{}'",
                p.commitment_id
            )));
        }
        let declared =
            step::check_step_type(extension::registry(), &p.extension, &p.step_type, p.role)
                .map_err(|e| PresentationError::CommitmentMismatch(e.to_string()))?;
        if declared.is_none() {
            not_checked.push(format!("step[{record_id}].extension_not_known"));
        }
    }
    Ok(())
}

pub(super) fn failure_views(failures: &[Failure<'_>]) -> Vec<FailureView> {
    failures
        .iter()
        .map(|(v, p)| FailureView {
            record_id: v.record_id.clone().unwrap_or_default(),
            issuer: v.issuer.clone().unwrap_or_default(),
            commitment_id: p.commitment_id.clone(),
            reason: p.reason,
            issued_at_secs: v.issued_at_secs.unwrap_or(0),
        })
        .collect()
}

pub(super) fn step_views(steps: &[Step<'_>]) -> Vec<StepView> {
    steps
        .iter()
        .map(|(v, p)| StepView {
            record_id: v.record_id.clone().unwrap_or_default(),
            issuer: v.issuer.clone().unwrap_or_default(),
            commitment_id: p.commitment_id.clone(),
            role: p.role,
            step_type: p.step_type.clone(),
            issued_at_secs: v.issued_at_secs.unwrap_or(0),
        })
        .collect()
}
