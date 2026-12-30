//! What a question card in a chat shows of the node's own row.

use serde_json::{Value, json};
use syneroym_app_host::AppHost;
use syneroym_roym_core::{conversation::Direction, paging, record::RECORD_REPUTATION_QUESTION};

use super::store::{RECEIVED, ReceivedRow, SENT, SentRow};
use crate::app::CardRow;

/// Adds to each question card of `conversation` who it is about, for the
/// person who may know it, and for a received one what became of it. The card
/// itself names nobody.
pub(crate) async fn enrich_question_cards<H: AppHost>(
    host: &H,
    conversation: &str,
    cards: &mut [CardRow],
) -> Result<(), String> {
    if !cards.iter().any(|c| c.card_type == RECORD_REPUTATION_QUESTION) {
        return Ok(());
    }
    let filter = json!({ "conversation": conversation }).to_string();
    let received: Vec<ReceivedRow> =
        paging::query_all(host, RECEIVED, Some(filter.clone())).await?;
    let sent: Vec<SentRow> = paging::query_all(host, SENT, Some(filter)).await?;
    for card in cards.iter_mut().filter(|c| c.card_type == RECORD_REPUTATION_QUESTION) {
        let record_id = card.record_id.clone().unwrap_or_default();
        let outgoing = card.direction == Direction::Outgoing;
        let Some(data) = card.data.as_mut().and_then(Value::as_object_mut) else { continue };
        if outgoing {
            if let Some(row) = sent.iter().find(|r| r.record_id == record_id) {
                data.insert("subject_did".to_string(), json!(row.subject_did));
            }
        } else if let Some(row) = received.iter().find(|r| r.record_id == record_id) {
            data.insert("standing".to_string(), json!(row.state));
            if let Some(subject) = &row.subject_did {
                data.insert("subject_did".to_string(), json!(subject));
            }
        }
    }
    Ok(())
}
