//! The rule for a version that extends one this node already holds.

use super::{
    Cause, EepError, EepStatus, check_payload, parse_payload, transfer::MAX_ENDORSEMENT_LIFE_SECS,
};
use crate::record::VerifiedRecord;

/// The rule for a version that extends one this node already holds: the
/// version link, the unchanged EEP id, issuer, currency and face value,
/// `transferable` that only `made-transferable` may change, `home_exchange`
/// that never changes, and the holder and expiry each cause allows.
pub fn check_chain_step(prior: &VerifiedRecord, next: &VerifiedRecord) -> Result<(), EepError> {
    let prior_payload = parse_payload(&prior.payload)?;
    let next_payload = parse_payload(&next.payload)?;
    if next_payload.version != prior_payload.version.saturating_add(1)
        || next_payload.prior.as_deref() != Some(prior.record_id.as_str())
    {
        return Err(EepError::ChainBroken);
    }
    if !matches!(next_payload.cause, Cause::Reinstated { .. })
        && prior_payload.status != EepStatus::Live
    {
        return Err(EepError::PriorNotLive);
    }
    if next_payload.eep_id != prior_payload.eep_id
        || next_payload.issuer_did != prior_payload.issuer_did
    {
        return Err(EepError::ChainBroken);
    }
    if next_payload.currency != prior_payload.currency
        || next_payload.face_value_minor != prior_payload.face_value_minor
    {
        return Err(EepError::ChainBroken);
    }
    if next_payload.transferable != prior_payload.transferable {
        return Err(EepError::TransferableChanged);
    }
    if next_payload.home_exchange != prior_payload.home_exchange {
        return Err(EepError::ChainBroken);
    }
    match &next_payload.cause {
        Cause::Transferred { .. } => {
            if next_payload.holder_did == prior_payload.holder_did
                || next_payload.holder_did == next_payload.issuer_did
            {
                return Err(EepError::ChainBroken);
            }
            check_transfer_expiry(prior_payload.expires_at_secs, next_payload.expires_at_secs)?;
        }
        Cause::Split { endorsement: Some(_), .. } => {
            if next_payload.holder_did != prior_payload.holder_did {
                return Err(EepError::ChainBroken);
            }
            check_transfer_expiry(prior_payload.expires_at_secs, next_payload.expires_at_secs)?;
        }
        _ => {
            if next_payload.holder_did != prior_payload.holder_did {
                return Err(EepError::ChainBroken);
            }
        }
    }
    check_payload(&next_payload, next)
}

fn check_transfer_expiry(prior_secs: u64, next_secs: u64) -> Result<(), EepError> {
    if next_secs < prior_secs
        || next_secs > prior_secs.saturating_add(MAX_ENDORSEMENT_LIFE_SECS).saturating_add(60)
    {
        return Err(EepError::ChainBroken);
    }
    Ok(())
}
