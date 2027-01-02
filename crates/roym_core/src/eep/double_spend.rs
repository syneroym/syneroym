//! The double-spend proof: two endorsements of one version by one holder
//! that were both in force, or one that the issuer answered.

use thiserror::Error;

use crate::{
    eep::{
        Cause, parse_payload,
        transfer::{
            ENDORSEMENT_GRACE_SECS, EepEndorsementPayload, EepReissueRefusalPayload, RefusalReason,
            UsedBy, refusal_answers, version_matches_endorsement,
        },
    },
    record::{RECORD_EEP, RECORD_EEP_ENDORSEMENT, RECORD_EEP_REISSUE_REFUSAL, VerifiedRecord},
};

#[derive(Debug, Clone, Copy)]
pub struct Signed<'a> {
    pub envelope: &'a str,
    pub record: &'a VerifiedRecord,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DoubleSpendError {
    #[error("not endorsements")]
    NotEndorsements,
    #[error("the same record twice")]
    SameRecord,
    #[error("not one version by one holder")]
    NotOneVersion,
    #[error("a refusal named by an endorsement was not sent")]
    RefusalMissing,
    #[error("one endorsement was answered before the other")]
    AnsweredBefore,
    #[error("the two endorsements were never in force at one time")]
    NotAtOneTime,
}

impl DoubleSpendError {
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::NotEndorsements => "not-endorsements",
            Self::SameRecord => "same-record",
            Self::NotOneVersion => "not-one-version",
            Self::RefusalMissing => "refusal-missing",
            Self::AnsweredBefore => "answered-before",
            Self::NotAtOneTime => "not-at-one-time",
        }
    }
}

pub fn double_spend(
    a: &Signed<'_>,
    b: &Signed<'_>,
    refusals: &[Signed<'_>],
    used: Option<&Signed<'_>>,
) -> Result<(), DoubleSpendError> {
    let pa = endorsement(a)?;
    let pb = endorsement(b)?;
    if a.record.record_id == b.record.record_id {
        return Err(DoubleSpendError::SameRecord);
    }
    if pa.from_did != pb.from_did
        || pa.eep_id != pb.eep_id
        || pa.version != pb.version
        || pa.eep_record != pb.eep_record
    {
        return Err(DoubleSpendError::NotOneVersion);
    }
    check_named_refusals(&pa, b, refusals)?;
    check_named_refusals(&pb, a, refusals)?;
    if let Some(used) = used {
        return check_used(used, a, b);
    }
    let (first_end, second_signed) = if a.record.issued_at_secs <= b.record.issued_at_secs {
        (pa.valid_until_secs, b.record.issued_at_secs)
    } else {
        (pb.valid_until_secs, a.record.issued_at_secs)
    };
    if second_signed < first_end.saturating_add(ENDORSEMENT_GRACE_SECS) {
        Ok(())
    } else {
        Err(DoubleSpendError::NotAtOneTime)
    }
}

fn endorsement(signed: &Signed<'_>) -> Result<EepEndorsementPayload, DoubleSpendError> {
    if signed.record.record_type != RECORD_EEP_ENDORSEMENT || signed.record.version != 1 {
        return Err(DoubleSpendError::NotEndorsements);
    }
    let payload: EepEndorsementPayload = serde_json::from_value(signed.record.payload.clone())
        .map_err(|_| DoubleSpendError::NotEndorsements)?;
    if signed.record.issuer != payload.from_did {
        return Err(DoubleSpendError::NotEndorsements);
    }
    Ok(payload)
}

fn check_named_refusals(
    endorsement_payload: &EepEndorsementPayload,
    other: &Signed<'_>,
    refusals: &[Signed<'_>],
) -> Result<(), DoubleSpendError> {
    for id in &endorsement_payload.after_refusals {
        let Some(found) = refusals.iter().find(|r| &r.record.record_id == id) else {
            return Err(DoubleSpendError::RefusalMissing);
        };
        if found.record.record_type != RECORD_EEP_REISSUE_REFUSAL {
            return Err(DoubleSpendError::RefusalMissing);
        }
        let payload: EepReissueRefusalPayload =
            serde_json::from_value(found.record.payload.clone())
                .map_err(|_| DoubleSpendError::RefusalMissing)?;
        if found.record.issuer != payload.issuer_did
            || payload.issuer_did != endorsement_payload.issuer_did
            || payload.holder_did != endorsement_payload.from_did
            || payload.eep_id != endorsement_payload.eep_id
            || payload.version != endorsement_payload.version
            || payload.eep_record != endorsement_payload.eep_record
            || payload.endorsement.is_none()
        {
            return Err(DoubleSpendError::RefusalMissing);
        }
        let one_endorsement_reason = match payload.reason {
            RefusalReason::EepExpired
            | RefusalReason::EndorsementEnded
            | RefusalReason::VersionUnknown => true,
            RefusalReason::EepClaimed => {
                matches!(payload.used_by, Some(UsedBy::Agreement { .. }))
            }
            RefusalReason::DoubleSpend | RefusalReason::EepNotTransferable => false,
        };
        if !one_endorsement_reason {
            return Err(DoubleSpendError::RefusalMissing);
        }
        if refusal_answers(&payload, &other.record.record_id) {
            return Err(DoubleSpendError::AnsweredBefore);
        }
    }
    Ok(())
}

fn check_used(used: &Signed<'_>, a: &Signed<'_>, b: &Signed<'_>) -> Result<(), DoubleSpendError> {
    if used.record.record_type != RECORD_EEP {
        return Err(DoubleSpendError::NotOneVersion);
    }
    let payload =
        parse_payload(&used.record.payload).map_err(|_| DoubleSpendError::NotEndorsements)?;
    if used.record.issuer != payload.issuer_did {
        return Err(DoubleSpendError::NotOneVersion);
    }
    let answered = match &payload.cause {
        Cause::Transferred { endorsement } => endorsement.as_str(),
        Cause::Split { endorsement: Some(endorsement), .. } => endorsement.as_str(),
        _ => return Err(DoubleSpendError::NotOneVersion),
    };
    let (endorsement_signed, endorsement_payload) = if answered == a.record.record_id {
        (a, endorsement(a)?)
    } else if answered == b.record.record_id {
        (b, endorsement(b)?)
    } else {
        return Err(DoubleSpendError::NotOneVersion);
    };
    if used.record.issuer != endorsement_payload.issuer_did
        || version_matches_endorsement(
            &payload,
            &endorsement_payload,
            &endorsement_signed.record.record_id,
        )
        .is_err()
    {
        return Err(DoubleSpendError::NotOneVersion);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
