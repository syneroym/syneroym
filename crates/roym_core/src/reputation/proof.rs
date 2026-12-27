//! Proof that a deal formed, and whose failure a failed commitment is.
//!
//! Every function reads a view that
//! [`verify_presentation`](crate::presentation::verify::verify_presentation)
//! produced, so signatures are checked once and in one place.

use crate::{
    deal::transition::{self, CommitmentState},
    presentation::{PresentationView, WriterCheck},
    progress::AgreementState,
    record::RECORD_AGREEMENT_RECEIPT,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ProofError {
    #[error("the records do not prove that the deal formed")]
    AgreementNotProved,
    #[error("a quote may not be shown as proof")]
    QuoteNotAllowed,
    #[error("the progress snapshot is not signed by the writer")]
    SnapshotNotWriter,
    #[error("the progress snapshot leaves a commitment out")]
    SnapshotIncomplete,
    #[error("this commitment may not be listed as not received")]
    NotReceivedInvalid,
}

impl ProofError {
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::AgreementNotProved => "agreement-not-proved",
            Self::QuoteNotAllowed => "quote-not-allowed",
            Self::SnapshotNotWriter => "snapshot-not-writer",
            Self::SnapshotIncomplete => "snapshot-incomplete",
            Self::NotReceivedInvalid => "not-received-invalid",
        }
    }
}

/// Checks that a verified presentation proves that the deal formed.
pub fn check_proof(view: &PresentationView) -> Result<(), ProofError> {
    if view.deal.quote_checked {
        return Err(ProofError::QuoteNotAllowed);
    }
    // The verifier refuses two halves of one role and two halves that
    // disagree, so two halves are one from each party over the same terms.
    if formed_at_secs(view).is_none() {
        return Err(ProofError::AgreementNotProved);
    }
    let Some(snapshot) = &view.snapshot else {
        return Ok(());
    };
    if view.writer != WriterCheck::Checked {
        return Err(ProofError::SnapshotNotWriter);
    }
    if view.commitments.iter().any(|c| c.state.is_none()) {
        return Err(ProofError::SnapshotIncomplete);
    }
    if snapshot.state == AgreementState::NotFormed {
        return Err(ProofError::AgreementNotProved);
    }
    Ok(())
}

/// The later of the two receipt halves' signing times. `None` without both
/// halves.
#[must_use]
pub fn formed_at_secs(view: &PresentationView) -> Option<u64> {
    let mut halves = view
        .records
        .iter()
        .filter(|r| r.record_type == RECORD_AGREEMENT_RECEIPT)
        .map(|r| r.issued_at_secs);
    let first = halves.next()?;
    let second = halves.next()?;
    Some(first.max(second))
}

/// The signing time of the snapshot when the writer signed it and every
/// commitment is final.
#[must_use]
pub fn final_snapshot_at_secs(view: &PresentationView) -> Option<u64> {
    let snapshot = view.snapshot.as_ref()?;
    let all_final = view.commitments.iter().all(|c| c.state.is_some_and(transition::is_final));
    (view.writer == WriterCheck::Checked && all_final).then_some(snapshot.issued_at_secs)
}

/// The DID a failed commitment counts against: the signer of its failure
/// record. A snapshot alone names nobody, because it is only the writer's
/// word, and the writer could blame the other party.
#[must_use]
pub fn fault_of<'a>(view: &'a PresentationView, commitment_id: &str) -> Option<&'a str> {
    let commitment = view.commitments.iter().find(|c| c.id == commitment_id)?;
    if commitment.state.is_some_and(|state| state != CommitmentState::Failed) {
        return None;
    }
    view.failures.iter().find(|f| f.commitment_id == commitment_id).map(|f| f.issuer.as_str())
}
