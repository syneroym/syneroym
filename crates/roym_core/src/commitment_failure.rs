//! Signed commitment-failure records.
//!
//! The party whose node owns a commitment's hold signs it when its node
//! cannot keep the hold it took for that commitment (the giver for an
//! extension reservation, the receiver for an `eep-return` claim). The writer
//! of the agreement files it, marks that commitment `failed`, and cancels
//! the others.
//!
//! The record names no party DID. Who may sign it is a rule of the writer: the
//! signer must be the commitment's hold owner, which the agreement it already
//! holds shows.

use serde::{Deserialize, Serialize};
use syneroym_signed_record::VerifyOptions;
use thiserror::Error;

use crate::{
    deal::{CommitmentKind, ExtensionRef},
    extension::{self, Manifest},
    intent,
    record::{self, RECORD_COMMITMENT_FAILURE},
    transaction::DealRole,
    verdict::RecordVerdict,
};

pub const COMMITMENT_FAILURE_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CommitmentFailureError {
    #[error("agreement '{0}' must start with 'rec_'")]
    InvalidAgreement(String),
    #[error("conversation id is empty")]
    ConversationEmpty,
    #[error("commitment_id is empty")]
    CommitmentIdEmpty,
}

/// Why a commitment failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FailureReason {
    /// The giver's reservation was taken by another booking before the giver
    /// confirmed it, or the giver had already released it. Signed by the
    /// commitment's giver.
    ReservationLost,
    /// The receiver's claim on a returned EEP version was taken by another
    /// agreement before the receiver confirmed it. Signed by the commitment's
    /// receiver (the EEP issuer).
    EepClaimed,
}

impl FailureReason {
    /// The reason as it is written in a snapshot's commitment line.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ReservationLost => "reservation-lost",
            Self::EepClaimed => "eep-claimed",
        }
    }
}

/// The party whose node takes, confirms and releases the hold of a
/// commitment: the giver for an extension with a reserve hook, the receiver
/// (the issuer) for an `eep-return`, and nobody for every other commitment.
#[must_use]
pub fn hold_owner(
    kind: CommitmentKind,
    giver: DealRole,
    extension: Option<&ExtensionRef>,
) -> Option<DealRole> {
    if kind == CommitmentKind::EepTransfer {
        Some(giver)
    } else if kind == CommitmentKind::EepReturn {
        Some(giver.other())
    } else if extension
        .and_then(|e| extension::registry().workflow(e))
        .is_some_and(Manifest::has_reserve_hook)
    {
        Some(giver)
    } else {
        None
    }
}

/// Who may sign a commitment failure for a commitment, and with what reason.
#[must_use]
pub fn failure_rule(
    kind: CommitmentKind,
    giver: DealRole,
    extension: Option<&ExtensionRef>,
) -> Option<(DealRole, FailureReason)> {
    if kind == CommitmentKind::EepTransfer {
        return None;
    }
    let signer = hold_owner(kind, giver, extension)?;
    let reason = if kind == CommitmentKind::EepReturn {
        FailureReason::EepClaimed
    } else {
        FailureReason::ReservationLost
    };
    Some((signer, reason))
}

/// The signed payload of a `commitment-failure` record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommitmentFailurePayload {
    /// The quote version's record id. It is also the envelope's subject.
    pub agreement: String,
    pub conversation: String,
    pub commitment_id: String,
    pub reason: FailureReason,
}

impl CommitmentFailurePayload {
    pub fn validate(&self) -> Result<(), CommitmentFailureError> {
        if !self.agreement.starts_with("rec_") {
            return Err(CommitmentFailureError::InvalidAgreement(self.agreement.clone()));
        }
        if self.conversation.trim().is_empty() {
            return Err(CommitmentFailureError::ConversationEmpty);
        }
        if self.commitment_id.trim().is_empty() {
            return Err(CommitmentFailureError::CommitmentIdEmpty);
        }
        Ok(())
    }
}

/// Verifies a signed `commitment-failure` record envelope.
pub fn verify_commitment_failure(
    envelope: &str,
    now_secs: u64,
) -> RecordVerdict<CommitmentFailurePayload> {
    let opts = VerifyOptions::new(now_secs).allowing_expired();
    let verified = match record::verify_json(envelope, &opts) {
        Ok(v) => v,
        Err(e) => return RecordVerdict::refused(e.to_string()),
    };
    if verified.record_type != RECORD_COMMITMENT_FAILURE
        || verified.version != COMMITMENT_FAILURE_VERSION
    {
        return RecordVerdict::refused("not a commitment-failure record this build understands");
    }
    let payload: CommitmentFailurePayload = match serde_json::from_value(verified.payload.clone()) {
        Ok(p) => p,
        Err(e) => return RecordVerdict::refused(format!("payload: {e}")),
    };
    if let Err(e) = payload.validate() {
        return RecordVerdict::refused(e.to_string());
    }
    if verified.subject != payload.agreement {
        return RecordVerdict::refused("envelope subject does not match agreement");
    }
    if verified.expires_at_secs.is_some() {
        return RecordVerdict::refused("a commitment failure may not declare an expiry");
    }
    RecordVerdict {
        verified: true,
        expired: false,
        reason: None,
        revocation_status: Some(intent::revocation_status_word(verified.revocation_status)),
        record_id: Some(verified.record_id),
        issuer: Some(verified.issuer),
        signer_did: Some(verified.signer_did),
        issued_at_secs: Some(verified.issued_at_secs),
        expires_at_secs: None,
        supersedes: verified.supersedes,
        payload: Some(payload),
    }
}

#[cfg(test)]
mod tests;
