//! The records that pass an EEP to another holder: the old holder's
//! endorsement, the new holder's reissue request and the issuer's refusal.

use serde::{Deserialize, Serialize};

use crate::{
    eep::{Cause, EepError, EepPayload, EepStatus, check_payload, parse_payload},
    money, person,
    record::{
        Envelope, RECORD_EEP_ENDORSEMENT, RECORD_EEP_REISSUE_REFUSAL, RECORD_EEP_REISSUE_REQUEST,
        VerifiedRecord,
    },
};

/// What the writer needs from its clock to judge an endorsement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransferTimes {
    pub agreed_at_secs: u64,
    pub track_end_secs: u64,
    pub overdue: bool,
    pub now: u64,
}

/// Whether an endorsement counts for a transfer commitment. The fields must
/// match the commitment, it must not have been signed before the agreement,
/// its end date must follow the rule with the usual clock allowance, and a
/// late endorsement does not count while the commitment is overdue.
#[must_use]
pub fn endorsement_counts(
    e: &crate::method::obligation::EndorsementView,
    terms: &EepTransferTerms,
    t: &TransferTimes,
) -> bool {
    let Ok(env) = Envelope::from_json(&e.envelope) else { return false };
    let Ok(p) = serde_json::from_value::<EepEndorsementPayload>(env.payload.clone()) else {
        return false;
    };
    let Ok(version_env) = Envelope::from_json(&terms.version_envelope) else { return false };
    let Ok(version) = parse_payload(&version_env.payload) else { return false };
    let expected_part =
        (terms.face_value_minor != version.face_value_minor).then_some(terms.face_value_minor);
    if p.eep_id != terms.eep_id
        || p.version != terms.version
        || p.eep_record != terms.eep_record
        || p.issuer_did != terms.issuer_did
        || p.part_minor != expected_part
        || p.agreement.is_empty()
        || p.valid_until_secs != e.valid_until_secs
        || e.record_id != env.record_id().unwrap_or_default()
    {
        return false;
    }
    let mut quoted = terms.refusals.clone();
    quoted.sort();
    let mut named = p.after_refusals.clone();
    named.sort();
    if quoted != named || e.after_refusals != p.after_refusals {
        return false;
    }
    if e.issued_at_secs < t.agreed_at_secs {
        return false;
    }
    let Some(expected_end) = endorsement_end(e.issued_at_secs, t.track_end_secs) else {
        return false;
    };
    let difference = e.valid_until_secs.abs_diff(expected_end);
    if difference > 60 {
        return false;
    }
    if t.overdue && e.valid_until_secs <= t.now.saturating_add(7 * 24 * 60 * 60) {
        return false;
    }
    true
}

pub const EEP_ENDORSEMENT_VERSION: u32 = 1;
pub const EEP_REISSUE_REQUEST_VERSION: u32 = 1;
pub const EEP_REISSUE_REFUSAL_VERSION: u32 = 1;
pub const MAX_ENDORSEMENT_LIFE_SECS: u64 = 30 * 24 * 60 * 60;
pub const ENDORSEMENT_GRACE_SECS: u64 = 24 * 60 * 60;
pub const LATE_REQUEST_WAIT_SECS: u64 = 7 * 24 * 60 * 60;
pub const MAX_AFTER_REFUSALS: usize = 8;

/// Why the issuer will not reissue. The first four are allowed reasons of
/// the value-exchange and agreements documents; the last two say only that
/// the answer is late or that the issuer's records are behind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RefusalReason {
    DoubleSpend,
    EepClaimed,
    EepExpired,
    EepNotTransferable,
    EndorsementEnded,
    VersionUnknown,
}

impl RefusalReason {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::DoubleSpend => "double-spend",
            Self::EepClaimed => "eep-claimed",
            Self::EepExpired => "eep-expired",
            Self::EepNotTransferable => "eep-not-transferable",
            Self::EndorsementEnded => "endorsement-ended",
            Self::VersionUnknown => "version-unknown",
        }
    }

    #[must_use]
    pub const fn is_allowed(self) -> bool {
        matches!(
            self,
            Self::DoubleSpend | Self::EepClaimed | Self::EepExpired | Self::EepNotTransferable
        )
    }
}

/// The `eep` field of an `eep-transfer` commitment: the version A holds,
/// what B gets, and the earlier refusals that A must name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EepTransferTerms {
    pub eep_id: String,
    pub version: u32,
    pub eep_record: String,
    pub issuer_did: String,
    pub face_value_minor: i64,
    pub version_envelope: String,
    #[serde(default)]
    pub refusals: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum UsedBy {
    Endorsement { envelope: String, refusals: Vec<String>, reissue: String },
    Agreement { agreement: String },
    NextVersion { version: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EepEndorsementPayload {
    pub eep_id: String,
    pub version: u32,
    pub eep_record: String,
    pub issuer_did: String,
    pub from_did: String,
    pub to_did: String,
    pub part_minor: Option<i64>,
    pub agreement: String,
    pub commitment_id: String,
    pub valid_until_secs: u64,
    pub after_refusals: Vec<String>,
    pub reply_to: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EepReissueRequestPayload {
    pub eep_id: String,
    pub version: u32,
    pub eep_record: String,
    pub endorsement: String,
    pub reply_to: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EepReissueRefusalPayload {
    pub eep_id: String,
    pub version: u32,
    pub eep_record: String,
    pub issuer_did: String,
    pub holder_did: String,
    pub endorsement: Option<String>,
    pub reason: RefusalReason,
    pub used_by: Option<UsedBy>,
}

/// Checks an endorsement against the version it names. The envelope's
/// expiry must be the EEP expiry or `valid_until_secs`, whichever is later.
pub fn check_endorsement(
    p: &EepEndorsementPayload,
    env: &VerifiedRecord,
    version: &VerifiedRecord,
) -> Result<(), EepError> {
    if env.record_type != RECORD_EEP_ENDORSEMENT || env.version != EEP_ENDORSEMENT_VERSION {
        return Err(EepError::EndorsementShape(
            "not an eep-endorsement record at this version".to_string(),
        ));
    }
    let ver = parse_payload(&version.payload)?;
    check_payload(&ver, version)?;
    if p.eep_id.is_empty() || !p.eep_record.starts_with("rec_") || p.version == 0 {
        return Err(EepError::EndorsementShape(
            "invalid eep_id, eep_record or version".to_string(),
        ));
    }
    if p.eep_id != ver.eep_id
        || p.version != ver.version
        || p.eep_record != version.record_id
        || p.issuer_did != ver.issuer_did
    {
        return Err(EepError::EndorsementShape(
            "endorsement does not name this version".to_string(),
        ));
    }
    if !person::is_did_key(&p.from_did) || !person::is_did_key(&p.to_did) {
        return Err(EepError::EndorsementShape("from_did and to_did must be did:key".to_string()));
    }
    if ver.status != EepStatus::Live {
        return Err(EepError::EndorsementShape("the version is not live".to_string()));
    }
    if p.from_did != ver.holder_did || p.from_did != env.issuer {
        return Err(EepError::EndorsementShape(
            "from_did must be the version holder and the signer".to_string(),
        ));
    }
    if p.to_did == p.from_did || p.to_did == p.issuer_did {
        return Err(EepError::EndorsementShape(
            "to_did must differ from from_did and issuer_did".to_string(),
        ));
    }
    check_part(p.part_minor, &ver)?;
    if p.agreement.is_empty() || p.commitment_id.is_empty() {
        return Err(EepError::EndorsementShape(
            "agreement and commitment_id must not be empty".to_string(),
        ));
    }
    if p.after_refusals.len() > MAX_AFTER_REFUSALS {
        return Err(EepError::EndorsementShape("too many after_refusals".to_string()));
    }
    for refusal in &p.after_refusals {
        if !refusal.starts_with("rec_") {
            return Err(EepError::EndorsementShape("invalid refusal record id".to_string()));
        }
    }
    if p.valid_until_secs <= env.issued_at_secs
        || p.valid_until_secs > env.issued_at_secs.saturating_add(MAX_ENDORSEMENT_LIFE_SECS)
    {
        return Err(EepError::EndorsementShape(
            "valid_until_secs is outside the allowed life".to_string(),
        ));
    }
    check_address(&p.reply_to, "reply_to").map_err(EepError::EndorsementShape)?;
    let expected_expiry = ver.expires_at_secs.max(p.valid_until_secs);
    if env.expires_at_secs != Some(expected_expiry) {
        return Err(EepError::EndorsementShape(
            "envelope expiry must be the later of the EEP expiry and valid_until_secs".to_string(),
        ));
    }
    Ok(())
}

fn check_part(part_minor: Option<i64>, ver: &EepPayload) -> Result<(), EepError> {
    let Some(part) = part_minor else {
        return Ok(());
    };
    let Some(exponent) = money::currency_minor_exponent(&ver.currency) else {
        return Err(EepError::EndorsementShape("unknown currency".to_string()));
    };
    let one_major = 10_i64.pow(exponent);
    if part < one_major || ver.face_value_minor.saturating_sub(part) < one_major {
        return Err(EepError::EndorsementShape(
            "each part must be at least one major unit".to_string(),
        ));
    }
    Ok(())
}

/// Checks a reissue request against the endorsement it names. The signer
/// must be the endorsement's new holder or the old holder.
pub fn check_reissue_request(
    p: &EepReissueRequestPayload,
    env: &VerifiedRecord,
    endorsement: &VerifiedRecord,
) -> Result<(), EepError> {
    if env.record_type != RECORD_EEP_REISSUE_REQUEST || env.version != EEP_REISSUE_REQUEST_VERSION {
        return Err(EepError::ReissueRequestShape(
            "not an eep-reissue-request record at this version".to_string(),
        ));
    }
    if endorsement.record_type != RECORD_EEP_ENDORSEMENT
        || endorsement.version != EEP_ENDORSEMENT_VERSION
    {
        return Err(EepError::ReissueRequestShape("not an eep-endorsement".to_string()));
    }
    let end: EepEndorsementPayload = serde_json::from_value(endorsement.payload.clone())
        .map_err(|e| EepError::ReissueRequestShape(e.to_string()))?;
    if p.eep_id != end.eep_id
        || p.version != end.version
        || p.eep_record != end.eep_record
        || p.endorsement != endorsement.record_id
    {
        return Err(EepError::ReissueRequestShape(
            "request does not name this endorsement and version".to_string(),
        ));
    }
    if env.issuer != end.to_did && env.issuer != end.from_did {
        return Err(EepError::ReissueRequestShape(
            "request signer is neither the new nor the old holder".to_string(),
        ));
    }
    check_address(&p.reply_to, "reply_to").map_err(EepError::ReissueRequestShape)?;
    Ok(())
}

/// Checks that a new version is the one that answers `endorsement`.
pub fn version_matches_endorsement(
    p: &EepPayload,
    endorsement: &EepEndorsementPayload,
    endorsement_id: &str,
) -> Result<(), EepError> {
    if p.eep_id != endorsement.eep_id
        || p.version != endorsement.version.saturating_add(1)
        || p.prior.as_deref() != Some(endorsement.eep_record.as_str())
        || p.issuer_did != endorsement.issuer_did
    {
        return Err(EepError::EndorsementShape(
            "the new version does not link to the endorsement's version".to_string(),
        ));
    }
    match endorsement.part_minor {
        None => {
            if !matches!(
                &p.cause,
                Cause::Transferred { endorsement: id } if id == endorsement_id
            ) || p.holder_did != endorsement.to_did
            {
                return Err(EepError::EndorsementShape(
                    "the new version is not a whole transfer to the new holder".to_string(),
                ));
            }
        }
        Some(part) => {
            let Cause::Split { parts, endorsement: Some(id), .. } = &p.cause else {
                return Err(EepError::EndorsementShape(
                    "a partial transfer needs a split closing version".to_string(),
                ));
            };
            if id != endorsement_id
                || parts.len() != 2
                || p.holder_did != endorsement.from_did
                || parts[0].holder_did != endorsement.to_did
                || parts[0].face_value_minor != part
                || parts[1].holder_did != endorsement.from_did
                || parts[1].face_value_minor != p.face_value_minor.saturating_sub(part)
            {
                return Err(EepError::EndorsementShape(
                    "the closing version's parts do not match the endorsement".to_string(),
                ));
            }
        }
    }
    Ok(())
}

/// Checks the field rules of a refusal. Which reason needs which `used_by`
/// and which `endorsement` is fixed by the reason table.
pub fn check_refusal(p: &EepReissueRefusalPayload, env: &VerifiedRecord) -> Result<(), EepError> {
    if env.record_type != RECORD_EEP_REISSUE_REFUSAL || env.version != EEP_REISSUE_REFUSAL_VERSION {
        return Err(EepError::RefusalShape(
            "not an eep-reissue-refusal record at this version".to_string(),
        ));
    }
    if p.version == 0 || p.eep_id.is_empty() || !p.eep_record.starts_with("rec_") {
        return Err(EepError::RefusalShape("invalid eep_id, eep_record or version".to_string()));
    }
    if !person::is_did_key(&p.issuer_did)
        || !person::is_did_key(&p.holder_did)
        || p.issued_did_differs(&env.issuer)
    {
        return Err(EepError::RefusalShape("invalid issuer or holder".to_string()));
    }
    if let Some(id) = &p.endorsement
        && !id.starts_with("rec_")
    {
        return Err(EepError::RefusalShape("invalid endorsement record id".to_string()));
    }
    let version_refusal = p.endorsement.is_none();
    match p.reason {
        RefusalReason::DoubleSpend => {
            let Some(UsedBy::Endorsement { envelope, refusals, reissue }) = &p.used_by else {
                return Err(EepError::RefusalShape(
                    "double-spend is for the version and names the winner".to_string(),
                ));
            };
            if !version_refusal
                || envelope.is_empty()
                || reissue.is_empty()
                || refusals.iter().any(String::is_empty)
            {
                return Err(EepError::RefusalShape(
                    "double-spend is for the version and names the winner".to_string(),
                ));
            }
        }
        RefusalReason::EepNotTransferable => {
            if !version_refusal || p.used_by.is_some() {
                return Err(EepError::RefusalShape(
                    "eep-not-transferable is for the version with no used_by".to_string(),
                ));
            }
        }
        RefusalReason::EepClaimed => match &p.used_by {
            Some(UsedBy::NextVersion { .. }) if version_refusal => {}
            Some(UsedBy::Agreement { .. }) if !version_refusal => {}
            _ => {
                return Err(EepError::RefusalShape(
                    "eep-claimed needs a next version or an agreement".to_string(),
                ));
            }
        },
        RefusalReason::EepExpired
        | RefusalReason::EndorsementEnded
        | RefusalReason::VersionUnknown => {
            if version_refusal || p.used_by.is_some() {
                return Err(EepError::RefusalShape(
                    "this reason is for one endorsement with no used_by".to_string(),
                ));
            }
        }
    }
    Ok(())
}

impl EepReissueRefusalPayload {
    fn issued_did_differs(&self, env_issuer: &str) -> bool {
        self.issuer_did != env_issuer || self.holder_did == self.issuer_did
    }
}

/// Whether `refusal` is an answer to this endorsement. A refusal for the
/// version answers every endorsement except the one it used.
#[must_use]
pub fn refusal_answers(refusal: &EepReissueRefusalPayload, endorsement_id: &str) -> bool {
    match &refusal.endorsement {
        Some(id) => id == endorsement_id,
        None => match &refusal.used_by {
            Some(UsedBy::Endorsement { envelope, .. }) => {
                record_id_of(envelope).as_deref() != Some(endorsement_id)
            }
            _ => true,
        },
    }
}

fn record_id_of(envelope: &str) -> Option<String> {
    Envelope::from_json(envelope).ok()?.record_id().ok()
}

/// The one end date both parties compute: the earlier of 30 days after the
/// signing and 7 days before the track end. None when no time is left.
#[must_use]
pub fn endorsement_end(signed_at_secs: u64, track_end_secs: u64) -> Option<u64> {
    let life_end = signed_at_secs.saturating_add(MAX_ENDORSEMENT_LIFE_SECS);
    let track_cut = track_end_secs.saturating_sub(7 * 24 * 60 * 60);
    let end = life_end.min(track_cut);
    (end > signed_at_secs).then_some(end)
}

/// The expiry of the reissued version: the old expiry, or the old expiry
/// plus the days the request waited. A wait of one day or less that did not
/// outlive the EEP leaves the expiry unchanged.
#[must_use]
pub fn reissued_expiry(expires_at_secs: u64, arrived_at_secs: u64, signed_at_secs: u64) -> u64 {
    let waited = signed_at_secs.saturating_sub(arrived_at_secs).min(MAX_ENDORSEMENT_LIFE_SECS);
    if waited > 24 * 60 * 60 || signed_at_secs >= expires_at_secs {
        expires_at_secs.saturating_add(waited)
    } else {
        expires_at_secs
    }
}

fn check_address(addr: &str, field: &str) -> Result<(), String> {
    if addr.trim().is_empty() || addr.len() > person::MAX_ADDRESS_LEN {
        return Err(format!("{field} is empty or over {} bytes", person::MAX_ADDRESS_LEN));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
