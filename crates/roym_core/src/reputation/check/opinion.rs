//! The checks of an opinion.

use syneroym_signed_record::Envelope;

use super::{
    Named, check_tie, closing::OpenedWithdrawal, open_record, proved_view, response::OpenedResponse,
};
use crate::{
    presentation::{self, PresentationView},
    record::{RECORD_OPINION, RECORD_STEP},
    reputation::{
        error::CheckError,
        records::{
            MAX_OPINION_RATING, MAX_REPUTATION_TEXT_BYTES, OPINION_VERSION, OpinionPayload, Target,
        },
    },
};

/// An opinion whose signature and form are checked. What it says about the
/// deal is not.
#[derive(Debug, Clone)]
pub struct OpenedOpinion {
    pub record_id: String,
    pub author_did: String,
    pub supersedes: Option<String>,
    pub issued_at_secs: u64,
    pub payload: OpinionPayload,
}

pub fn open_opinion(envelope: &str, now: u64) -> Result<OpenedOpinion, CheckError> {
    let (verified, payload): (_, OpinionPayload) =
        open_record(envelope, RECORD_OPINION, OPINION_VERSION, now)?;
    let refused = |reason: &str| CheckError::RecordRefused(reason.to_string());
    if verified.subject != payload.subject_did {
        return Err(refused("the envelope subject is not the subject of the opinion"));
    }
    if payload.rating.is_some_and(|rating| rating > MAX_OPINION_RATING) {
        return Err(refused("the rating is not one of 0, 1 and 2"));
    }
    payload
        .text
        .validate("text", MAX_REPUTATION_TEXT_BYTES)
        .map_err(|e| CheckError::RecordRefused(e.to_string()))?;
    Ok(OpenedOpinion {
        record_id: verified.record_id,
        author_did: verified.issuer,
        supersedes: verified.supersedes,
        issued_at_secs: verified.issued_at_secs,
        payload,
    })
}

/// What the opinion shows, for which exchange, and about whom. `exchange` is
/// `None` for a deal with no home exchange. Returns the verified deal.
pub fn check_opinion(
    opened: &OpenedOpinion,
    exchange: Option<&str>,
    now: u64,
) -> Result<PresentationView, CheckError> {
    let payload = &opened.payload;
    let view = proved_view(&payload.presentation, now)?;
    let named = Named {
        agreement: &payload.agreement,
        exchange: payload.home_exchange.as_deref(),
        parties: [&opened.author_did, &payload.subject_did],
    };
    check_tie(&view, &named, exchange)?;
    Ok(view)
}

/// An opinion shows the two halves and the progress report, and at most one
/// step. Call it after [`check_opinion`], which gives `view`. Returns the deal
/// with the step in it.
pub fn check_opinion_contents(
    opened: &OpenedOpinion,
    view: PresentationView,
    now: u64,
) -> Result<PresentationView, CheckError> {
    if !(view.settlement.is_empty() && view.failures.is_empty() && view.steps.is_empty()) {
        return Err(CheckError::RecordNotAllowed);
    }
    let Some(step) = &opened.payload.step else {
        return Ok(view);
    };
    if !Envelope::from_json(step).is_ok_and(|e| e.record_type == RECORD_STEP) {
        return Err(CheckError::RecordNotAllowed);
    }
    // The normal check ties a step to its deal and to one of its commitments.
    let mut with_step = opened.payload.presentation.clone();
    with_step.records.push(step.clone());
    Ok(presentation::verify_presentation(&with_step, now)?)
}

/// An answer against the opinion it answers: the subject answers about the same
/// deal, and names the author.
pub fn check_opinion_answer(
    answer: &OpenedResponse,
    opinion: &OpenedOpinion,
) -> Result<(), CheckError> {
    let payload = &answer.payload;
    if payload.target != Target::Opinion {
        return Err(CheckError::RecordNotAllowed);
    }
    if answer.signer_did != opinion.payload.subject_did
        || payload.author_did != opinion.author_did
        || payload.agreement != opinion.payload.agreement
    {
        return Err(CheckError::NoSuchRecord);
    }
    Ok(())
}

/// A withdrawal against the opinion it takes back.
pub fn check_opinion_withdrawal(
    withdrawal: &OpenedWithdrawal,
    opinion: &OpenedOpinion,
) -> Result<(), CheckError> {
    let payload = &withdrawal.payload;
    if payload.target != Target::Opinion {
        return Err(CheckError::RecordNotAllowed);
    }
    if withdrawal.signer_did != opinion.author_did
        || payload.agreement != opinion.payload.agreement
        || payload.subject_did != opinion.payload.subject_did
    {
        return Err(CheckError::NoSuchRecord);
    }
    Ok(())
}

/// A revision may raise a rating or keep it. No rating may only become the
/// best one, because a change to `0` or `1` after reading the other opinion
/// would be a rating of revenge.
pub fn check_revision(previous: Option<u8>, new: Option<u8>) -> Result<(), CheckError> {
    let allowed = match (previous, new) {
        (None, None) => true,
        (None, Some(new)) => new == MAX_OPINION_RATING,
        (Some(previous), Some(new)) => new >= previous,
        (Some(_), None) => false,
    };
    if allowed { Ok(()) } else { Err(CheckError::RatingLowered) }
}
