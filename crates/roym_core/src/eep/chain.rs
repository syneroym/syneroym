//! The rule for a version that extends one this node already holds.

use super::{EepError, check_payload, parse_payload};
use crate::record::VerifiedRecord;

/// The rule for a version that extends one this node already holds: the
/// version link, the unchanged EEP id, issuer, holder, currency and face
/// value, and a `transferable` flag that never changes in this build.
pub fn check_chain_step(prior: &VerifiedRecord, next: &VerifiedRecord) -> Result<(), EepError> {
    let prior_payload = parse_payload(&prior.payload)?;
    let next_payload = parse_payload(&next.payload)?;
    if next_payload.version != prior_payload.version.saturating_add(1)
        || next_payload.prior.as_deref() != Some(prior.record_id.as_str())
    {
        return Err(EepError::ChainBroken);
    }
    if next_payload.eep_id != prior_payload.eep_id
        || next_payload.issuer_did != prior_payload.issuer_did
        || next_payload.holder_did != prior_payload.holder_did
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
    check_payload(&next_payload, next)
}
