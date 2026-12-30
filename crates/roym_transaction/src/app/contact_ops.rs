//! Questions to contacts: a person asks a contact about a third person, and
//! the contact chooses what to show.

pub mod answer;
pub mod ask;
pub mod choose;
pub(crate) mod receive;
pub mod settings;
pub(crate) mod shown;
pub(crate) mod store;

use serde_json::{Value, json};
use syneroym_roym_core::record::{RECORD_REPUTATION_ANSWER, RECORD_REPUTATION_QUESTION};

/// Whether `card_type` is a question to a contact or an answer to one.
pub(crate) fn is_contact_card(card_type: &str) -> bool {
    card_type == RECORD_REPUTATION_QUESTION || card_type == RECORD_REPUTATION_ANSWER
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
