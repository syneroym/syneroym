//! Everything about a record of a deal that needs no store. The home exchange
//! runs these checks on a write, a reader runs them on a read, and the author's
//! node runs them before it signs.

use std::collections::HashSet;

use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::{
    presentation::{self, Presentation, PresentationView},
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
mod contact;
mod final_proof;
mod opinion;
mod response;
mod show;

pub use closing::{
    ExpectedReceipt, OpenedWithdrawal, check_receipt, check_withdrawal, open_withdrawal,
};
pub use contact::{
    AnswerContent, OpenedAnswer, OpenedQuestion, check_answer_content, check_answer_parts,
    open_answer, open_question,
};
pub use final_proof::{
    OpenedFinalProof, OpenedStateRequest, check_final_proof, check_state_request, open_final_proof,
};
pub use opinion::{
    OpenedOpinion, check_opinion, check_opinion_answer, check_opinion_contents,
    check_opinion_withdrawal, check_revision, open_opinion,
};
pub use response::{
    OpenedResponse, check_newer_snapshot, check_response, check_response_records,
    check_response_with_eeps, open_response,
};
pub use show::{
    OpenedShownDeal, OpenedStandingCard, check_shown_deal, open_shown_deal, open_standing_card,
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
    open_record_with(envelope, record_type, version, &VerifyOptions::new(now))
}

/// The same, for a record whose signing time may be `skew_secs` ahead.
fn open_record_with_skew<P: DeserializeOwned>(
    envelope: &str,
    record_type: &str,
    version: u32,
    now: u64,
    skew_secs: u64,
) -> Result<(VerifiedRecord, P), CheckError> {
    let mut options = VerifyOptions::new(now);
    options.max_clock_skew_secs = skew_secs;
    open_record_with(envelope, record_type, version, &options)
}

fn open_record_with<P: DeserializeOwned>(
    envelope: &str,
    record_type: &str,
    version: u32,
    options: &VerifyOptions<'_>,
) -> Result<(VerifiedRecord, P), CheckError> {
    let refused = |reason: String| CheckError::RecordRefused(reason);
    let verified = record::verify_json(envelope, options).map_err(|e| refused(e.to_string()))?;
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
    let view = proved_view(&payload.presentation, now)?;
    if opened.publisher_did == view.deal.quote_author_did && view.snapshot.is_none() {
        return Err(CheckError::SnapshotMissing);
    }
    let named = Named {
        agreement: &payload.agreement,
        exchange: Some(&payload.home_exchange),
        parties: [&opened.publisher_did, &payload.subject_did],
    };
    check_tie(&view, &named, Some(exchange))?;
    Ok(view)
}

/// The deal that a presentation proves, with no hidden field shown.
fn proved_view(presentation: &Presentation, now: u64) -> Result<PresentationView, CheckError> {
    if !presentation.disclosures.is_empty() {
        return Err(CheckError::DisclosureNotAllowed);
    }
    let view = presentation::verify_presentation(presentation, now)?;
    proof::check_proof(&view)?;
    Ok(view)
}

/// That a deal is shown with nothing but its receipt halves and the progress
/// report: what was paid and what was done stays hidden.
fn check_nothing_beyond_proof(view: &PresentationView) -> Result<(), CheckError> {
    if view.settlement.is_empty() && view.failures.is_empty() && view.steps.is_empty() {
        Ok(())
    } else {
        Err(CheckError::RecordNotAllowed)
    }
}

/// What a signed record says about the deal it shows.
struct Named<'a> {
    agreement: &'a str,
    /// The exchange that the record names. None for a deal that has none.
    exchange: Option<&'a str>,
    /// The signer and the person the record is about.
    parties: [&'a str; 2],
}

/// That the record is about this deal, names the exchange of the deal, and is
/// between its two parties.
fn check_tie(
    view: &PresentationView,
    named: &Named<'_>,
    exchange: Option<&str>,
) -> Result<(), CheckError> {
    if named.agreement != view.deal.agreement {
        return Err(CheckError::RecordRefused(
            "the agreement is not the one that the records show".to_string(),
        ));
    }
    let home = view.terms.get("home_exchange").and_then(Value::as_str);
    if home != exchange || named.exchange != exchange {
        return Err(CheckError::NotHomeExchange);
    }
    let [a, b] = named.parties;
    if !are_the_parties(view, a, b) {
        return Err(CheckError::NotAParty);
    }
    Ok(())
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
