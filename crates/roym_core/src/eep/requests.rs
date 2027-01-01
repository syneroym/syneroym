//! Redemption demands, declines, split requests, holdings requests, and
//! the pure rules around answering a demand.

use serde::{Deserialize, Serialize};

use crate::{
    deal::{CommitmentKind, LocalText},
    eep::{EepError, EepPayload},
    intent::{self, IntentPayload, PaymentModel, variants::MAX_VARIANT_ID_LEN},
    money, person,
    record::{
        RECORD_EEP_DECLINE, RECORD_EEP_DEMAND, RECORD_EEP_HOLDINGS_REQUEST,
        RECORD_EEP_SPLIT_REQUEST, VerifiedRecord,
    },
};

pub const EEP_DEMAND_VERSION: u32 = 1;
pub const EEP_DECLINE_VERSION: u32 = 1;
pub const EEP_SPLIT_REQUEST_VERSION: u32 = 1;
pub const EEP_HOLDINGS_REQUEST_VERSION: u32 = 1;

/// The redemption notice: how long the issuer has to answer a demand.
pub const REDEMPTION_NOTICE_SECS: u64 = 7 * 24 * 60 * 60;
/// A deposit proof's record counts only when the record was signed at most
/// this long before the stored time.
pub const EVIDENCE_MAX_AGE_SECS: u64 = 24 * 60 * 60;
pub const MAX_NOTE_BYTES: usize = 512;
pub const MAX_REASON_BYTES: usize = 512;
pub const MIN_SPLIT_PARTS: usize = 2;
pub const MAX_SPLIT_PARTS: usize = 16;
pub const MAX_LIVE_EEPS_PER_ISSUER: usize = 64;
pub const MAX_HOLDINGS_VERSIONS: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EepDemandPayload {
    pub eep_id: String,
    pub version: u32,
    pub eep_record: String,
    pub issuer_did: String,
    pub intent_id: String,
    pub intent_record: String,
    pub variant_id: Option<String>,
    pub note: Option<LocalText>,
    pub conversation_address: String,
    pub reply_to: String,
    pub answer_by_secs: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DeclineCode {
    VersionUnknown,
    VersionSuperseded,
    EepClosed,
    EepExpired,
    EepClaimed,
    DemandLate,
    OfferingWithdrawn,
    SplitLimit,
    NotHolder,
}

impl DeclineCode {
    /// The wire code string for this decline reason.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::VersionUnknown => "version-unknown",
            Self::VersionSuperseded => "version-superseded",
            Self::EepClosed => "eep-closed",
            Self::EepExpired => "eep-expired",
            Self::EepClaimed => "eep-claimed",
            Self::DemandLate => "demand-late",
            Self::OfferingWithdrawn => "offering-withdrawn",
            Self::SplitLimit => "split-limit",
            Self::NotHolder => "not-holder",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EepDeclinePayload {
    pub answers: String,
    pub eep_id: String,
    pub version: u32,
    pub holder_did: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<DeclineCode>,
    pub reason: Option<LocalText>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SplitPartRequest {
    pub face_value_minor: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EepSplitRequestPayload {
    pub eep_id: String,
    pub version: u32,
    pub eep_record: String,
    pub issuer_did: String,
    pub parts: Vec<SplitPartRequest>,
    pub reply_to: String,
}

/// One version the holder believes it holds, in a holdings request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HoldingsVersionRef {
    pub eep_id: String,
    pub version: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EepHoldingsRequestPayload {
    pub issuer_did: String,
    pub reply_to: String,
    #[serde(default)]
    pub versions: Vec<HoldingsVersionRef>,
}

/// Checks every field rule of an `eep-demand` record.
pub fn check_demand(payload: &EepDemandPayload, env: &VerifiedRecord) -> Result<(), EepError> {
    if env.record_type != RECORD_EEP_DEMAND || env.version != EEP_DEMAND_VERSION {
        return Err(EepError::DemandShape("not an eep-demand record at this version".to_string()));
    }
    if payload.version == 0 {
        return Err(EepError::DemandShape("version must be at least 1".to_string()));
    }
    if payload.eep_id.is_empty() || !payload.eep_record.starts_with("rec_") {
        return Err(EepError::DemandShape("invalid eep_id or eep_record".to_string()));
    }
    if !person::is_did_key(&payload.issuer_did) || payload.issuer_did == env.issuer {
        return Err(EepError::DemandShape("issuer_did must differ from the holder".to_string()));
    }
    if !intent::is_intent_id(&payload.intent_id) || !payload.intent_record.starts_with("rec_") {
        return Err(EepError::DemandShape("invalid intent_id or intent_record".to_string()));
    }
    if let Some(variant) = &payload.variant_id
        && !intent::valid_token(variant, MAX_VARIANT_ID_LEN)
    {
        return Err(EepError::DemandShape("invalid variant_id".to_string()));
    }
    if let Some(note) = &payload.note
        && note.validate("note", MAX_NOTE_BYTES).is_err()
    {
        return Err(EepError::DemandShape("invalid note".to_string()));
    }
    check_address(&payload.conversation_address, "conversation_address")
        .map_err(EepError::DemandShape)?;
    check_address(&payload.reply_to, "reply_to").map_err(EepError::DemandShape)?;
    let expected_by = env.issued_at_secs.saturating_add(REDEMPTION_NOTICE_SECS);
    if payload.answer_by_secs != expected_by {
        return Err(EepError::DemandShape(
            "answer_by_secs must equal issued_at_secs plus 7 days".to_string(),
        ));
    }
    if env.expires_at_secs != Some(payload.answer_by_secs) {
        return Err(EepError::DemandShape("envelope expiry must equal answer_by_secs".to_string()));
    }
    Ok(())
}

/// Checks every field rule of an `eep-decline` record.
pub fn check_decline(payload: &EepDeclinePayload, env: &VerifiedRecord) -> Result<(), EepError> {
    if env.record_type != RECORD_EEP_DECLINE || env.version != EEP_DECLINE_VERSION {
        return Err(EepError::DeclineShape(
            "not an eep-decline record at this version".to_string(),
        ));
    }
    if payload.version == 0 {
        return Err(EepError::DeclineShape("version must be at least 1".to_string()));
    }
    if payload.eep_id.is_empty() || !payload.answers.starts_with("rec_") {
        return Err(EepError::DeclineShape("invalid eep_id or answers".to_string()));
    }
    if !person::is_did_key(&payload.holder_did) || payload.holder_did == env.issuer {
        return Err(EepError::DeclineShape("holder_did must differ from the issuer".to_string()));
    }
    if payload.code.is_some() && payload.reason.is_some() {
        return Err(EepError::DeclineShape("a coded decline carries no reason".to_string()));
    }
    if let Some(reason) = &payload.reason
        && reason.validate("reason", MAX_REASON_BYTES).is_err()
    {
        return Err(EepError::DeclineShape("invalid reason".to_string()));
    }
    if env.expires_at_secs.is_some() {
        return Err(EepError::DeclineShape("a decline carries no envelope expiry".to_string()));
    }
    Ok(())
}

/// Checks every field rule of an `eep-split-request` record that does not need
/// the EEP version itself.
pub fn check_split_request(
    payload: &EepSplitRequestPayload,
    env: &VerifiedRecord,
) -> Result<(), EepError> {
    if env.record_type != RECORD_EEP_SPLIT_REQUEST || env.version != EEP_SPLIT_REQUEST_VERSION {
        return Err(EepError::SplitShape(
            "not an eep-split-request record at this version".to_string(),
        ));
    }
    if payload.version == 0 {
        return Err(EepError::SplitShape("version must be at least 1".to_string()));
    }
    if payload.eep_id.is_empty() || !payload.eep_record.starts_with("rec_") {
        return Err(EepError::SplitShape("invalid eep_id or eep_record".to_string()));
    }
    if !person::is_did_key(&payload.issuer_did) || payload.issuer_did == env.issuer {
        return Err(EepError::SplitShape("issuer_did must differ from the holder".to_string()));
    }
    check_split_parts_shape(&payload.parts)?;
    check_address(&payload.reply_to, "reply_to").map_err(EepError::SplitShape)?;
    Ok(())
}

fn check_split_parts_shape(parts: &[SplitPartRequest]) -> Result<i64, EepError> {
    if !(MIN_SPLIT_PARTS..=MAX_SPLIT_PARTS).contains(&parts.len()) {
        return Err(EepError::SplitShape("parts count must be between 2 and 16".to_string()));
    }
    let mut sum: i64 = 0;
    for part in parts {
        if part.face_value_minor < 1 {
            return Err(EepError::SplitShape("each part must be at least 1".to_string()));
        }
        sum = sum
            .checked_add(part.face_value_minor)
            .ok_or_else(|| EepError::SplitShape("split part values overflow".to_string()))?;
    }
    Ok(sum)
}

/// Checks an `eep-split-request` against the EEP version it splits: matching
/// target, 2 to 16 parts each at least 1 with `holder_did` null, and exact
/// face-value sum.
pub fn check_split_against(
    payload: &EepSplitRequestPayload,
    version: &EepPayload,
) -> Result<(), EepError> {
    if payload.eep_id != version.eep_id
        || payload.version != version.version
        || payload.issuer_did != version.issuer_did
    {
        return Err(EepError::SplitShape(
            "split request does not match the target version".to_string(),
        ));
    }
    let sum = check_split_parts_shape(&payload.parts)?;
    if sum != version.face_value_minor {
        return Err(EepError::SplitShape(format!(
            "the parts add up to {sum}, not {}",
            version.face_value_minor
        )));
    }
    Ok(())
}

/// Which split policy limit a valid split request exceeded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitLimitReason {
    /// The version's currency is unknown to this build.
    UnknownCurrency,
    /// The version's face value is below two major units of its currency.
    FaceValueBelowMinimum { min_minor: i64 },
    /// At least one requested part is below one major unit of its currency.
    PartBelowMinimum { min_minor: i64 },
    /// Splitting would leave the holder with more than 64 live EEPs of this
    /// issuer.
    TooManyLiveEeps { max_live: usize },
}

impl SplitLimitReason {
    /// Short stable name of the limit that failed.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::UnknownCurrency => "unknown-currency",
            Self::FaceValueBelowMinimum { .. } => "face-value-below-two-major-units",
            Self::PartBelowMinimum { .. } => "part-below-one-major-unit",
            Self::TooManyLiveEeps { .. } => "too-many-live-eeps-per-issuer",
        }
    }
}

/// Checks the split policy limits against the currency exponent and
/// `live_eeps_held` (which includes the EEP being split, since that version
/// closes and is replaced by `payload.parts.len()` live parts).
pub fn check_split_limits(
    payload: &EepSplitRequestPayload,
    version: &EepPayload,
    live_eeps_held: usize,
) -> Result<(), SplitLimitReason> {
    let Some(exponent) = money::currency_minor_exponent(&version.currency) else {
        return Err(SplitLimitReason::UnknownCurrency);
    };
    let one_major_minor = 10_i64.pow(exponent);
    let min_face_value_minor = one_major_minor.saturating_mul(2);
    if version.face_value_minor < min_face_value_minor {
        return Err(SplitLimitReason::FaceValueBelowMinimum { min_minor: min_face_value_minor });
    }
    if payload.parts.iter().any(|p| p.face_value_minor < one_major_minor) {
        return Err(SplitLimitReason::PartBelowMinimum { min_minor: one_major_minor });
    }
    let after_split = live_eeps_held.saturating_sub(1).saturating_add(payload.parts.len());
    if after_split > MAX_LIVE_EEPS_PER_ISSUER {
        return Err(SplitLimitReason::TooManyLiveEeps { max_live: MAX_LIVE_EEPS_PER_ISSUER });
    }
    Ok(())
}

/// Checks every field rule of an `eep-holdings-request` record.
pub fn check_holdings_request(
    payload: &EepHoldingsRequestPayload,
    env: &VerifiedRecord,
) -> Result<(), EepError> {
    if env.record_type != RECORD_EEP_HOLDINGS_REQUEST || env.version != EEP_HOLDINGS_REQUEST_VERSION
    {
        return Err(EepError::HoldingsShape(
            "not an eep-holdings-request record at this version".to_string(),
        ));
    }
    if !person::is_did_key(&payload.issuer_did) || payload.issuer_did == env.issuer {
        return Err(EepError::HoldingsShape("issuer_did must differ from the holder".to_string()));
    }
    check_address(&payload.reply_to, "reply_to").map_err(EepError::HoldingsShape)?;
    if payload.versions.len() > MAX_HOLDINGS_VERSIONS {
        return Err(EepError::HoldingsShape(format!("at most {MAX_HOLDINGS_VERSIONS} versions")));
    }
    for v in &payload.versions {
        if v.eep_id.is_empty() || v.version == 0 {
            return Err(EepError::HoldingsShape("invalid version entry".to_string()));
        }
    }
    Ok(())
}

fn check_address(addr: &str, field: &str) -> Result<(), String> {
    if addr.trim().is_empty() || addr.len() > person::MAX_ADDRESS_LEN {
        return Err(format!("{field} is empty or over {} bytes", person::MAX_ADDRESS_LEN));
    }
    Ok(())
}

/// Result of comparing a demand quote's fulfilment line against the offering
/// version the holder demanded against.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum PriceCheck {
    Above { listed_minor: i64, declared_minor: i64 },
    Within,
    NotChecked,
}

/// One issuer-given commitment summarized for the list-price check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IssuerGivenLine {
    pub kind: CommitmentKind,
    pub declared_value_minor: i64,
}

/// Compares a quote's fulfilment commitment against the fixed list price of the
/// demanded offering version (or variant). Any mismatch or non-fixed model
/// answers `NotChecked`.
#[must_use]
pub fn price_check(
    intent: &IntentPayload,
    variant_id: Option<&str>,
    demanded_intent_id: &str,
    quote_intent_id: Option<&str>,
    currency: &str,
    issuer_given: &[IssuerGivenLine],
) -> PriceCheck {
    if quote_intent_id != Some(demanded_intent_id) || intent.intent_id != demanded_intent_id {
        return PriceCheck::NotChecked;
    }
    let mut fulfilments =
        issuer_given.iter().filter(|line| line.kind == CommitmentKind::Fulfilment);
    let Some(fulfilment) = fulfilments.next() else {
        return PriceCheck::NotChecked;
    };
    if fulfilments.next().is_some() {
        return PriceCheck::NotChecked;
    }
    let Some(price) = &intent.price else {
        return PriceCheck::NotChecked;
    };
    if price.model != PaymentModel::Fixed || price.currency != currency {
        return PriceCheck::NotChecked;
    }
    let listed_minor = match variant_id {
        Some(vid) => {
            let Some(variant) = intent.variants.iter().find(|v| v.variant_id == vid) else {
                return PriceCheck::NotChecked;
            };
            variant.amount_minor
        }
        None => {
            if !intent.variants.is_empty() {
                return PriceCheck::NotChecked;
            }
            let Some(amount) = price.amount_minor else {
                return PriceCheck::NotChecked;
            };
            amount
        }
    };
    if fulfilment.declared_value_minor > listed_minor {
        PriceCheck::Above { listed_minor, declared_minor: fulfilment.declared_value_minor }
    } else {
        PriceCheck::Within
    }
}

/// Evidence level for a demand that reached `answer_by_secs` with no answer,
/// ordered from strongest to weakest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NoAnswerLevel {
    ReceivedNotAnswered,
    StoredServiceError,
    StoredNeverCollected,
    ReceivedNoProof,
    CouldNotReach,
    NoProof,
}

impl NoAnswerLevel {
    /// The wire word for this level.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ReceivedNotAnswered => "received-not-answered",
            Self::StoredServiceError => "stored-service-error",
            Self::StoredNeverCollected => "stored-never-collected",
            Self::ReceivedNoProof => "received-no-proof",
            Self::CouldNotReach => "could-not-reach",
            Self::NoProof => "no-proof",
        }
    }
}

/// Facts gathered from a holder demand's send state and kept deposit proofs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DemandEvidence {
    pub delivered_receipt: bool,
    pub call_failed: bool,
    pub stored_proof: bool,
    pub direct_delivered: bool,
    pub never_through: bool,
}

/// Derives the "no answer" evidence level, taking the highest-ranked match.
#[must_use]
pub fn no_answer_level(e: &DemandEvidence) -> NoAnswerLevel {
    if e.delivered_receipt {
        NoAnswerLevel::ReceivedNotAnswered
    } else if e.stored_proof && e.call_failed {
        NoAnswerLevel::StoredServiceError
    } else if e.direct_delivered {
        NoAnswerLevel::ReceivedNoProof
    } else if e.stored_proof {
        NoAnswerLevel::StoredNeverCollected
    } else if e.never_through {
        NoAnswerLevel::CouldNotReach
    } else {
        NoAnswerLevel::NoProof
    }
}

/// Derives the holder's current view state of a demand at `now_secs`.
#[must_use]
pub fn holder_demand_state<'a>(
    send_state: &'a str,
    answer_kind: Option<&str>,
    answered_at_secs: Option<u64>,
    answer_by_secs: u64,
    now_secs: u64,
) -> &'a str {
    if let (Some(kind), Some(at_secs)) = (answer_kind, answered_at_secs) {
        if at_secs <= answer_by_secs {
            return match kind {
                "quote" => "quoted",
                "decline" => "declined",
                _ => "answered-late",
            };
        }
        return "answered-late";
    }
    if send_state == "undeliverable" {
        return "undeliverable";
    }
    if now_secs >= answer_by_secs {
        return "unanswered";
    }
    send_state
}

/// Derives the issuer's current view state of a received demand at `now_secs`.
#[must_use]
pub fn issuer_demand_state(
    stored_state: &str,
    answered_at_secs: Option<u64>,
    answer_by_secs: u64,
    now_secs: u64,
) -> &str {
    if matches!(stored_state, "quoted" | "declined") {
        if answered_at_secs.is_some_and(|at| at > answer_by_secs) {
            return "answered-late";
        }
        return stored_state;
    }
    if now_secs >= answer_by_secs {
        return "unanswered";
    }
    stored_state
}

#[cfg(test)]
mod tests;
