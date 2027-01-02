//! The EEP record, its derived id, and the checks one version proves alone.
//!
//! An EEP is a signed promise by its issuer to make an earnest effort to
//! accept it against the issuer's own offerings, at a face value. Every
//! version is signed by the issuer; a holder only stores copies and
//! acknowledges them. The id is derived from the issuer and the cause of
//! version 1, so a crash, a repeat or a restore can never make two EEPs for
//! one commitment.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use thiserror::Error;

pub mod chain;
pub mod double_spend;
pub mod evidence;
pub mod log;
pub mod requests;
pub mod resolve;
pub mod transfer;

pub use chain::check_chain_step;

use crate::{
    deal::{CommitmentKind, transition::EepOutcome},
    envelope::Response,
    money, person,
    record::{self, RECORD_EEP, RECORD_EEP_ACKNOWLEDGEMENT, RECORD_EEP_DECLINE, VerifiedRecord},
};

pub const EEP_VERSION: u32 = 1;
pub const EEP_ACKNOWLEDGEMENT_VERSION: u32 = 1;

/// The shortest life an agreement may name. It equals the longest time an
/// open mailbox holds a message, so an issuer may be offline that long and
/// still receive a demand made in time.
pub const MIN_EEP_LIFE_SECS: u64 = 7 * 24 * 60 * 60;
/// The longest life an agreement may name.
pub const MAX_EEP_LIFE_SECS: u64 = 5 * 365 * 24 * 60 * 60;
/// How far the host's signing time may fall from the guest's own read of
/// the clock and still leave a version inside its named life. The host signs
/// on its own clock, which is not the guest's clock, so an exact match is
/// not guaranteed and a small allowance is what keeps the holder's rule.
pub const MAX_ISSUE_CLOCK_GAP_SECS: u64 = 60;
/// How long an unconfirmed claim waits past the quote's expiry before
/// the counterparty issuer or the drive's safety net releases it.
pub const CLAIM_HOLD_AFTER_QUOTE_EXPIRY_SECS: u64 = 30 * 24 * 60 * 60;
/// Minimum life from signing for a closing or reinstated EEP version.
pub const RESOLVED_VERSION_MIN_LIFE_SECS: u64 = 30 * 24 * 60 * 60;

/// The largest face value, in minor units. A value outside `1..=this`
/// cannot be written.
pub const MAX_FACE_VALUE_MINOR: i64 = 1_000_000_000_000_000;

/// The message id of the standard earnest-effort sentence of an `eep` record
/// at version 1. The wording lives in the Hub's string catalog; a record of
/// another version has no sentence this build can show.
pub const EEP_SENTENCE_V1_ID: &str = "eep-sentence-v1";

/// The standard sentence of record version 1, word for word as the Hub's
/// English catalog holds it and as the value-exchange document writes it.
pub const EEP_SENTENCE_V1_TEXT: &str = "I will make an earnest effort to accept this promise \
                                        against what I offer when it is redeemed, at my listed \
                                        prices, as far as my circumstances then allow.";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EepStatus {
    Live,
    Closed,
}

impl EepStatus {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Live => "live",
            Self::Closed => "closed",
        }
    }
}

/// One entry of a `split` closing version: the part it made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SplitPartRef {
    pub eep_id: String,
    pub face_value_minor: i64,
    pub holder_did: String,
}

/// Why a version exists. Version 1 is `issued` or `split-part`; a later
/// version is `returned`, `reinstated` or `split`. `transferred` is reserved
/// for a later transfer feature and refused here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Cause {
    Issued { agreement: String, commitment_id: String },
    SplitPart { parent: String, parent_version: u32, part: u32, parts: u32 },
    Returned { agreement: String, commitment_id: String },
    Reinstated { agreement: String, commitment_id: String },
    Split { request: String, parts: Vec<SplitPartRef>, endorsement: Option<String> },
    Transferred { endorsement: String },
}

impl Cause {
    /// The `kind` string as the wire writes it.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Issued { .. } => "issued",
            Self::SplitPart { .. } => "split-part",
            Self::Returned { .. } => "returned",
            Self::Reinstated { .. } => "reinstated",
            Self::Split { .. } => "split",
            Self::Transferred { .. } => "transferred",
        }
    }

    fn agrees_with(&self, status: EepStatus) -> bool {
        match self {
            Self::Issued { .. }
            | Self::SplitPart { .. }
            | Self::Reinstated { .. }
            | Self::Transferred { .. } => status == EepStatus::Live,
            Self::Returned { .. } | Self::Split { .. } => status == EepStatus::Closed,
        }
    }
}

/// The signed payload of one EEP version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EepPayload {
    pub eep_id: String,
    pub version: u32,
    pub prior: Option<String>,
    pub status: EepStatus,
    pub issuer_did: String,
    pub holder_did: String,
    pub issuer_address: String,
    pub currency: String,
    pub face_value_minor: i64,
    pub expires_at_secs: u64,
    pub transferable: bool,
    pub home_exchange: Option<String>,
    pub cause: Cause,
}

/// The inputs an EEP id is derived from. `origin` says which cause's
/// identity the id names, so a split part can never collide with an issue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin<'a> {
    Issued { agreement: &'a str, commitment_id: &'a str },
    SplitPart { parent: &'a str, parent_version: u32, part: u32 },
}

/// The derived EEP id: a content digest over the issuer and the origin of
/// version 1. Known before version 1 exists, and stable across a repeat or a
/// restore.
pub fn eep_id(issuer_did: &str, origin: &Origin<'_>) -> Result<String, EepError> {
    let origin_value = match origin {
        Origin::Issued { agreement, commitment_id } => json!({
            "agreement": agreement,
            "commitment_id": commitment_id,
        }),
        Origin::SplitPart { parent, parent_version, part } => json!({
            "parent": parent,
            "parent_version": parent_version,
            "part": part,
        }),
    };
    record::content_digest("eep_", &json!({ "issuer_did": issuer_did, "origin": origin_value }))
        .map_err(|e| EepError::Malformed(e.to_string()))
}

/// Every refusal of an EEP record, each with the code a caller answers.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum EepError {
    #[error("record: {0}")]
    Malformed(String),
    #[error("cause kind is not supported by this build")]
    CauseNotSupported,
    #[error("version 1 must have no prior, and a later version must have one")]
    PriorLink,
    #[error("status '{status}' does not agree with cause '{kind}'")]
    StatusCause { status: &'static str, kind: &'static str },
    #[error("an issuer cannot hold its own EEP")]
    SelfHeld,
    #[error("issuer_did '{0}' does not equal the record issuer")]
    IssuerMismatch(String),
    #[error("currency '{0}' is not one this build knows")]
    UnknownCurrency(String),
    #[error("face value {0} is outside 1..={MAX_FACE_VALUE_MINOR}")]
    FaceValue(i64),
    #[error("the envelope expiry does not equal expires_at_secs")]
    EnvelopeExpiry,
    #[error("the record is not an `eep` record at this build's version")]
    NotAnEep,
    #[error("the eep_id is not the derived id for its cause")]
    DerivedId,
    #[error("split parts: {0}")]
    SplitParts(String),
    #[error("the id '{found}' is not the id derived for this agreement and commitment")]
    EepIdMismatch { found: String },
    #[error("the version is not version 1")]
    NotVersionOne,
    #[error("holder_did '{0}' is not the expected holder")]
    HolderMismatch(String),
    #[error("currency '{0}' is not the expected currency")]
    CurrencyMismatch(String),
    #[error("face value {found} is not the expected value")]
    FaceValueMismatch { found: i64 },
    #[error("transferable is not the expected value")]
    TransferableMismatch,
    #[error("the version is not a live version 1 issued for this commitment")]
    NotIssuedCause,
    #[error("the version is not a close or reinstatement of this commitment")]
    NotReturnCause,
    #[error("the life is outside the expected window")]
    LifeOutsideWindow,
    #[error("a later version changed transferable")]
    TransferableChanged,
    #[error("home_exchange is not the expected value")]
    HomeExchangeMismatch,
    #[error("a later version did not link to or continue its prior version")]
    ChainBroken,
    #[error("the prior version is not live")]
    PriorNotLive,
    #[error("the acknowledgement does not name the acknowledged record's facts")]
    AckMismatch,
    #[error("demand shape: {0}")]
    DemandShape(String),
    #[error("decline shape: {0}")]
    DeclineShape(String),
    #[error("split request shape: {0}")]
    SplitShape(String),
    #[error("holdings request shape: {0}")]
    HoldingsShape(String),
    #[error("endorsement shape: {0}")]
    EndorsementShape(String),
    #[error("reissue request shape: {0}")]
    ReissueRequestShape(String),
    #[error("refusal shape: {0}")]
    RefusalShape(String),
}

impl EepError {
    /// The short code a caller sees. Domain refusals travel as the message
    /// of a `-32602` response, so the code is the whole answer.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::CauseNotSupported => "cause-not-supported",
            Self::EepIdMismatch { .. }
            | Self::NotVersionOne
            | Self::HolderMismatch(_)
            | Self::CurrencyMismatch(_)
            | Self::FaceValueMismatch { .. }
            | Self::TransferableMismatch
            | Self::NotIssuedCause
            | Self::NotReturnCause
            | Self::LifeOutsideWindow
            | Self::TransferableChanged
            | Self::ChainBroken => "eep-terms-mismatch",
            Self::PriorNotLive => "eep-invalid",
            Self::HomeExchangeMismatch => "home-exchange-mismatch",
            Self::AckMismatch => "eep-invalid",
            Self::Malformed(_)
            | Self::PriorLink
            | Self::StatusCause { .. }
            | Self::SelfHeld
            | Self::IssuerMismatch(_)
            | Self::UnknownCurrency(_)
            | Self::FaceValue(_)
            | Self::EnvelopeExpiry
            | Self::NotAnEep
            | Self::DerivedId
            | Self::SplitParts(_)
            | Self::DemandShape(_)
            | Self::DeclineShape(_)
            | Self::SplitShape(_)
            | Self::HoldingsShape(_)
            | Self::EndorsementShape(_)
            | Self::ReissueRequestShape(_)
            | Self::RefusalShape(_) => "eep-invalid",
        }
    }

    /// This error as a `-32602` response, the form every Roym refusal takes.
    #[must_use]
    pub fn into_response(self) -> Response {
        Response::invalid_params(self.code())
    }
}

/// Parses a version's payload, refusing a cause kind this build does not
/// build before serde reports it as an unknown variant. That keeps
/// `transferred` (reserved for a later feature) a clear
/// `cause-not-supported` rather than a generic parse error.
pub fn parse_payload(value: &Value) -> Result<EepPayload, EepError> {
    let kind = value.get("cause").and_then(|cause| cause.get("kind")).and_then(Value::as_str);
    match kind {
        Some("issued" | "split-part" | "returned" | "reinstated" | "split" | "transferred") => {}
        _ => return Err(EepError::CauseNotSupported),
    }
    serde_json::from_value(value.clone()).map_err(|e| EepError::Malformed(e.to_string()))
}

/// Every field rule one version proves by itself: the version link, the
/// status that agrees with its cause, the two parties, the currency, the
/// face value, the envelope expiry and, for version 1, the derived id.
pub fn check_payload(payload: &EepPayload, env: &VerifiedRecord) -> Result<(), EepError> {
    if env.record_type != RECORD_EEP || env.version != EEP_VERSION {
        return Err(EepError::NotAnEep);
    }
    if payload.version == 0 {
        return Err(EepError::Malformed("version 0 does not exist".to_string()));
    }
    if (payload.version == 1) != payload.prior.is_none() {
        return Err(EepError::PriorLink);
    }
    if !payload.cause.agrees_with(payload.status) {
        return Err(EepError::StatusCause {
            status: payload.status.as_str(),
            kind: payload.cause.kind(),
        });
    }
    if payload.holder_did == payload.issuer_did {
        return Err(EepError::SelfHeld);
    }
    if payload.issuer_did != env.issuer {
        return Err(EepError::IssuerMismatch(env.issuer.clone()));
    }
    if money::currency_minor_exponent(&payload.currency).is_none() {
        return Err(EepError::UnknownCurrency(payload.currency.clone()));
    }
    if !(1..=MAX_FACE_VALUE_MINOR).contains(&payload.face_value_minor) {
        return Err(EepError::FaceValue(payload.face_value_minor));
    }
    if env.expires_at_secs != Some(payload.expires_at_secs) {
        return Err(EepError::EnvelopeExpiry);
    }
    check_derived_id(payload)?;
    check_split_parts(payload)
}

fn check_derived_id(payload: &EepPayload) -> Result<(), EepError> {
    let expected = match &payload.cause {
        Cause::Issued { agreement, commitment_id } => {
            eep_id(&payload.issuer_did, &Origin::Issued { agreement, commitment_id })?
        }
        Cause::SplitPart { parent, parent_version, part, .. } => eep_id(
            &payload.issuer_did,
            &Origin::SplitPart { parent, parent_version: *parent_version, part: *part },
        )?,
        // A later version repeats the id of the EEP it continues; its origin
        // was fixed by version 1 and is not re-derived here.
        Cause::Returned { .. }
        | Cause::Reinstated { .. }
        | Cause::Split { .. }
        | Cause::Transferred { .. } => {
            return Ok(());
        }
    };
    if payload.eep_id != expected {
        return Err(EepError::DerivedId);
    }
    Ok(())
}

fn check_split_parts(payload: &EepPayload) -> Result<(), EepError> {
    let Cause::Split { parts, endorsement, .. } = &payload.cause else {
        return Ok(());
    };
    if !(2..=16).contains(&parts.len()) {
        return Err(EepError::SplitParts(format!("{} parts; a split has 2 to 16", parts.len())));
    }
    if endorsement.is_some() && parts.len() != 2 {
        return Err(EepError::SplitParts("a partial transfer has exactly two parts".to_string()));
    }
    let mut sum: i64 = 0;
    for (idx, part) in parts.iter().enumerate() {
        if part.face_value_minor < 1 {
            return Err(EepError::SplitParts("a part is smaller than 1".to_string()));
        }
        if endorsement.is_some() {
            if !person::is_did_key(&part.holder_did) {
                return Err(EepError::SplitParts("a part names an invalid holder".to_string()));
            }
            if idx == 0 && part.holder_did == payload.holder_did {
                return Err(EepError::SplitParts(
                    "the first part must name another holder".to_string(),
                ));
            }
            if idx == 1 && part.holder_did != payload.holder_did {
                return Err(EepError::SplitParts(
                    "the second part must name the closing holder".to_string(),
                ));
            }
        } else if part.holder_did != payload.holder_did {
            return Err(EepError::SplitParts(
                "a part names another holder than the closing version".to_string(),
            ));
        }
        sum = sum.saturating_add(part.face_value_minor);
    }
    if sum != payload.face_value_minor {
        return Err(EepError::SplitParts(format!(
            "the parts add up to {sum}, not {}",
            payload.face_value_minor
        )));
    }
    Ok(())
}

/// What an `eep-issue` commitment asks version 1 to be. The issuer signs a
/// version and the holder checks it against these facts before the
/// commitment may move.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssueFacts {
    pub agreement: String,
    pub commitment_id: String,
    pub issuer_did: String,
    pub holder_did: String,
    pub currency: String,
    pub face_value_minor: i64,
    pub expires_in_secs: u64,
    pub transferable: bool,
    pub home_exchange: Option<String>,
}

/// The one "matches" rule for version 1 of an issued EEP: derived id,
/// parties, status, currency, face value, transferable flag, and a life
/// inside the window the host's signing clock may move by.
pub fn check_issued_version(env: &VerifiedRecord, expect: &IssueFacts) -> Result<(), EepError> {
    let payload = parse_payload(&env.payload)?;
    check_payload(&payload, env)?;
    if payload.version != 1 {
        return Err(EepError::NotVersionOne);
    }
    if payload.cause
        != (Cause::Issued {
            agreement: expect.agreement.clone(),
            commitment_id: expect.commitment_id.clone(),
        })
    {
        return Err(EepError::NotIssuedCause);
    }
    let expected_id = eep_id(
        &expect.issuer_did,
        &Origin::Issued { agreement: &expect.agreement, commitment_id: &expect.commitment_id },
    )?;
    if payload.eep_id != expected_id {
        return Err(EepError::EepIdMismatch { found: payload.eep_id.clone() });
    }
    if payload.issuer_did != expect.issuer_did {
        return Err(EepError::IssuerMismatch(expect.issuer_did.clone()));
    }
    if payload.holder_did != expect.holder_did {
        return Err(EepError::HolderMismatch(expect.holder_did.clone()));
    }
    if payload.status != EepStatus::Live {
        return Err(EepError::StatusCause { status: payload.status.as_str(), kind: "issued" });
    }
    if payload.currency != expect.currency {
        return Err(EepError::CurrencyMismatch(expect.currency.clone()));
    }
    if payload.face_value_minor != expect.face_value_minor {
        return Err(EepError::FaceValueMismatch { found: payload.face_value_minor });
    }
    if payload.transferable != expect.transferable {
        return Err(EepError::TransferableMismatch);
    }
    if payload.home_exchange != expect.home_exchange {
        return Err(EepError::HomeExchangeMismatch);
    }
    if !life_is_inside(env.issued_at_secs, payload.expires_at_secs, expect.expires_in_secs) {
        return Err(EepError::LifeOutsideWindow);
    }
    Ok(())
}

/// What a closing or reinstated version must name: the commitment it ends,
/// and the version it continues.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReturnFacts {
    pub agreement: String,
    pub commitment_id: String,
    pub eep_id: String,
    /// The record id of the version the commitment returns.
    pub prior: String,
    /// The returned version's number plus one.
    pub version: u32,
    /// The commitment's receiver, which signs the version.
    pub issuer_did: String,
    /// The commitment's giver.
    pub holder_did: String,
}

/// The one rule for version v+1 of a returned EEP: it extends the version the
/// commitment names, repeats the EEP's id, parties, currency and face value,
/// names this agreement and commitment with the close or reinstatement cause
/// its status agrees with, and answers the outcome.
///
/// It does not compare expiries: a close or a reinstatement may be signed
/// after the returned version's expiry.
pub fn check_return_version(
    env: &VerifiedRecord,
    expect: &ReturnFacts,
) -> Result<EepOutcome, EepError> {
    let payload = parse_payload(&env.payload)?;
    check_payload(&payload, env)?;
    if payload.version != expect.version || payload.prior.as_deref() != Some(expect.prior.as_str())
    {
        return Err(EepError::ChainBroken);
    }
    if payload.eep_id != expect.eep_id {
        return Err(EepError::EepIdMismatch { found: payload.eep_id.clone() });
    }
    if payload.issuer_did != expect.issuer_did {
        return Err(EepError::IssuerMismatch(expect.issuer_did.clone()));
    }
    if payload.holder_did != expect.holder_did {
        return Err(EepError::HolderMismatch(expect.holder_did.clone()));
    }
    let (agreement, commitment_id, outcome) = match &payload.cause {
        Cause::Returned { agreement, commitment_id } => {
            (agreement, commitment_id, EepOutcome::Closed)
        }
        Cause::Reinstated { agreement, commitment_id } => {
            (agreement, commitment_id, EepOutcome::Reinstated)
        }
        _ => return Err(EepError::NotReturnCause),
    };
    if agreement != &expect.agreement || commitment_id != &expect.commitment_id {
        return Err(EepError::NotReturnCause);
    }
    Ok(outcome)
}

/// What an `eep-issue` commitment promises. The life is counted from
/// version 1's signing time, not named as a date: a quote can live up to 90
/// days, so a date written here could already be past when the agreement
/// forms.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EepIssueTerms {
    pub face_value_minor: i64,
    pub expires_in_secs: u64,
    pub transferable: bool,
}

/// What an `eep-return` commitment names: the version it gives back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EepReturnTerms {
    pub eep_id: String,
    pub version: u32,
    pub eep_record: String,
    pub face_value_minor: i64,
}

/// The `eep` field of a commitment, in the shape its kind gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommitmentEep {
    Issue(EepIssueTerms),
    Return(EepReturnTerms),
    Transfer(crate::eep::transfer::EepTransferTerms),
}

/// Parses the `eep` field of a commitment of `kind`. The commitment's own
/// `kind` picks the shape, so the field carries the terms alone and no
/// second tag that could disagree with it.
pub fn parse_commitment_eep(kind: CommitmentKind, value: &Value) -> Result<CommitmentEep, String> {
    match kind {
        CommitmentKind::EepIssue => serde_json::from_value(value.clone())
            .map(CommitmentEep::Issue)
            .map_err(|e| format!("eep-issue terms: {e}")),
        CommitmentKind::EepReturn => serde_json::from_value(value.clone())
            .map(CommitmentEep::Return)
            .map_err(|e| format!("eep-return terms: {e}")),
        CommitmentKind::EepTransfer => serde_json::from_value(value.clone())
            .map(CommitmentEep::Transfer)
            .map_err(|e| format!("eep-transfer terms: {e}")),
        CommitmentKind::Fulfilment | CommitmentKind::Currency => {
            Err("this commitment kind carries no eep field".to_string())
        }
    }
}

/// The rules an `eep-issue` commitment must meet on every node: a face
/// value from 1 to 10^15 that equals its declared value, and a life from 7
/// days to 5 years.
pub fn check_issue_terms(terms: &EepIssueTerms, declared_value_minor: i64) -> Result<(), String> {
    check_terms_value(terms.face_value_minor, declared_value_minor)?;
    check_issue_life(terms)
}

/// The rules an `eep-issue` commitment shows when its declared value is
/// hidden: the face value range and the life. The equality with the
/// declared value is checked wherever both are shown.
pub fn check_issue_terms_shape(terms: &EepIssueTerms) -> Result<(), String> {
    check_terms_range(terms.face_value_minor)?;
    check_issue_life(terms)
}

fn check_issue_life(terms: &EepIssueTerms) -> Result<(), String> {
    if !(MIN_EEP_LIFE_SECS..=MAX_EEP_LIFE_SECS).contains(&terms.expires_in_secs) {
        return Err(format!(
            "life {} is outside {MIN_EEP_LIFE_SECS}..={MAX_EEP_LIFE_SECS}",
            terms.expires_in_secs
        ));
    }
    Ok(())
}

/// The rules an `eep-return` commitment must meet: the version it names has
/// a face value inside the range, and that value equals its declared value.
pub fn check_return_terms(terms: &EepReturnTerms, declared_value_minor: i64) -> Result<(), String> {
    check_terms_value(terms.face_value_minor, declared_value_minor)
}

/// The rules an `eep-transfer` commitment must meet: a face value inside the
/// range that equals its declared value, and well-formed version and refusal
/// references.
pub fn check_transfer_terms(
    terms: &transfer::EepTransferTerms,
    declared_value_minor: i64,
) -> Result<(), String> {
    check_terms_value(terms.face_value_minor, declared_value_minor)?;
    check_transfer_terms_shape(terms)
}

/// The range alone, for a transfer whose declared value is hidden.
pub fn check_transfer_terms_shape(terms: &transfer::EepTransferTerms) -> Result<(), String> {
    check_terms_range(terms.face_value_minor)?;
    if terms.eep_id.is_empty()
        || terms.version == 0
        || !terms.eep_record.starts_with("rec_")
        || terms.version_envelope.trim().is_empty()
        || !person::is_did_key(&terms.issuer_did)
    {
        return Err("eep-transfer terms have an invalid version or issuer".to_string());
    }
    if terms.refusals.len() > transfer::MAX_AFTER_REFUSALS
        || terms.refusals.iter().any(|r| r.trim().is_empty())
    {
        return Err("eep-transfer terms have too many or empty refusals".to_string());
    }
    Ok(())
}

/// The range alone, for a return whose declared value is hidden.
pub fn check_return_terms_shape(terms: &EepReturnTerms) -> Result<(), String> {
    check_terms_range(terms.face_value_minor)
}

fn check_terms_range(face_value_minor: i64) -> Result<(), String> {
    if !(1..=MAX_FACE_VALUE_MINOR).contains(&face_value_minor) {
        return Err(format!("face value {face_value_minor} is outside 1..={MAX_FACE_VALUE_MINOR}"));
    }
    Ok(())
}

fn check_terms_value(face_value_minor: i64, declared_value_minor: i64) -> Result<(), String> {
    check_terms_range(face_value_minor)?;
    if face_value_minor != declared_value_minor {
        return Err(format!(
            "face value {face_value_minor} does not equal the declared value \
             {declared_value_minor}"
        ));
    }
    Ok(())
}

/// The issuer writes `expires_at_secs` from its own clock, and the host
/// stamps the signing time from another. A life at most the allowance shorter
/// than the named life is accepted; a longer life is not.
#[must_use]
pub fn life_is_inside(issued_at_secs: u64, expires_at_secs: u64, life_secs: u64) -> bool {
    let actual = expires_at_secs.saturating_sub(issued_at_secs);
    let floor = life_secs.saturating_sub(MAX_ISSUE_CLOCK_GAP_SECS);
    actual >= floor && actual <= life_secs
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AcknowledgedType {
    Eep,
    EepDecline,
}

impl AcknowledgedType {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Eep => RECORD_EEP,
            Self::EepDecline => RECORD_EEP_DECLINE,
        }
    }
}

/// The signed payload of an `eep-acknowledgement`: the holder's countersign
/// of a version or a decline it received. The envelope names the
/// acknowledged record as its subject and the holder as its issuer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EepAcknowledgementPayload {
    pub acknowledges: String,
    pub record_type: AcknowledgedType,
    pub eep_id: String,
    pub version: u32,
    pub issuer_did: String,
    pub holder_did: String,
}

/// The acknowledgement must name the record it acknowledges, carry the
/// holder as its own issuer, and repeat that record's facts.
pub fn check_ack(env: &VerifiedRecord, acknowledged: &VerifiedRecord) -> Result<(), EepError> {
    if env.record_type != RECORD_EEP_ACKNOWLEDGEMENT || env.version != EEP_ACKNOWLEDGEMENT_VERSION {
        return Err(EepError::AckMismatch);
    }
    let payload: EepAcknowledgementPayload = serde_json::from_value(env.payload.clone())
        .map_err(|e| EepError::Malformed(e.to_string()))?;
    if env.subject != payload.acknowledges || payload.acknowledges != acknowledged.record_id {
        return Err(EepError::AckMismatch);
    }
    if env.issuer != payload.holder_did {
        return Err(EepError::AckMismatch);
    }
    if payload.record_type.as_str() != acknowledged.record_type {
        return Err(EepError::AckMismatch);
    }
    if acknowledged.issuer != payload.issuer_did {
        return Err(EepError::AckMismatch);
    }
    let facts: Value = acknowledged.payload.clone();
    if payload.record_type == AcknowledgedType::Eep
        && facts.get("issuer_did").and_then(Value::as_str) != Some(payload.issuer_did.as_str())
    {
        return Err(EepError::AckMismatch);
    }
    if facts.get("eep_id").and_then(Value::as_str) != Some(payload.eep_id.as_str())
        || facts.get("version").and_then(Value::as_u64) != Some(u64::from(payload.version))
        || facts.get("holder_did").and_then(Value::as_str) != Some(payload.holder_did.as_str())
    {
        return Err(EepError::AckMismatch);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
