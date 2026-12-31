//! The collections that hold questions, answers and the setting.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use syneroym_app_host::{AppHost, types::data_layer::IndexType};
use syneroym_roym_core::{paging, reputation::contact::AnswerKind};

use crate::app::{ensure_coll, idx};

/// One row for each question that the owner sent.
pub(crate) const SENT: &str = "contact_questions_sent";
/// One row for each question that the owner got.
pub(crate) const RECEIVED: &str = "contact_questions_received";
/// One row for each accepted answer.
pub(crate) const ANSWERS: &str = "contact_answers";
/// The one row of the setting.
pub(crate) const SETTINGS: &str = "contact_settings";

pub(crate) async fn ensure_collections<H: AppHost>(host: &H) -> Result<(), String> {
    let expiry = idx("expires_at_secs", IndexType::Numeric);
    let done = idx("cards_done", IndexType::Boolean);
    let subject = idx("subject_did", IndexType::String);
    ensure_coll(host, SENT, &[subject, expiry.clone(), done.clone()]).await?;
    let asker = idx("asker_did", IndexType::String);
    ensure_coll(host, RECEIVED, &[asker, expiry, done]).await?;
    ensure_coll(host, ANSWERS, &[idx("question_id", IndexType::String)]).await?;
    ensure_coll(host, SETTINGS, &[]).await
}

/// A card of a question that this node sent, so that it can be taken back
/// after the question expired.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OwnCard {
    pub(crate) message_id: String,
    pub(crate) checked: bool,
}

impl OwnCard {
    pub(crate) fn new(message_id: String) -> Self {
        Self { message_id, checked: false }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SentState {
    /// The send gave no message id. The card can still arrive.
    NotSent,
    Sent,
}

/// A question that the owner asked a contact. The row id is the question id.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SentRow {
    pub(crate) question_id: String,
    pub(crate) record_id: String,
    pub(crate) conversation: String,
    pub(crate) subject_did: String,
    pub(crate) contact_did: String,
    pub(crate) asked_at_secs: u64,
    pub(crate) expires_at_secs: u64,
    pub(crate) state: SentState,
    /// The number of cards of the answer, known from the first one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) of: Option<u32>,
    /// The parts of the answer that arrived.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) arrived: Vec<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) own_cards: Vec<OwnCard>,
    pub(crate) cards_done: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReceivedState {
    /// The owner can answer.
    Waiting,
    /// The owner has no deal with the person that the question is about.
    NoMatch,
    /// The owner sent a part of the answer.
    Begun,
    Answered,
    Declined,
    AboutTheAsker,
}

/// One thing that the owner chose to send.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct NotedItem {
    pub(crate) kind: AnswerKind,
    pub(crate) agreement: String,
    pub(crate) part: u32,
    /// Set when the card went.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) card: Option<OwnCard>,
}

/// A question that the owner got. The row id names the asker too, so that one
/// asker cannot use up the question ids of another.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ReceivedRow {
    pub(crate) asker_did: String,
    pub(crate) question_id: String,
    pub(crate) record_id: String,
    pub(crate) conversation: String,
    pub(crate) salt: String,
    pub(crate) subject_hash: String,
    /// The person, once the hash matched one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) subject_did: Option<String>,
    pub(crate) expires_at_secs: u64,
    pub(crate) received_at_secs: u64,
    pub(crate) state: ReceivedState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) of: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) items: Vec<NotedItem>,
    pub(crate) cards_done: bool,
}

pub(crate) fn received_id(asker_did: &str, question_id: &str) -> String {
    format!("{asker_did}|{question_id}")
}

/// The questions that the owner sent about `subject_did`.
pub(crate) async fn sent_about<H: AppHost>(
    host: &H,
    subject_did: &str,
) -> Result<Vec<SentRow>, String> {
    let filter = json!({ "subject_did": subject_did }).to_string();
    paging::query_all(host, SENT, Some(filter)).await
}

/// One accepted answer, as the node checked it. It holds no signed text.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct AnswerRow {
    pub(crate) question_id: String,
    pub(crate) record_id: String,
    pub(crate) part: u32,
    pub(crate) of: u32,
    pub(crate) kind: AnswerKind,
    /// The deal that the answer is about.
    pub(crate) agreement: String,
    pub(crate) received_at_secs: u64,
    /// The checked deal or opinion. Kept as plain JSON, so that the node needs
    /// no decoder for the whole view of a deal.
    pub(crate) content: Value,
}

impl AnswerRow {
    pub(crate) fn id(&self) -> String {
        format!("{}|{}", self.question_id, self.part)
    }
}

pub(crate) async fn answers_of<H: AppHost>(
    host: &H,
    question_id: &str,
) -> Result<Vec<AnswerRow>, String> {
    let filter = json!({ "question_id": question_id }).to_string();
    paging::query_all(host, ANSWERS, Some(filter)).await
}

/// Whether more parts of the answer arrived than the node holds, which
/// happens after a restore.
pub(crate) async fn answer_is_lost<H: AppHost>(host: &H, row: &SentRow) -> Result<bool, String> {
    if row.arrived.is_empty() {
        return Ok(false);
    }
    let filter = json!({ "question_id": row.question_id }).to_string();
    let held = paging::count(host, ANSWERS, Some(filter)).await?;
    Ok(row.arrived.len() > held)
}
