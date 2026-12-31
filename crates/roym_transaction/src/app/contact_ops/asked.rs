//! What the person who asked reads back: their questions about one person, and
//! the answers to one question.

use std::cmp::Reverse;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{envelope::Response, method::Reply};

use super::store::{self, SENT, SentRow, SentState};
use crate::app::{ensure_collections, get_row, refusal::refusal};

/// The most questions that one list gives.
const MAX_ASKED: usize = 40;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AskedContactsInput {
    pub subject_did: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AskedQuestion {
    pub question_id: String,
    pub contact_did: String,
    pub asked_at_secs: u64,
    pub expires_at_secs: u64,
    pub state: SentState,
    /// The number of cards of the answer, known once one arrived.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<u32>,
    /// How many of them arrived. After a restore this can be more than the
    /// answers that the node can still show.
    pub arrived: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AskedContactsOutput {
    pub questions: Vec<AskedQuestion>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContactAnswersInput {
    pub question_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContactAnswer {
    pub part: u32,
    pub received_at_secs: u64,
    /// The checked deal or opinion, with its `kind`.
    pub content: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContactAnswersOutput {
    pub question_id: String,
    pub contact_did: String,
    pub answers: Vec<ContactAnswer>,
}

pub async fn asked_contacts<H: AppHost>(
    host: &H,
    input: AskedContactsInput,
) -> Reply<AskedContactsOutput> {
    ensure_collections(host).await.map_err(Response::internal_error)?;
    let mut rows =
        store::sent_about(host, &input.subject_did).await.map_err(Response::internal_error)?;
    rows.sort_by_key(|row| Reverse(row.asked_at_secs));
    let questions = rows.into_iter().take(MAX_ASKED).map(asked).collect();
    Ok(AskedContactsOutput { questions })
}

fn asked(row: SentRow) -> AskedQuestion {
    AskedQuestion {
        question_id: row.question_id,
        contact_did: row.contact_did,
        asked_at_secs: row.asked_at_secs,
        expires_at_secs: row.expires_at_secs,
        state: row.state,
        of: row.of,
        arrived: u32::try_from(row.arrived.len()).unwrap_or(u32::MAX),
    }
}

pub async fn contact_answers<H: AppHost>(
    host: &H,
    input: ContactAnswersInput,
) -> Reply<ContactAnswersOutput> {
    ensure_collections(host).await.map_err(Response::internal_error)?;
    let row: Option<SentRow> =
        get_row(host, SENT, &input.question_id).await.map_err(Response::internal_error)?;
    let Some(row) = row else {
        return Err(refusal("question-unknown"));
    };
    let mut held =
        store::answers_of(host, &row.question_id).await.map_err(Response::internal_error)?;
    held.sort_by_key(|answer| answer.part);
    let answers = held
        .into_iter()
        .map(|answer| ContactAnswer {
            part: answer.part,
            received_at_secs: answer.received_at_secs,
            content: answer.content,
        })
        .collect();
    Ok(ContactAnswersOutput { question_id: row.question_id, contact_did: row.contact_did, answers })
}
