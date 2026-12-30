//! The checks of a question to a contact, and of the contact's answer.

use serde::{Deserialize, Serialize};

use super::{
    are_the_parties, check_opinion, check_opinion_contents, open_opinion, open_record,
    open_record_with_skew, proved_view,
};
use crate::{
    deal::LocalText,
    presentation::{Presentation, PresentationView},
    record::{RECORD_REPUTATION_ANSWER, RECORD_REPUTATION_QUESTION},
    reputation::{
        contact::{
            ANSWER_VERSION, AnswerKind, MAX_ANSWER_PARTS, QUESTION_CLOCK_TOLERANCE_SECS,
            QUESTION_LIFE_SECS, QUESTION_VERSION, ReputationAnswerPayload,
            ReputationQuestionPayload, is_question_id,
        },
        error::CheckError,
    },
};

/// A question whose signature and form are checked. Who it is about, and
/// whether its sender may ask, are not.
#[derive(Debug, Clone)]
pub struct OpenedQuestion {
    pub record_id: String,
    pub signer_did: String,
    pub issued_at_secs: u64,
    pub payload: ReputationQuestionPayload,
}

/// An answer whose signature and form are checked. What it shows is not.
#[derive(Debug, Clone)]
pub struct OpenedAnswer {
    pub record_id: String,
    pub signer_did: String,
    pub issued_at_secs: u64,
    pub payload: ReputationAnswerPayload,
}

/// What a checked answer shows. It holds no signed text, so it can be stored
/// and shown without keeping what the contact sent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum AnswerContent {
    Deal {
        view: Box<PresentationView>,
    },
    Opinion {
        rating: Option<u8>,
        text: LocalText,
        /// The exchange that the opinion names. None for a deal with none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        home_exchange: Option<String>,
        written_at_secs: u64,
        view: Box<PresentationView>,
    },
}

impl AnswerContent {
    #[must_use]
    pub fn kind(&self) -> AnswerKind {
        match self {
            Self::Deal { .. } => AnswerKind::Deal,
            Self::Opinion { .. } => AnswerKind::Opinion,
        }
    }

    #[must_use]
    pub fn agreement(&self) -> &str {
        match self {
            Self::Deal { view } | Self::Opinion { view, .. } => &view.deal.agreement,
        }
    }
}

/// A question that came in `conversation`. The time limit of the payload must
/// be one that a node makes, and the signing time may be ahead of this node's
/// clock by the tolerance.
pub fn open_question(
    envelope: &str,
    conversation: &str,
    now: u64,
) -> Result<OpenedQuestion, CheckError> {
    let (verified, payload): (_, ReputationQuestionPayload) = open_record_with_skew(
        envelope,
        RECORD_REPUTATION_QUESTION,
        QUESTION_VERSION,
        now,
        QUESTION_CLOCK_TOLERANCE_SECS,
    )?;
    let refused = |reason: &str| CheckError::RecordRefused(reason.to_string());
    if !payload.is_well_formed() {
        return Err(refused("a field of the question has the wrong form"));
    }
    if payload.conversation != conversation {
        return Err(refused("the question names another chat"));
    }
    if payload.expires_at_secs > verified.issued_at_secs.saturating_add(QUESTION_LIFE_SECS) {
        return Err(refused("the question stays open longer than 3 days"));
    }
    Ok(OpenedQuestion {
        record_id: verified.record_id,
        signer_did: verified.issuer,
        issued_at_secs: verified.issued_at_secs,
        payload,
    })
}

pub fn open_answer(envelope: &str, now: u64) -> Result<OpenedAnswer, CheckError> {
    let (verified, payload): (_, ReputationAnswerPayload) =
        open_record(envelope, RECORD_REPUTATION_ANSWER, ANSWER_VERSION, now)?;
    if !is_question_id(&payload.question_id) {
        return Err(CheckError::RecordRefused("the question id has the wrong form".to_string()));
    }
    Ok(OpenedAnswer {
        record_id: verified.record_id,
        signer_did: verified.issuer,
        issued_at_secs: verified.issued_at_secs,
        payload,
    })
}

/// One card holds exactly one deal or one opinion, and has a number that the
/// count of the cards allows.
pub fn check_answer_parts(payload: &ReputationAnswerPayload) -> Result<AnswerKind, CheckError> {
    let numbered =
        (1..=MAX_ANSWER_PARTS).contains(&payload.of) && (1..=payload.of).contains(&payload.part);
    match (&payload.presentation, &payload.opinion) {
        (Some(_), None) if numbered => Ok(AnswerKind::Deal),
        (None, Some(_)) if numbered => Ok(AnswerKind::Opinion),
        _ => Err(CheckError::BadCount),
    }
}

/// What the card shows about `subject`, when the contact `contact` may show it:
/// a deal between the two, or the contact's own opinion about the person.
pub fn check_answer_content(
    opened: &OpenedAnswer,
    contact: &str,
    subject: &str,
    now: u64,
) -> Result<AnswerContent, CheckError> {
    let payload = &opened.payload;
    match check_answer_parts(payload)? {
        AnswerKind::Deal => {
            let presentation = payload.presentation.as_ref().ok_or(CheckError::BadCount)?;
            check_shown_deal(presentation, contact, subject, now)
        }
        AnswerKind::Opinion => {
            let envelope = payload.opinion.as_deref().ok_or(CheckError::BadCount)?;
            check_shown_opinion(envelope, contact, subject, now)
        }
    }
}

fn check_shown_deal(
    presentation: &Presentation,
    contact: &str,
    subject: &str,
    now: u64,
) -> Result<AnswerContent, CheckError> {
    let view = proved_view(presentation, now)?;
    if !are_the_parties(&view, contact, subject) {
        return Err(CheckError::NotAParty);
    }
    if !(view.settlement.is_empty() && view.failures.is_empty() && view.steps.is_empty()) {
        return Err(CheckError::RecordNotAllowed);
    }
    Ok(AnswerContent::Deal { view: Box::new(view) })
}

fn check_shown_opinion(
    envelope: &str,
    contact: &str,
    subject: &str,
    now: u64,
) -> Result<AnswerContent, CheckError> {
    let opened = open_opinion(envelope, now)?;
    if opened.author_did != contact || opened.payload.subject_did != subject {
        return Err(CheckError::NotAParty);
    }
    let home_exchange = opened.payload.home_exchange.clone();
    let view = check_opinion(&opened, home_exchange.as_deref(), now)?;
    let view = check_opinion_contents(&opened, view, now)?;
    Ok(AnswerContent::Opinion {
        rating: opened.payload.rating,
        text: opened.payload.text,
        home_exchange,
        written_at_secs: opened.issued_at_secs,
        view: Box::new(view),
    })
}
