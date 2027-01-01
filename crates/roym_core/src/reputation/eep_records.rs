//! The EEP records that a record about a deal may carry, and the ties that
//! each one must have to the deal.
//!
//! The signer of a version writes its cause, so the cause alone says nothing
//! about the other party. Every record here is compared with the two parties of
//! the deal.

use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::{
    deal::CommitmentKind,
    eep::{
        self, Cause, EepPayload,
        requests::{self, EepDeclinePayload, EepDemandPayload},
    },
    presentation::{CommitmentOutcome, PresentationView},
    record::{
        self, RECORD_EEP, RECORD_EEP_DECLINE, RECORD_EEP_DEMAND, VerifiedRecord, VerifyOptions,
    },
    reputation::{error::CheckError, not_received},
};

/// A demand that the deal's records support.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CheckedDemand {
    pub record_id: String,
    pub holder_did: String,
    pub payload: EepDemandPayload,
}

/// A decline that answers one of the demands.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CheckedDecline {
    pub issuer_did: String,
    pub payload: EepDeclinePayload,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CheckedEeps {
    pub versions: Vec<EepPayload>,
    pub demands: Vec<CheckedDemand>,
    pub declines: Vec<CheckedDecline>,
}

/// Verifies every record and ties it to the deal of `view`. The order of the
/// list does not matter.
pub fn check_eep_records(
    records: &[String],
    view: &PresentationView,
    now: u64,
) -> Result<CheckedEeps, CheckError> {
    let mut checked = CheckedEeps::default();
    let (mut demands, mut declines) = (Vec::new(), Vec::new());
    for raw in records {
        let verified = verify(raw, now)?;
        match verified.record_type.as_str() {
            RECORD_EEP => checked.versions.push(version(&verified, view)?),
            RECORD_EEP_DEMAND => demands.push(verified),
            RECORD_EEP_DECLINE => declines.push(verified),
            _ => return Err(CheckError::EepRecordUnrelated),
        }
    }
    for verified in demands {
        let demand = demand(&verified, &checked.versions)?;
        checked.demands.push(demand);
    }
    for verified in declines {
        let decline = decline(&verified, &checked.demands)?;
        checked.declines.push(decline);
    }
    Ok(checked)
}

fn verify(raw: &str, now: u64) -> Result<VerifiedRecord, CheckError> {
    let options = VerifyOptions::new(now).allowing_expired();
    record::verify_json(raw, &options).map_err(|e| CheckError::RecordRefused(e.to_string()))
}

fn payload_of<P: DeserializeOwned>(verified: &VerifiedRecord) -> Result<P, CheckError> {
    serde_json::from_value(verified.payload.clone())
        .map_err(|e| CheckError::RecordRefused(format!("payload: {e}")))
}

/// A version issued, returned or reinstated by a commitment of this deal, with
/// the two parties in the roles of that commitment.
fn version(verified: &VerifiedRecord, view: &PresentationView) -> Result<EepPayload, CheckError> {
    let refused = |e: eep::EepError| CheckError::RecordRefused(e.to_string());
    let payload = eep::parse_payload(&verified.payload).map_err(refused)?;
    eep::check_payload(&payload, verified).map_err(refused)?;
    let commitment = named_commitment(&payload, view).ok_or(CheckError::EepRecordUnrelated)?;
    let giver = not_received::giver_did(view, commitment);
    let receiver = other_party(view, giver);
    let related = match &payload.cause {
        Cause::Issued { .. } => {
            commitment.kind == CommitmentKind::EepIssue
                && payload.issuer_did == giver
                && payload.holder_did == receiver
        }
        Cause::Returned { .. } | Cause::Reinstated { .. } => {
            commitment.kind == CommitmentKind::EepReturn
                && payload.holder_did == giver
                && payload.issuer_did == receiver
        }
        Cause::SplitPart { .. } | Cause::Split { .. } | Cause::Transferred { .. } => false,
    };
    if !related {
        return Err(CheckError::EepRecordUnrelated);
    }
    Ok(payload)
}

/// The commitment that the cause of `payload` names, when it belongs to the
/// agreement of `view`.
pub(super) fn named_commitment<'a>(
    payload: &EepPayload,
    view: &'a PresentationView,
) -> Option<&'a CommitmentOutcome> {
    view.commitments
        .iter()
        .find(|c| not_received::names(&payload.cause, &view.deal.agreement, &c.id))
}

fn other_party<'a>(view: &'a PresentationView, did: &str) -> &'a str {
    if did == view.deal.quote_author_did {
        &view.deal.counterparty_did
    } else {
        &view.deal.quote_author_did
    }
}

/// A demand with no note, signed by the holder of a version in the list and
/// addressed to its issuer.
fn demand(verified: &VerifiedRecord, versions: &[EepPayload]) -> Result<CheckedDemand, CheckError> {
    let payload: EepDemandPayload = payload_of(verified)?;
    requests::check_demand(&payload, verified)
        .map_err(|e| CheckError::RecordRefused(e.to_string()))?;
    if payload.note.is_some() {
        return Err(CheckError::EepRecordHasText);
    }
    let related = versions.iter().any(|v| {
        v.eep_id == payload.eep_id
            && v.holder_did == verified.issuer
            && v.issuer_did == payload.issuer_did
    });
    if !related {
        return Err(CheckError::EepRecordUnrelated);
    }
    Ok(CheckedDemand {
        record_id: verified.record_id.clone(),
        holder_did: verified.issuer.clone(),
        payload,
    })
}

/// A decline with no reason, signed by the issuer that the demand names.
fn decline(
    verified: &VerifiedRecord,
    demands: &[CheckedDemand],
) -> Result<CheckedDecline, CheckError> {
    let payload: EepDeclinePayload = payload_of(verified)?;
    requests::check_decline(&payload, verified)
        .map_err(|e| CheckError::RecordRefused(e.to_string()))?;
    if payload.reason.is_some() {
        return Err(CheckError::EepRecordHasText);
    }
    let related = demands.iter().any(|d| {
        d.record_id == payload.answers
            && d.payload.eep_id == payload.eep_id
            && d.payload.issuer_did == verified.issuer
            && d.holder_did == payload.holder_did
    });
    if !related {
        return Err(CheckError::EepRecordUnrelated);
    }
    Ok(CheckedDecline { issuer_did: verified.issuer.clone(), payload })
}
