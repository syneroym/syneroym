//! The checks of a final proof, and of the request that asks where the opinions
//! of a deal stand.

use super::{Named, check_tie, open_record, proved_view};
use crate::{
    presentation::PresentationView,
    record::{RECORD_FINAL_PROOF, RECORD_OPINION_STATE_REQUEST},
    reputation::{
        error::CheckError,
        proof::{self, ProofError},
        records::{
            FINAL_PROOF_VERSION, FinalProofPayload, OPINION_STATE_REQUEST_VERSION,
            OpinionStateRequestPayload, STATE_REQUEST_LIFE_SECS,
        },
    },
};

/// A final proof whose signature and form are checked.
#[derive(Debug, Clone)]
pub struct OpenedFinalProof {
    pub record_id: String,
    pub signer_did: String,
    pub issued_at_secs: u64,
    pub payload: FinalProofPayload,
}

pub fn open_final_proof(envelope: &str, now: u64) -> Result<OpenedFinalProof, CheckError> {
    let (verified, payload): (_, FinalProofPayload) =
        open_record(envelope, RECORD_FINAL_PROOF, FINAL_PROOF_VERSION, now)?;
    if verified.subject != verified.issuer {
        return Err(CheckError::RecordRefused(
            "the envelope subject is not the person who signs".to_string(),
        ));
    }
    Ok(OpenedFinalProof {
        record_id: verified.record_id,
        signer_did: verified.issuer,
        issued_at_secs: verified.issued_at_secs,
        payload,
    })
}

/// That a party of the deal shows its complete final report, to the exchange
/// of the deal. Returns the verified deal.
pub fn check_final_proof(
    opened: &OpenedFinalProof,
    exchange: &str,
    now: u64,
) -> Result<PresentationView, CheckError> {
    let payload = &opened.payload;
    let view = proved_view(&payload.presentation, now)?;
    let other = if opened.signer_did == view.deal.quote_author_did {
        &view.deal.counterparty_did
    } else {
        &view.deal.quote_author_did
    };
    let named = Named {
        agreement: &payload.agreement,
        exchange: Some(&payload.home_exchange),
        parties: [&opened.signer_did, other],
    };
    check_tie(&view, &named, Some(exchange))?;
    if !(view.settlement.is_empty() && view.failures.is_empty() && view.steps.is_empty()) {
        return Err(CheckError::RecordNotAllowed);
    }
    if proof::final_snapshot_at_secs(&view).is_none() {
        return Err(CheckError::Proof(ProofError::SnapshotIncomplete));
    }
    Ok(view)
}

/// A state request whose signature and form are checked.
#[derive(Debug, Clone)]
pub struct OpenedStateRequest {
    pub signer_did: String,
    pub payload: OpinionStateRequestPayload,
}

/// Opens a state request and checks that it asks this exchange, comes from
/// `caller`, and is fresh.
pub fn check_state_request(
    envelope: &str,
    exchange: &str,
    caller: &str,
    now: u64,
) -> Result<OpenedStateRequest, CheckError> {
    let (verified, payload): (_, OpinionStateRequestPayload) =
        open_record(envelope, RECORD_OPINION_STATE_REQUEST, OPINION_STATE_REQUEST_VERSION, now)?;
    let refused = |reason: &str| CheckError::RecordRefused(reason.to_string());
    if verified.subject != verified.issuer {
        return Err(refused("the envelope subject is not the person who asks"));
    }
    if payload.agreement_key.len() != 64
        || !payload.agreement_key.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    {
        return Err(refused("the agreement key is not a hex SHA-256"));
    }
    if payload.exchange != exchange {
        return Err(CheckError::NotHomeExchange);
    }
    if payload.caller != caller {
        return Err(refused("the request names another caller"));
    }
    // A time far ahead would keep the request good for long after its signing.
    if payload.issued_at_secs.abs_diff(now) > STATE_REQUEST_LIFE_SECS {
        return Err(CheckError::RequestExpired);
    }
    Ok(OpenedStateRequest { signer_did: verified.issuer, payload })
}
