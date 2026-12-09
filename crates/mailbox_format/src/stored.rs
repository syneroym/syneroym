//! The mailbox's signature over a `stored` statement: the one receipt the
//! mailbox makes itself.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use syneroym_identity::{
    Identity,
    substrate::{self, verify_json_signature},
};

use crate::{Deposit, DepositId, Receipt, ReceiptError, STORED_DOMAIN};

/// What the mailbox signs when it stores a deposit, without the time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredFacts {
    /// The mailbox node DID: the signer.
    pub mailbox: String,
    /// The receiver's member master DID.
    pub destination: String,
    /// The depositor's member master DID, as the mailbox checked it.
    pub sender: String,
    pub deposit_id: DepositId,
    /// SHA-256 of the sealed bytes, exactly as deposited.
    pub sealed_hash: [u8; 32],
    pub ttl_secs: u64,
}

impl StoredFacts {
    /// The facts of `deposit` as `mailbox` stores it for `sender`.
    #[must_use]
    pub fn for_deposit(mailbox: &str, sender: &str, deposit: &Deposit) -> Self {
        Self {
            mailbox: mailbox.to_string(),
            destination: deposit.destination.clone(),
            sender: sender.to_string(),
            deposit_id: deposit.deposit_id,
            sealed_hash: Sha256::digest(deposit.sealed.as_slice()).into(),
            ttl_secs: deposit.ttl_secs,
        }
    }
}

/// The mailbox's signature over a `stored` statement. The mailbox signs with
/// its node key, whose `did:key` is the mailbox DID.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailboxProof {
    /// z-base-32 Ed25519 signature over the stored statement.
    pub signature: String,
}

fn stored_statement(facts: &StoredFacts, at_secs: u64) -> Value {
    json!({
        "domain": STORED_DOMAIN,
        "mailbox": facts.mailbox,
        "destination": facts.destination,
        "sender": facts.sender,
        "deposit_id": facts.deposit_id.to_string(),
        "sealed_hash": hex::encode(facts.sealed_hash),
        "ttl_secs": facts.ttl_secs,
        "at_secs": at_secs,
    })
}

impl Receipt {
    /// Signs a `stored` receipt. Refuses with `SignerMismatch` when
    /// `mailbox`'s DID is not `facts.mailbox`.
    pub fn sign_stored(
        mailbox: &Identity,
        facts: &StoredFacts,
        at_secs: u64,
    ) -> Result<Self, ReceiptError> {
        if substrate::derive_did_key(&mailbox.public_key()) != facts.mailbox {
            return Err(ReceiptError::SignerMismatch);
        }
        let signature = mailbox
            .sign_json(&stored_statement(facts, at_secs))
            .map_err(|e| ReceiptError::Json(e.to_string()))?;
        Ok(Self::Stored { at_secs, proof: Some(MailboxProof { signature }) })
    }

    /// Checks a signed `stored` receipt against facts the verifier built
    /// itself. Answers the stored time. `NotStored` for any other state,
    /// `Unsigned` for a `stored` with no proof, `BadSignature` when any fact
    /// differs.
    pub fn verify_stored(&self, facts: &StoredFacts) -> Result<u64, ReceiptError> {
        let (at_secs, proof) = match self {
            Self::Stored { at_secs, proof: Some(proof) } => (*at_secs, proof),
            Self::Stored { proof: None, .. } => return Err(ReceiptError::Unsigned),
            _ => return Err(ReceiptError::NotStored),
        };
        verify_json_signature(&facts.mailbox, &stored_statement(facts, at_secs), &proof.signature)
            .map_err(|_| ReceiptError::BadSignature)?;
        Ok(at_secs)
    }
}

#[cfg(test)]
mod tests;
