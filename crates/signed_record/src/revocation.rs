//! Revocation checks applied while verifying a signed record.
//!
//! A master publishes a small anchor that lists the keys it has revoked. A
//! record is checked against its own master's anchor only: a key listed in
//! another master's anchor has no effect on it.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::verify::{RevocationStatus, VerifiedRecord, VerifyError};

/// Why a key was revoked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RevocationReason {
    /// The key was taken out of use. Records it signed before the effective
    /// time keep their value.
    Retired,
    /// Someone else may hold the key. Records it signed need a countersign
    /// dated before the effective time.
    Compromised,
}

impl fmt::Display for RevocationReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Retired => f.write_str("retired"),
            Self::Compromised => f.write_str("compromised"),
        }
    }
}

/// One entry of a master anchor's revoked-key list.
///
/// JSON form: `["did:key:...", revoked_at_secs, effective_from_secs,
/// "retired"]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevokedKey {
    pub key: String,
    pub revoked_at_secs: u64,
    pub effective_from_secs: u64,
    pub reason: RevocationReason,
}

impl Serialize for RevokedKey {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        (&self.key, self.revoked_at_secs, self.effective_from_secs, self.reason)
            .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for RevokedKey {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let (key, revoked_at_secs, effective_from_secs, reason) =
            <(String, u64, u64, RevocationReason)>::deserialize(deserializer)?;
        Ok(Self { key, revoked_at_secs, effective_from_secs, reason })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RevokedKeyError {
    #[error("effective_from_secs {effective_from_secs} is after revoked_at_secs {revoked_at_secs}")]
    EffectiveAfterRevoked { effective_from_secs: u64, revoked_at_secs: u64 },
}

impl RevokedKey {
    /// Builds an entry a writer may publish. Refuses an effective time after
    /// the time the entry was written: a revocation into the future would let
    /// the key keep signing.
    pub fn new(
        key: String,
        revoked_at_secs: u64,
        effective_from_secs: u64,
        reason: RevocationReason,
    ) -> Result<Self, RevokedKeyError> {
        let entry = Self { key, revoked_at_secs, effective_from_secs, reason };
        entry.check()?;
        Ok(entry)
    }

    /// The same check as `new`, for an entry built another way.
    pub fn check(&self) -> Result<(), RevokedKeyError> {
        if self.effective_from_secs > self.revoked_at_secs {
            return Err(RevokedKeyError::EffectiveAfterRevoked {
                effective_from_secs: self.effective_from_secs,
                revoked_at_secs: self.revoked_at_secs,
            });
        }
        Ok(())
    }

    /// The time a record verifier applies. A reader takes the smaller of the
    /// two times, so an entry from another tool can never make a revocation
    /// start later than it was written.
    pub fn effective_from(&self) -> u64 {
        self.effective_from_secs.min(self.revoked_at_secs)
    }
}

/// What a reader learned from one master's anchor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnchorRevocations {
    pub entries: Vec<RevokedKey>,
    /// The anchor's own signed time in Unix seconds.
    pub signed_at_secs: u64,
}

/// How old an anchor may be for "not listed" to count as a known answer. A
/// published revocation stays true at any age, but an old anchor could be
/// replayed to hide a newer one, and only "not listed" can be wrong that way.
pub const ANCHOR_FRESH_SECS: u64 = 24 * 60 * 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RevocationCheck {
    Good,
    Revoked,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyCheck {
    /// The master's anchor was read, does not list the key, and is at most
    /// `ANCHOR_FRESH_SECS` old.
    NotListed,
    /// The master's anchor, of any age, lists the key.
    Listed(RevokedKey),
    /// No anchor for this master, or a stale anchor that does not list the key.
    Unknown,
}

pub trait RevocationSource {
    /// The entry of `master`'s own anchor that names `key`. An entry in any
    /// other master's anchor is never returned.
    fn check_key(&self, master: &str, key: &str) -> KeyCheck;
    /// Whether an issuer DID itself is revoked.
    fn check_did(&self, did: &str) -> RevocationCheck;
    /// Whether a record id is revoked.
    fn check_record(&self, record_id: &str) -> RevocationCheck;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct EmptyRevocations;

impl RevocationSource for EmptyRevocations {
    fn check_key(&self, _master: &str, _key: &str) -> KeyCheck {
        KeyCheck::Unknown
    }
    fn check_did(&self, _did: &str) -> RevocationCheck {
        RevocationCheck::Unknown
    }
    fn check_record(&self, _record_id: &str) -> RevocationCheck {
        RevocationCheck::Unknown
    }
}

#[derive(Debug, Clone)]
pub struct RevocationSet {
    now_secs: u64,
    anchors: BTreeMap<String, AnchorRevocations>,
    revoked_dids: BTreeSet<String>,
    revoked_records: BTreeSet<String>,
}

impl RevocationSet {
    /// The only constructor: the staleness rule needs a real "now", and a
    /// zero clock would make every anchor look fresh.
    pub fn new(now_secs: u64) -> Self {
        Self {
            now_secs,
            anchors: BTreeMap::new(),
            revoked_dids: BTreeSet::new(),
            revoked_records: BTreeSet::new(),
        }
    }

    #[must_use]
    pub fn with_revoked_did(mut self, did: impl Into<String>) -> Self {
        self.revoked_dids.insert(did.into());
        self
    }

    #[must_use]
    pub fn with_revoked_record(mut self, record_id: impl Into<String>) -> Self {
        self.revoked_records.insert(record_id.into());
        self
    }

    /// Replaces any anchor already held for `master`.
    pub fn add_anchor(&mut self, master: &str, anchor: AnchorRevocations) {
        self.anchors.insert(master.to_string(), anchor);
    }

    fn anchor_is_fresh(&self, anchor: &AnchorRevocations) -> bool {
        self.now_secs.saturating_sub(anchor.signed_at_secs) <= ANCHOR_FRESH_SECS
    }
}

impl RevocationSource for RevocationSet {
    fn check_key(&self, master: &str, key: &str) -> KeyCheck {
        let Some(anchor) = self.anchors.get(master) else {
            return KeyCheck::Unknown;
        };
        let strictest = anchor
            .entries
            .iter()
            .filter(|entry| entry.key == key)
            .min_by_key(|entry| (reason_rank(entry.reason), entry.effective_from()));
        match strictest {
            Some(entry) => KeyCheck::Listed(entry.clone()),
            None if self.anchor_is_fresh(anchor) => KeyCheck::NotListed,
            None => KeyCheck::Unknown,
        }
    }

    fn check_did(&self, did: &str) -> RevocationCheck {
        if self.revoked_dids.contains(did) {
            RevocationCheck::Revoked
        } else {
            RevocationCheck::Unknown
        }
    }

    fn check_record(&self, record_id: &str) -> RevocationCheck {
        if self.revoked_records.contains(record_id) {
            RevocationCheck::Revoked
        } else {
            RevocationCheck::Unknown
        }
    }
}

fn reason_rank(reason: RevocationReason) -> u8 {
    match reason {
        RevocationReason::Compromised => 0,
        RevocationReason::Retired => 1,
    }
}

/// A record by another identity that names a record and carries a time.
///
/// The fields are private so a countersign can only come from a record that
/// verified on its own. That is also why the rule never chains.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Countersign {
    names_record_id: String,
    issuer: String,
    at_secs: u64,
    record_id: String,
}

impl Countersign {
    /// Builds a countersign from a record that verified on its own.
    ///
    /// `names_record_id` is the record id that the countersign's payload
    /// names; the caller reads it, because only the caller knows the
    /// payload's type. `None` when the record was itself saved by a
    /// countersign, or when its revocation status is not `Good`: a countersign
    /// is used only as evidence under attack, so it fails closed.
    pub fn from_verified(countersign: &VerifiedRecord, names_record_id: &str) -> Option<Self> {
        if countersign.countersigned_by.is_some() {
            return None;
        }
        if countersign.revocation_status != RevocationStatus::Good {
            return None;
        }
        Some(Self {
            names_record_id: names_record_id.to_string(),
            issuer: countersign.issuer.clone(),
            at_secs: countersign.issued_at_secs,
            record_id: countersign.record_id.clone(),
        })
    }

    /// Builds a countersign from a third party's time (a mailbox's `stored`
    /// receipt or a receiver's `delivered` receipt) inside a deposit proof the
    /// caller already checked.
    ///
    /// `witness` is the DID that signed that time, never the record's own
    /// master. Returns `None` when `witness_key_good` is false, failing closed
    /// like `from_verified`. Only `obligation`'s evidence verifier calls this
    /// after checking the record binding.
    pub fn from_deposit(
        names_record_id: &str,
        witness: &str,
        at_secs: u64,
        proof_id: &str,
        witness_key_good: bool,
    ) -> Option<Self> {
        if !witness_key_good {
            return None;
        }
        Some(Self {
            names_record_id: names_record_id.to_string(),
            issuer: witness.to_string(),
            at_secs,
            record_id: proof_id.to_string(),
        })
    }
}

/// Applies the master's entry for `signer` to the record.
pub(crate) fn check_signing_key(
    source: &dyn RevocationSource,
    countersigns: &[Countersign],
    issuer: &str,
    signer: &str,
    record_id: &str,
    issued_at_secs: u64,
) -> Result<(RevocationStatus, Option<String>), VerifyError> {
    match source.check_key(issuer, signer) {
        KeyCheck::NotListed => Ok((RevocationStatus::Good, None)),
        KeyCheck::Unknown => Ok((RevocationStatus::Unknown, None)),
        KeyCheck::Listed(entry) => match entry.reason {
            RevocationReason::Retired => {
                retired_rule(&entry, signer, issued_at_secs).map(|status| (status, None))
            }
            RevocationReason::Compromised => {
                compromised_rule(&entry, countersigns, issuer, signer, record_id)
            }
        },
    }
}

/// A retired key keeps the value of what it signed before it was retired.
fn retired_rule(
    entry: &RevokedKey,
    signer: &str,
    issued_at_secs: u64,
) -> Result<RevocationStatus, VerifyError> {
    let effective_from_secs = entry.effective_from();
    if issued_at_secs < effective_from_secs {
        Ok(RevocationStatus::Good)
    } else {
        Err(VerifyError::KeyRetired { key: signer.to_string(), effective_from_secs })
    }
}

/// A compromised key keeps the value of what it signed only when another
/// identity countersigned the record before the key may have been misused.
fn compromised_rule(
    entry: &RevokedKey,
    countersigns: &[Countersign],
    issuer: &str,
    signer: &str,
    record_id: &str,
) -> Result<(RevocationStatus, Option<String>), VerifyError> {
    let effective_from_secs = entry.effective_from();
    for countersign in countersigns {
        if countersign.names_record_id == record_id
            && countersign.issuer != issuer
            && countersign.at_secs < effective_from_secs
        {
            return Ok((RevocationStatus::Good, Some(countersign.record_id.clone())));
        }
    }
    Err(VerifyError::KeyCompromised { key: signer.to_string(), effective_from_secs })
}

#[cfg(test)]
mod tests;
