//! The checks of a response. A response is checked against the two receipt
//! halves of its deal, and then against the record it answers.

use std::collections::HashSet;

use syneroym_signed_record::Envelope;

use super::{OpenedEvidence, open_record};
use crate::{
    deal::SettlementRole,
    presentation::{self, PRESENTATION_VERSION, Presentation, PresentationView, SettlementView},
    record::{RECORD_AGREEMENT_RECEIPT, RECORD_PAYMENT_REQUEST, RECORD_RESPONSE},
    reputation::{
        eep_records::{self, CheckedEeps},
        error::CheckError,
        not_received, proof,
        records::{
            MAX_EEP_RECORDS, MAX_REPUTATION_TEXT_BYTES, MAX_RESPONSE_RECORDS, RESPONSE_VERSION,
            ResponsePayload, Target,
        },
    },
};

/// A response whose signature and form are checked.
#[derive(Debug, Clone)]
pub struct OpenedResponse {
    pub record_id: String,
    /// The subject, who signs the response.
    pub signer_did: String,
    pub supersedes: Option<String>,
    pub issued_at_secs: u64,
    pub payload: ResponsePayload,
}

pub fn open_response(envelope: &str, now: u64) -> Result<OpenedResponse, CheckError> {
    let (verified, payload): (_, ResponsePayload) =
        open_record(envelope, RECORD_RESPONSE, RESPONSE_VERSION, now)?;
    // An answer to an opinion is words only: an opinion is a judgement, and it
    // is not a claim about a commitment that a record could prove.
    if payload.target == Target::Opinion
        && !(payload.records.is_empty() && payload.eep_records.is_empty())
    {
        return Err(CheckError::RecordNotAllowed);
    }
    if verified.subject != verified.issuer {
        return Err(CheckError::RecordRefused(
            "the envelope subject is not the person who answers".to_string(),
        ));
    }
    payload
        .text
        .validate("text", MAX_REPUTATION_TEXT_BYTES)
        .map_err(|e| CheckError::RecordRefused(e.to_string()))?;
    Ok(OpenedResponse {
        record_id: verified.record_id,
        signer_did: verified.issuer,
        supersedes: verified.supersedes,
        issued_at_secs: verified.issued_at_secs,
        payload,
    })
}

/// Everything about a response that needs only the two halves of the deal.
pub fn check_response_records(
    opened: &OpenedResponse,
    halves: &[String; 2],
    now: u64,
) -> Result<PresentationView, CheckError> {
    response_contents(opened, halves, now).map(|(view, _)| view)
}

/// [`check_response_records`], with the EEP records that it checked.
fn response_contents(
    opened: &OpenedResponse,
    halves: &[String; 2],
    now: u64,
) -> Result<(PresentationView, CheckedEeps), CheckError> {
    let payload = &opened.payload;
    if payload.records.len() > MAX_RESPONSE_RECORDS || payload.eep_records.len() > MAX_EEP_RECORDS {
        return Err(CheckError::TooManyRecords);
    }
    let presentation = Presentation {
        presentation_version: PRESENTATION_VERSION,
        records: halves.iter().chain(&payload.records).cloned().collect(),
        disclosures: Vec::new(),
    };
    let view = presentation::verify_presentation(&presentation, now)?;
    proof::check_proof(&view)?;
    if payload.agreement != view.deal.agreement {
        return Err(CheckError::RecordRefused(
            "the agreement is not the one that the records show".to_string(),
        ));
    }
    if !super::are_the_parties(&view, &opened.signer_did, &payload.author_did) {
        return Err(CheckError::NotAParty);
    }
    check_shown_records(&view, &opened.signer_did, &payload.author_did)?;
    let eeps = eep_records::check_eep_records(&payload.eep_records, &view, now)?;
    check_shown_eeps(&view, &eeps, &opened.signer_did)?;
    Ok((view, eeps))
}

/// The subject's own settlement records and the publisher's confirmations, and
/// no steps.
fn check_shown_records(
    view: &PresentationView,
    subject: &str,
    publisher: &str,
) -> Result<(), CheckError> {
    let allowed = |s: &SettlementView| {
        s.issuer == subject || (s.issuer == publisher && is_confirmation(view, s))
    };
    if view.steps.is_empty() && view.settlement.iter().all(allowed) {
        Ok(())
    } else {
        Err(CheckError::RecordNotAllowed)
    }
}

fn is_confirmation(view: &PresentationView, settlement: &SettlementView) -> bool {
    let is_request = view
        .records
        .iter()
        .any(|r| r.record_id == settlement.record_id && r.record_type == RECORD_PAYMENT_REQUEST);
    settlement.role == SettlementRole::Receiver && !is_request
}

/// EEP versions of the subject's commitments, and declines the subject signed,
/// each with the demand it answers. A demand alone would be an accusation that
/// the person it names did not sign.
fn check_shown_eeps(
    view: &PresentationView,
    eeps: &CheckedEeps,
    subject: &str,
) -> Result<(), CheckError> {
    for version in &eeps.versions {
        let commitment = eep_records::named_commitment(version, view);
        if commitment.is_none_or(|c| not_received::giver_did(view, c) != subject) {
            return Err(CheckError::RecordNotAllowed);
        }
    }
    if eeps.declines.iter().any(|d| d.issuer_did != subject) {
        return Err(CheckError::RecordNotAllowed);
    }
    let answered: HashSet<&str> =
        eeps.declines.iter().map(|d| d.payload.answers.as_str()).collect();
    if eeps.demands.iter().any(|d| !answered.contains(d.record_id.as_str())) {
        return Err(CheckError::RecordNotAllowed);
    }
    Ok(())
}

/// A response against the evidence record it answers. The caller has checked
/// that record.
pub fn check_response(
    opened: &OpenedResponse,
    evidence: &OpenedEvidence,
    now: u64,
) -> Result<PresentationView, CheckError> {
    check_response_with_eeps(opened, evidence, now).map(|(view, _)| view)
}

/// [`check_response`], with the EEP records that the response shows.
pub fn check_response_with_eeps(
    opened: &OpenedResponse,
    evidence: &OpenedEvidence,
    now: u64,
) -> Result<(PresentationView, CheckedEeps), CheckError> {
    if opened.payload.target != Target::Evidence {
        return Err(CheckError::RecordNotAllowed);
    }
    if opened.signer_did != evidence.payload.subject_did {
        return Err(CheckError::NotTheSubject);
    }
    if opened.payload.agreement != evidence.payload.agreement
        || opened.payload.author_did != evidence.publisher_did
    {
        return Err(CheckError::NoSuchRecord);
    }
    response_contents(opened, &halves_of(evidence)?, now)
}

fn halves_of(evidence: &OpenedEvidence) -> Result<[String; 2], CheckError> {
    let halves: Vec<String> = evidence
        .payload
        .presentation
        .records
        .iter()
        .filter(|raw| {
            Envelope::from_json(raw).is_ok_and(|e| e.record_type == RECORD_AGREEMENT_RECEIPT)
        })
        .cloned()
        .collect();
    halves
        .try_into()
        .map_err(|_| CheckError::RecordRefused("the record does not hold both halves".to_string()))
}

/// A new response may not show an older progress report than the record it
/// answers. A reader does not check this: the publisher may replace its record
/// with a newer report later, and an honest response would then fail.
pub fn check_newer_snapshot(
    response: &PresentationView,
    evidence: &PresentationView,
) -> Result<(), CheckError> {
    match (&response.snapshot, &evidence.snapshot) {
        (Some(new), Some(old)) if new.seq <= old.seq => Err(CheckError::OlderRecord),
        _ => Ok(()),
    }
}
