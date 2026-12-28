//! Everything about a record of a deal that needs no store. The home exchange
//! runs these checks on a write, a reader runs them on a read, and the author's
//! node runs them before it signs.

use std::collections::HashSet;

use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::{
    presentation::{self, PresentationView},
    record::{self, RECORD_EVIDENCE, VerifiedRecord, VerifyOptions},
    reputation::{
        eep_records::{self, CheckedEeps},
        error::CheckError,
        not_received::{self, NotReceivedInput},
        proof::{self, ProofError},
        records::{EVIDENCE_VERSION, EvidencePayload, MAX_EEP_RECORDS, MAX_NOT_RECEIVED},
    },
};

mod closing;
mod response;

pub use closing::{
    ExpectedReceipt, OpenedWithdrawal, check_receipt, check_withdrawal, open_withdrawal,
};
pub use response::{
    OpenedResponse, check_newer_snapshot, check_response, check_response_records,
    check_response_with_eeps, open_response,
};

/// An evidence record whose signature and form are checked. What it says about
/// the deal is not.
#[derive(Debug, Clone)]
pub struct OpenedEvidence {
    pub record_id: String,
    pub publisher_did: String,
    pub supersedes: Option<String>,
    pub issued_at_secs: u64,
    pub payload: EvidencePayload,
}

/// Verifies the signature of one record of `record_type` at `version`. A record
/// that expires is refused, because it would stop verifying for later readers.
fn open_record<P: DeserializeOwned>(
    envelope: &str,
    record_type: &str,
    version: u32,
    now: u64,
) -> Result<(VerifiedRecord, P), CheckError> {
    let refused = |reason: String| CheckError::RecordRefused(reason);
    let verified = record::verify_json(envelope, &VerifyOptions::new(now))
        .map_err(|e| refused(e.to_string()))?;
    if verified.record_type != record_type || verified.version != version {
        return Err(refused(format!("not a {record_type} record this build understands")));
    }
    if verified.expires_at_secs.is_some() {
        return Err(refused(format!("a {record_type} record may not expire")));
    }
    let payload = serde_json::from_value(verified.payload.clone())
        .map_err(|e| refused(format!("payload: {e}")))?;
    Ok((verified, payload))
}

pub fn open_evidence(envelope: &str, now: u64) -> Result<OpenedEvidence, CheckError> {
    let (verified, payload): (_, EvidencePayload) =
        open_record(envelope, RECORD_EVIDENCE, EVIDENCE_VERSION, now)?;
    if verified.subject != payload.subject_did {
        return Err(CheckError::RecordRefused(
            "the envelope subject is not the subject of the record".to_string(),
        ));
    }
    Ok(OpenedEvidence {
        record_id: verified.record_id,
        publisher_did: verified.issuer,
        supersedes: verified.supersedes,
        issued_at_secs: verified.issued_at_secs,
        payload,
    })
}

/// What the record shows, for which exchange, and about whom. Returns the
/// verified deal.
pub fn check_deal(
    opened: &OpenedEvidence,
    exchange: &str,
    now: u64,
) -> Result<PresentationView, CheckError> {
    let payload = &opened.payload;
    if !payload.presentation.disclosures.is_empty() {
        return Err(CheckError::DisclosureNotAllowed);
    }
    let view = presentation::verify_presentation(&payload.presentation, now)?;
    proof::check_proof(&view)?;
    if opened.publisher_did == view.deal.quote_author_did && view.snapshot.is_none() {
        return Err(CheckError::SnapshotMissing);
    }
    if payload.agreement != view.deal.agreement {
        return Err(CheckError::RecordRefused(
            "the agreement is not the one that the records show".to_string(),
        ));
    }
    let home = view.terms.get("home_exchange").and_then(Value::as_str);
    if home != Some(exchange) || payload.home_exchange != exchange {
        return Err(CheckError::NotHomeExchange);
    }
    if !are_the_parties(&view, &opened.publisher_did, &payload.subject_did) {
        return Err(CheckError::NotAParty);
    }
    Ok(view)
}

/// Whether `a` and `b` are the two different parties of the deal.
fn are_the_parties(view: &PresentationView, a: &str, b: &str) -> bool {
    let (author, counterparty) = (&view.deal.quote_author_did, &view.deal.counterparty_did);
    (a == author && b == counterparty) || (a == counterparty && b == author)
}

/// What the record may hold, and what it may say was not received. Call it
/// after [`check_deal`], which gives `view`. `received_at` is the time the
/// home exchange received the record.
pub fn check_contents(
    opened: &OpenedEvidence,
    view: &PresentationView,
    received_at: u64,
    now: u64,
) -> Result<CheckedEeps, CheckError> {
    let payload = &opened.payload;
    if !view.steps.is_empty() {
        return Err(CheckError::RecordNotAllowed);
    }
    check_one_settlement_each(view)?;
    if payload.eep_records.len() > MAX_EEP_RECORDS || payload.not_received.len() > MAX_NOT_RECEIVED
    {
        return Err(CheckError::TooManyRecords);
    }
    let eeps = eep_records::check_eep_records(&payload.eep_records, view, now)?;

    let input = NotReceivedInput {
        view,
        eep_versions: &eeps.versions,
        publisher_did: &opened.publisher_did,
        received_at_secs: received_at,
    };
    let mut listed = HashSet::new();
    for id in &payload.not_received {
        if !listed.insert(id.as_str()) {
            return Err(CheckError::Proof(ProofError::NotReceivedInvalid));
        }
        not_received::check_not_received(&input, id)?;
    }
    Ok(eeps)
}

/// The verifier already refuses two failures of one commitment.
fn check_one_settlement_each(view: &PresentationView) -> Result<(), CheckError> {
    let mut settled = HashSet::new();
    if view.settlement.iter().all(|s| settled.insert(s.commitment_id.as_str())) {
        Ok(())
    } else {
        Err(CheckError::TooManyRecords)
    }
}
