//! When a publisher may say that it did not receive a commitment.

use crate::{
    deal::{
        SettlementRole,
        transition::{CommitmentState, TRACK_WINDOW_SECS},
    },
    eep::{Cause, EepPayload},
    presentation::{CommitmentOutcome, PresentationView},
    record::RECORD_PAYMENT_REQUEST,
    reputation::proof::{self, ProofError},
    transaction::DealRole,
};

/// What the rule reads besides the commitment id.
#[derive(Debug, Clone, Copy)]
pub struct NotReceivedInput<'a> {
    pub view: &'a PresentationView,
    /// Versions the caller has verified.
    pub eep_versions: &'a [EepPayload],
    pub publisher_did: &'a str,
    pub received_at_secs: u64,
}

/// Checks that the publisher may list `commitment_id` as not received.
pub fn check_not_received(
    input: &NotReceivedInput<'_>,
    commitment_id: &str,
) -> Result<(), ProofError> {
    let deal = &input.view.deal;
    let subject = if input.publisher_did == deal.quote_author_did {
        deal.counterparty_did.as_str()
    } else if input.publisher_did == deal.counterparty_did {
        deal.quote_author_did.as_str()
    } else {
        return Err(ProofError::NotReceivedInvalid);
    };
    let commitment = input
        .view
        .commitments
        .iter()
        .find(|c| c.id == commitment_id)
        .ok_or(ProofError::NotReceivedInvalid)?;
    if giver_did(input.view, commitment) == input.publisher_did
        || publisher_confirmed(input, commitment_id)
        || publisher_signed_failure(input, commitment_id)
        || !state_allows(input, commitment, subject)
    {
        return Err(ProofError::NotReceivedInvalid);
    }
    Ok(())
}

pub(super) fn giver_did<'a>(view: &'a PresentationView, commitment: &CommitmentOutcome) -> &'a str {
    match commitment.giver {
        DealRole::QuoteAuthor => &view.deal.quote_author_did,
        DealRole::Counterparty => &view.deal.counterparty_did,
    }
}

/// Whether the record holds the publisher's own signature that it received
/// the commitment. One signature cannot say both.
fn publisher_confirmed(input: &NotReceivedInput<'_>, commitment_id: &str) -> bool {
    let receiver_half = input.view.settlement.iter().any(|s| {
        s.commitment_id == commitment_id
            && s.issuer == input.publisher_did
            && s.role == SettlementRole::Receiver
            // A payment request asks for money. It does not say it came.
            && !is_payment_request(input.view, &s.record_id)
    });
    receiver_half || signed_version_of(input, commitment_id, input.publisher_did)
}

/// Whether the record holds the publisher's own signed failure of the
/// commitment. A failure counts against its signer, so the signer cannot also
/// say that the other party did not deliver.
fn publisher_signed_failure(input: &NotReceivedInput<'_>, commitment_id: &str) -> bool {
    input
        .view
        .failures
        .iter()
        .any(|f| f.commitment_id == commitment_id && f.issuer == input.publisher_did)
}

fn is_payment_request(view: &PresentationView, record_id: &str) -> bool {
    view.records.iter().any(|r| r.record_id == record_id && r.record_type == RECORD_PAYMENT_REQUEST)
}

/// Whether an EEP version that `issuer_did` signed settles this commitment.
fn signed_version_of(input: &NotReceivedInput<'_>, commitment_id: &str, issuer_did: &str) -> bool {
    let agreement = input.view.deal.agreement.as_str();
    input.eep_versions.iter().any(|version| {
        version.issuer_did == issuer_did && names(&version.cause, agreement, commitment_id)
    })
}

pub(super) fn names(cause: &Cause, agreement: &str, commitment_id: &str) -> bool {
    match cause {
        Cause::Issued { agreement: a, commitment_id: c }
        | Cause::Returned { agreement: a, commitment_id: c }
        | Cause::Reinstated { agreement: a, commitment_id: c } => {
            a == agreement && c == commitment_id
        }
        Cause::SplitPart { .. } | Cause::Split { .. } | Cause::Transferred { .. } => false,
    }
}

fn state_allows(
    input: &NotReceivedInput<'_>,
    commitment: &CommitmentOutcome,
    subject: &str,
) -> bool {
    let publisher_is_writer = input.publisher_did == input.view.deal.quote_author_did;
    match commitment.state {
        Some(CommitmentState::Claimed | CommitmentState::EndedUnconfirmed) => true,
        Some(
            CommitmentState::Fulfilled
            | CommitmentState::Acknowledged
            | CommitmentState::Issued
            | CommitmentState::Reissued,
        ) => !publisher_is_writer && !signed_version_of(input, &commitment.id, subject),
        Some(CommitmentState::Cancelled | CommitmentState::Failed | CommitmentState::Refused) => {
            !publisher_is_writer
        }
        Some(
            CommitmentState::Promised
            | CommitmentState::PaymentRequested
            | CommitmentState::Endorsed,
        )
        | None => has_giver_half(input.view, &commitment.id, subject) || is_overdue(input),
        Some(CommitmentState::Closed | CommitmentState::Reinstated) => false,
    }
}

fn has_giver_half(view: &PresentationView, commitment_id: &str, subject: &str) -> bool {
    view.settlement.iter().any(|s| {
        s.commitment_id == commitment_id && s.issuer == subject && s.role == SettlementRole::Giver
    })
}

/// No track ends sooner than this after the deal formed.
fn is_overdue(input: &NotReceivedInput<'_>) -> bool {
    proof::formed_at_secs(input.view)
        .is_some_and(|at| input.received_at_secs > at.saturating_add(TRACK_WINDOW_SECS))
}
