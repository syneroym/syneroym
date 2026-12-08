use serde_json::Value;
use syneroym_identity::{delegation::DelegationCertificate, substrate};

use crate::{
    envelope::{ENVELOPE_VERSION, Envelope, RecordDraft},
    revocation::{
        Countersign, EmptyRevocations, RevocationCheck, RevocationSource, check_signing_key,
    },
};

pub const DEFAULT_ACCEPTED_SCOPES: &[&str] = &[crate::SCOPE_RECORD_SIGNING];

pub struct VerifyOptions<'a> {
    pub now_secs: u64,
    pub expected_issuer: Option<&'a str>,
    pub accepted_scopes: &'a [&'a str],
    pub revoked: &'a dyn RevocationSource,
    /// Records by other identities that may save a record signed with a
    /// compromised key. Empty unless a caller opts in.
    pub countersigns: &'a [Countersign],
    pub max_clock_skew_secs: u64,
    /// When true, an envelope past its own `expires-at-secs` still
    /// verifies. The signature, the issuer, the delegation window and
    /// the revocation check are unchanged -- only the expiry stops being
    /// fatal, and `VerifiedRecord.expires_at_secs` (already present) is
    /// how the caller sees that it passed. For a reader that must show
    /// what a lapsed offer said, rather than decide whether to act on it.
    pub allow_expired: bool,
}

impl<'a> std::fmt::Debug for VerifyOptions<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VerifyOptions")
            .field("now_secs", &self.now_secs)
            .field("expected_issuer", &self.expected_issuer)
            .field("accepted_scopes", &self.accepted_scopes)
            .field("max_clock_skew_secs", &self.max_clock_skew_secs)
            .field("allow_expired", &self.allow_expired)
            .finish_non_exhaustive()
    }
}

const EMPTY_REVOCATIONS: EmptyRevocations = EmptyRevocations;

impl<'a> VerifyOptions<'a> {
    pub fn new(now_secs: u64) -> VerifyOptions<'static> {
        VerifyOptions {
            now_secs,
            expected_issuer: None,
            accepted_scopes: DEFAULT_ACCEPTED_SCOPES,
            revoked: &EMPTY_REVOCATIONS,
            countersigns: &[],
            max_clock_skew_secs: 300,
            allow_expired: false,
        }
    }

    pub fn expecting(mut self, issuer: &'a str) -> Self {
        self.expected_issuer = Some(issuer);
        self
    }

    pub fn with_revocations(mut self, src: &'a dyn RevocationSource) -> Self {
        self.revoked = src;
        self
    }

    #[must_use]
    pub fn with_countersigns(mut self, countersigns: &'a [Countersign]) -> Self {
        self.countersigns = countersigns;
        self
    }

    /// Off in `new()`. A caller opts in, so no existing verifier changes
    /// behaviour.
    #[must_use]
    pub fn allowing_expired(mut self) -> Self {
        self.allow_expired = true;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RevocationStatus {
    Good,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedRecord {
    pub record_id: String,
    pub issuer: String,
    pub signer_did: String,
    pub record_type: String,
    pub version: u32,
    pub subject: String,
    pub payload: Value,
    pub issued_at_secs: u64,
    pub expires_at_secs: Option<u64>,
    pub supersedes: Option<String>,
    pub revocation_status: RevocationStatus,
    /// The record id of the countersign that saved this record after its
    /// signing key was revoked as compromised.
    pub countersigned_by: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum VerifyError {
    #[error("malformed record: {0}")]
    Malformed(String),
    #[error("envelope version {0} is not understood by this build")]
    UnknownEnvelopeVersion(u32),
    #[error("issuer mismatch: expected '{expected}', got '{actual}'")]
    IssuerMismatch { expected: String, actual: String },
    #[error("record expired at {expires_at_secs} (now {now_secs})")]
    Expired { now_secs: u64, expires_at_secs: u64 },
    #[error("record is dated {issued_at_secs}, in the future (now {now_secs})")]
    IssuedInFuture { now_secs: u64, issued_at_secs: u64 },
    #[error("delegation is invalid: {0}")]
    BadDelegation(String),
    #[error("signature is invalid: {0}")]
    BadSignature(String),
    #[error("signing key '{0}' is revoked")]
    RevokedKey(String),
    #[error("signing key '{key}' was retired from {effective_from_secs}")]
    KeyRetired { key: String, effective_from_secs: u64 },
    #[error(
        "signing key '{key}' was revoked as compromised from {effective_from_secs}, and no \
         countersign dated before that was given"
    )]
    KeyCompromised { key: String, effective_from_secs: u64 },
    #[error("record '{0}' is revoked")]
    RevokedRecord(String),
}

pub fn verify(e: &Envelope, o: &VerifyOptions<'_>) -> Result<VerifiedRecord, VerifyError> {
    if e.envelope_version != ENVELOPE_VERSION {
        return Err(VerifyError::UnknownEnvelopeVersion(e.envelope_version));
    }

    let draft = RecordDraft {
        version: e.version,
        record_type: e.record_type.clone(),
        subject: e.subject.clone(),
        payload: e.payload.clone(),
        expires_at_secs: None,
        supersedes: e.supersedes.clone(),
    };
    if let Err(d_err) = draft.validate(0) {
        return Err(VerifyError::Malformed(d_err.to_string()));
    }

    if let Some(want) = o.expected_issuer
        && want != e.issuer
    {
        return Err(VerifyError::IssuerMismatch {
            expected: want.to_string(),
            actual: e.issuer.clone(),
        });
    }

    if e.issued_at_secs > o.now_secs + o.max_clock_skew_secs {
        return Err(VerifyError::IssuedInFuture {
            now_secs: o.now_secs,
            issued_at_secs: e.issued_at_secs,
        });
    }

    if let Some(exp) = e.expires_at_secs
        && !o.allow_expired
        && o.now_secs >= exp
    {
        return Err(VerifyError::Expired { now_secs: o.now_secs, expires_at_secs: exp });
    }

    let signer_did = match &e.delegation {
        Some(json) => {
            let cert = DelegationCertificate::from_json(json)
                .map_err(|err| VerifyError::BadDelegation(err.to_string()))?;
            cert.verify_chain_at(&e.issuer, o.accepted_scopes, o.now_secs)
                .map_err(|err| VerifyError::BadDelegation(err.to_string()))?;
            if e.issued_at_secs < cert.issued_at_secs || e.issued_at_secs >= cert.expires_at_secs {
                return Err(VerifyError::BadDelegation(format!(
                    "record issued at {}, outside the certificate's own window [{}, {})",
                    e.issued_at_secs, cert.issued_at_secs, cert.expires_at_secs
                )));
            }
            cert.temporary_did
        }
        None => e.issuer.clone(),
    };

    let signer_check = o.revoked.check_did(&signer_did);
    if signer_check == RevocationCheck::Revoked {
        return Err(VerifyError::RevokedKey(signer_did));
    }

    let issuer_check = o.revoked.check_did(&e.issuer);
    if issuer_check == RevocationCheck::Revoked {
        return Err(VerifyError::RevokedKey(e.issuer.clone()));
    }

    let signing_bytes = e.signing_bytes().map_err(|err| VerifyError::Malformed(err.to_string()))?;
    let json_val: Value = serde_json::from_slice(&signing_bytes)
        .map_err(|err| VerifyError::Malformed(err.to_string()))?;
    substrate::verify_json_signature(&signer_did, &json_val, &e.signature)
        .map_err(|err| VerifyError::BadSignature(err.to_string()))?;

    let record_id = e.record_id().map_err(|err| VerifyError::Malformed(err.to_string()))?;
    let (revocation_status, countersigned_by) = check_signing_key(
        o.revoked,
        o.countersigns,
        &e.issuer,
        &signer_did,
        &record_id,
        e.issued_at_secs,
    )?;

    let record_check = o.revoked.check_record(&record_id);
    if record_check == RevocationCheck::Revoked {
        return Err(VerifyError::RevokedRecord(record_id));
    }

    Ok(VerifiedRecord {
        record_id,
        issuer: e.issuer.clone(),
        signer_did,
        record_type: e.record_type.clone(),
        version: e.version,
        subject: e.subject.clone(),
        payload: e.payload.clone(),
        issued_at_secs: e.issued_at_secs,
        expires_at_secs: e.expires_at_secs,
        supersedes: e.supersedes.clone(),
        revocation_status,
        countersigned_by,
    })
}

pub fn verify_json(json: &str, o: &VerifyOptions<'_>) -> Result<VerifiedRecord, VerifyError> {
    let e = Envelope::from_json(json).map_err(|err| VerifyError::Malformed(err.to_string()))?;
    verify(&e, o)
}

#[cfg(test)]
mod tests;
