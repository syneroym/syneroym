//! The deposit proof and its check: what a sender keeps so that anyone can
//! check that a mailbox stored this message for this destination at a given
//! time.

use serde::{Deserialize, Serialize};
use syneroym_signed_record::{KeyCheck, RevocationReason, RevocationSource, RevocationStatus};

use crate::{
    Deposit, DepositId, MAX_CLOCK_SKEW_SECS, MailboxPublicKey, MessageContent, OpenedMessage,
    Plaintext, Receipt, SealSeed, SealedBytes, SentDeposit, SignedOutcome, StoredFacts, crypto,
    error::DepositProofError, message,
};

pub const DEPOSIT_PROOF_VERSION: u32 = 1;

/// What a sender keeps of one deposit so that anyone can check that a mailbox
/// stored this message for this destination at the stored time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DepositProof {
    pub proof_version: u32,
    /// The receiver's signed service record the sender used, as JSON text.
    /// This crate does not read it: the caller verifies it and passes what it
    /// names as `ReceiverMailbox`.
    pub receiver_record: String,
    pub destination: String,
    /// The depositor's member master DID.
    pub sender: String,
    pub deposit_id: DepositId,
    pub ttl_secs: u64,
    pub seal_seed: SealSeed,
    pub plaintext: Plaintext,
    /// `stored`, with the mailbox's proof.
    pub stored_receipt: Receipt,
    /// The final receipt, when one came.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub final_receipt: Option<Receipt>,
}

/// What the receiver's signed service record says, after the caller verified
/// it.
#[derive(Debug, Clone, Copy)]
pub struct ReceiverMailbox<'a> {
    /// The record's service id.
    pub destination: &'a str,
    /// The record's mailbox service id: the mailbox node DID.
    pub mailbox: &'a str,
    /// The record's mailbox key.
    pub key: &'a MailboxPublicKey,
    /// Unix seconds. The pkarr packet timestamp is in microseconds: divide it
    /// by 1,000,000 before passing it here.
    pub signed_at_secs: u64,
    /// The record's `not_after`, in Unix seconds as `EndpointInfo.not_after`
    /// stores it. No conversion.
    pub not_after_secs: u64,
}

/// The call the message must carry.
#[derive(Debug, Clone, Copy)]
pub struct ExpectedCall<'a> {
    pub interface: &'a str,
    pub method: &'a str,
}

/// A final receipt that verified, with the revocation check of the key that
/// signed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckedFinal {
    pub outcome: SignedOutcome,
    /// `Unknown` when the receiver master's anchor was missing, stale or
    /// unreadable. The receipt still counts, but a caller may show
    /// "revocation not checked".
    pub key_status: RevocationStatus,
}

/// A deposit proof that passed every check of this crate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckedDeposit {
    /// The opened message: content, sender certificate, send time, deposit
    /// id and message hash.
    pub message: OpenedMessage,
    /// T: when the mailbox stored it.
    pub stored_at_secs: u64,
    /// `Unknown` when the sender master's anchor could not be read.
    pub sender_key_status: RevocationStatus,
    /// A `delivered` (or signed `rejected`) final receipt that verified and
    /// whose signing key passed the final-key rule. `None` when the proof has
    /// no final receipt, when it did not verify, or when its key failed the
    /// final-key rule.
    pub final_outcome: Option<CheckedFinal>,
}

impl DepositProof {
    /// Checks the proof. `receiver` carries the facts the caller read from
    /// the receiver's verified service record, and `now_secs` is the
    /// verifier's clock.
    pub fn check(
        &self,
        receiver: ReceiverMailbox<'_>,
        call: ExpectedCall<'_>,
        revocations: &dyn RevocationSource,
        now_secs: u64,
    ) -> Result<CheckedDeposit, DepositProofError> {
        self.check_version()?;
        check_destination(&self.destination, receiver.destination)?;
        let deposit = self.reseal(receiver.key)?;
        let facts = StoredFacts::for_deposit(receiver.mailbox, &self.sender, &deposit);
        let stored_at_secs =
            self.stored_receipt.verify_stored(&facts).map_err(DepositProofError::NotStored)?;
        check_stored_time(receiver, stored_at_secs, now_secs)?;
        let message = self.open_at(stored_at_secs)?;
        check_sender(&message, &self.sender)?;
        check_call(&message.content, call)?;
        let sender_key_status = sender_key_rule(revocations, &message, stored_at_secs)?;
        let final_outcome = self.check_final(revocations, &message, now_secs);
        Ok(CheckedDeposit { message, stored_at_secs, sender_key_status, final_outcome })
    }

    fn check_version(&self) -> Result<(), DepositProofError> {
        if self.proof_version == DEPOSIT_PROOF_VERSION {
            Ok(())
        } else {
            Err(DepositProofError::UnsupportedVersion(self.proof_version))
        }
    }

    /// Re-seals the kept plaintext with the kept seed and the mailbox key.
    /// The signed hash in the stored receipt compares these bytes.
    fn reseal(&self, key: &MailboxPublicKey) -> Result<Deposit, DepositProofError> {
        let sealed =
            crypto::seal_to_seeded(key.as_bytes(), self.plaintext.as_slice(), &self.seal_seed)
                .map_err(|e| DepositProofError::Seal(e.to_string()))?;
        Ok(Deposit {
            destination: self.destination.clone(),
            deposit_id: self.deposit_id,
            ttl_secs: self.ttl_secs,
            sealed: SealedBytes::new(sealed),
        })
    }

    fn open_at(&self, stored_at_secs: u64) -> Result<OpenedMessage, DepositProofError> {
        message::verify_message(
            &self.plaintext,
            &self.destination,
            &self.deposit_id,
            stored_at_secs,
        )
        .map_err(DepositProofError::Message)
    }

    fn check_final(
        &self,
        revocations: &dyn RevocationSource,
        message: &OpenedMessage,
        now_secs: u64,
    ) -> Option<CheckedFinal> {
        let receipt = self.final_receipt.as_ref()?;
        let sent = SentDeposit {
            deposit_id: self.deposit_id,
            receiver_service_id: self.destination.clone(),
            sender_master_did: self.sender.clone(),
            message_hash: message.message_hash,
            sent_at_secs: message.sent_at_secs,
        };
        let outcome = receipt.verify_signed(&sent, MAX_CLOCK_SKEW_SECS, now_secs).ok()?;
        let (at_secs, key) = final_receipt_key(receipt)?;
        let key_status = final_key_status(revocations, &self.destination, key, at_secs)?;
        Some(CheckedFinal { outcome, key_status })
    }
}

fn check_destination(proof: &str, record: &str) -> Result<(), DepositProofError> {
    if proof == record { Ok(()) } else { Err(DepositProofError::WrongDestination) }
}

/// The stored time must be plausible for the verifier and inside the
/// receiver record's validity.
fn check_stored_time(
    receiver: ReceiverMailbox<'_>,
    stored_at_secs: u64,
    now_secs: u64,
) -> Result<(), DepositProofError> {
    if stored_at_secs > now_secs.saturating_add(MAX_CLOCK_SKEW_SECS) {
        return Err(DepositProofError::StoredInFuture);
    }
    let outside = stored_at_secs > receiver.not_after_secs
        || receiver.signed_at_secs > stored_at_secs.saturating_add(MAX_CLOCK_SKEW_SECS);
    if outside {
        return Err(DepositProofError::OutsideRecord { at_secs: stored_at_secs });
    }
    Ok(())
}

fn check_sender(message: &OpenedMessage, sender: &str) -> Result<(), DepositProofError> {
    if message.sender_master_did() == sender { Ok(()) } else { Err(DepositProofError::WrongSender) }
}

fn check_call(content: &MessageContent, call: ExpectedCall<'_>) -> Result<(), DepositProofError> {
    if content.interface == call.interface && content.method == call.method {
        Ok(())
    } else {
        Err(DepositProofError::WrongCall {
            interface: content.interface.clone(),
            method: content.method.clone(),
        })
    }
}

/// A `retired` key keeps a message whose send time is before its effective
/// time. A `compromised` key keeps it only when the stored time, written by a
/// third party, is before it.
fn sender_key_rule(
    revocations: &dyn RevocationSource,
    message: &OpenedMessage,
    stored_at_secs: u64,
) -> Result<RevocationStatus, DepositProofError> {
    match revocations.check_key(message.sender_master_did(), message.sender_instance_did()) {
        KeyCheck::NotListed => Ok(RevocationStatus::Good),
        KeyCheck::Unknown => Ok(RevocationStatus::Unknown),
        KeyCheck::Listed(entry) => match entry.reason {
            RevocationReason::Retired => {
                let effective_from_secs = entry.effective_from();
                if message.sent_at_secs < effective_from_secs {
                    Ok(RevocationStatus::Good)
                } else {
                    Err(DepositProofError::SenderKeyRetired { effective_from_secs })
                }
            }
            RevocationReason::Compromised => {
                let effective_from_secs = entry.effective_from();
                if stored_at_secs < effective_from_secs {
                    Ok(RevocationStatus::Good)
                } else {
                    Err(DepositProofError::SenderKeyCompromised { effective_from_secs })
                }
            }
        },
    }
}

/// The time and the signing key of a `delivered` or signed `rejected`
/// receipt.
fn final_receipt_key(receipt: &Receipt) -> Option<(u64, &str)> {
    match receipt {
        Receipt::Delivered { at_secs, proof }
        | Receipt::Rejected { at_secs, proof: Some(proof), .. } => {
            Some((*at_secs, proof.receiver_certificate.temporary_did.as_str()))
        }
        _ => None,
    }
}

/// Applies `master`'s entry for the receipt's key. `None` means the receipt
/// does not count.
fn final_key_status(
    revocations: &dyn RevocationSource,
    master: &str,
    key: &str,
    at_secs: u64,
) -> Option<RevocationStatus> {
    match revocations.check_key(master, key) {
        KeyCheck::NotListed => Some(RevocationStatus::Good),
        KeyCheck::Unknown => Some(RevocationStatus::Unknown),
        // The receipt time is written by the receiver, so it can only excuse a
        // `retired` key. A `compromised` key has no third-party time to use.
        KeyCheck::Listed(entry) => match entry.reason {
            RevocationReason::Retired if at_secs < entry.effective_from() => {
                Some(RevocationStatus::Good)
            }
            _ => None,
        },
    }
}

#[cfg(test)]
mod tests;
