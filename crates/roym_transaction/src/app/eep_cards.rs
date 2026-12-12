//! Finding an `eep` card in a conversation by its version, issuer and cause.

use serde_json::{Value, json};
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    card,
    conversation::MessageView,
    method::{
        call_sibling,
        conversation::{ChangesInput, ChangesOutput},
    },
    paging,
    record::RECORD_EEP,
    services,
};

use super::{CARDS, CardRow};

/// Requests a page of conversation changes; the pass walks pages only when
/// it must look for a restored card.
const CHANGES_PAGE: u32 = 200;

/// What one pass looks for in a filed `eep` card.
pub(crate) struct CardMatch<'a> {
    pub(crate) agreement: &'a str,
    pub(crate) commitment_id: &'a str,
    pub(crate) version: u32,
    pub(crate) issuer_did: &'a str,
    pub(crate) causes: &'a [&'a str],
}

/// Looks for a filed `eep` card that matches `matcher`, and answers its
/// envelope. A card row keeps no envelope, so the envelope comes from the
/// conversation message the row names.
pub(crate) async fn find_card_envelope<H: AppHost>(
    host: &H,
    conversation: &str,
    matcher: CardMatch<'_>,
) -> Result<Option<String>, String> {
    let filter = json!({ "conversation": conversation }).to_string();
    let cards: Vec<CardRow> =
        paging::query_all(host, CARDS, Some(filter)).await.map_err(|e| format!("cards: {e}"))?;
    let Some(card) = cards
        .into_iter()
        .find(|c| c.card_type == RECORD_EEP && c.verified && card_is_for(&c.data, &matcher))
    else {
        return Ok(None);
    };
    if card.message_id.is_empty() {
        return Ok(None);
    }
    find_message_envelope(host, conversation, &card.message_id).await
}

/// True when the card's payload names this version, issuer, cause kind,
/// agreement and commitment.
fn card_is_for(data: &Option<Value>, matcher: &CardMatch<'_>) -> bool {
    let Some(payload) = data else { return false };
    let Some(kind) = payload.pointer("/cause/kind").and_then(Value::as_str) else { return false };
    payload.get("version").and_then(Value::as_u64) == Some(u64::from(matcher.version))
        && payload.get("issuer_did").and_then(Value::as_str) == Some(matcher.issuer_did)
        && matcher.causes.contains(&kind)
        && payload.pointer("/cause/agreement").and_then(Value::as_str) == Some(matcher.agreement)
        && payload.pointer("/cause/commitment_id").and_then(Value::as_str)
            == Some(matcher.commitment_id)
}

async fn find_message_envelope<H: AppHost>(
    host: &H,
    conversation: &str,
    message_id: &str,
) -> Result<Option<String>, String> {
    let mut after = 0u64;
    loop {
        let out = match call_sibling::<_, ChangesInput, ChangesOutput>(
            host,
            services::CONVERSATION,
            "conversation.changes",
            &ChangesInput {
                conversation: conversation.to_string(),
                after_seq: Some(after),
                limit: Some(CHANGES_PAGE),
            },
        )
        .await
        {
            Ok(out) => out,
            Err(e) => return Err(e.to_string()),
        };
        if let Some(found) = out.messages.iter().find(|m| m.id == message_id) {
            return Ok(envelope_of(found));
        }
        if out.messages.len() < CHANGES_PAGE as usize || out.last_seq <= after {
            return Ok(None);
        }
        after = out.last_seq;
    }
}

fn envelope_of(message: &MessageView) -> Option<String> {
    let body = message.body.as_deref()?;
    let card = card::parse_card(body).ok()?;
    Some(card.envelope)
}
