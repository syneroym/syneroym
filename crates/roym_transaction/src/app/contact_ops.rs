//! Questions to contacts: a person asks a contact about a third person, and
//! the contact chooses what to show.

pub(crate) mod accept;
pub mod answer;
pub mod ask;
pub mod asked;
pub(crate) mod backup;
pub mod choose;
pub(crate) mod receive;
pub mod settings;
pub(crate) mod shown;
pub(crate) mod store;
pub(crate) mod upkeep;

use serde_json::{Value, json};
use syneroym_app_host::AppHost;
use syneroym_roym_core::record::{RECORD_REPUTATION_ANSWER, RECORD_REPUTATION_QUESTION};

use crate::app::{CardRow, sync::FileCardResult};

/// Whether `card_type` is a question to a contact or an answer to one.
pub(crate) fn is_contact_card(card_type: &str) -> bool {
    card_type == RECORD_REPUTATION_QUESTION || card_type == RECORD_REPUTATION_ANSWER
}

/// The card that arrived, with what filing it needs to know.
pub(crate) struct Arrived<'a> {
    pub(crate) envelope: &'a str,
    /// The address that the chat says it came from.
    pub(crate) author: &'a str,
    pub(crate) conversation: &'a str,
    pub(crate) now: u64,
}

/// Files a question or an answer card.
pub(crate) async fn file_card<H: AppHost>(
    host: &H,
    row: CardRow,
    card: Arrived<'_>,
) -> Result<FileCardResult, String> {
    if row.card_type == RECORD_REPUTATION_QUESTION {
        receive::file_question_card(host, row, card).await
    } else {
        accept::file_answer_card(host, row, card.envelope, card.conversation, card.now).await
    }
}

/// What a card row keeps of a question or an answer. It holds no salt, no
/// hash, no deal and no opinion, because the card rows reach more readers
/// than the rows of the question.
pub(crate) fn card_summary(card_type: &str, payload: &Value) -> Value {
    let field = |name: &str| payload.get(name).cloned().unwrap_or(Value::Null);
    if card_type == RECORD_REPUTATION_QUESTION {
        return json!({
            "question_id": field("question_id"),
            "expires_at_secs": field("expires_at_secs"),
        });
    }
    let kind =
        if payload.get("opinion").is_some_and(|o| !o.is_null()) { "opinion" } else { "deal" };
    json!({
        "question_id": field("question_id"),
        "part": field("part"),
        "of": field("of"),
        "kind": kind,
    })
}
