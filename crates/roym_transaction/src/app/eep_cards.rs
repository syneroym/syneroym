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
    paging, services,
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

/// Looks for a filed card of `card_type` whose payload matches, and answers
/// its envelope. A card row keeps no envelope, so the envelope comes from the
/// conversation message the row names.
pub(crate) async fn find_card_envelope<H: AppHost>(
    host: &H,
    conversation: &str,
    card_type: &str,
    matches: impl Fn(&Value) -> bool,
) -> Result<Option<String>, String> {
    let envelopes = matching_card_envelopes(host, conversation, card_type, matches).await?;
    Ok(envelopes.into_iter().next())
}

/// Every filed card of `card_type` whose payload matches, in row order.
pub(crate) async fn matching_card_envelopes<H: AppHost>(
    host: &H,
    conversation: &str,
    card_type: &str,
    matches: impl Fn(&Value) -> bool,
) -> Result<Vec<String>, String> {
    let filter = json!({ "conversation": conversation }).to_string();
    let cards: Vec<CardRow> =
        paging::query_all(host, CARDS, Some(filter)).await.map_err(|e| format!("cards: {e}"))?;
    let mut out = Vec::new();
    for card in cards {
        if card.card_type != card_type
            || !card.verified
            || card.message_id.is_empty()
            || !card.data.as_ref().is_some_and(|data| matches(data))
        {
            continue;
        }
        if let Some(env) = find_message_envelope(host, conversation, &card.message_id).await? {
            out.push(env);
        }
    }
    Ok(out)
}

/// True when this node already filed its own outgoing card of `card_type`
/// with this record id.
pub(crate) async fn has_outgoing_card<H: AppHost>(
    host: &H,
    conversation: &str,
    card_type: &str,
    record_id: &str,
) -> Result<bool, String> {
    let filter = json!({ "conversation": conversation }).to_string();
    let cards: Vec<CardRow> =
        paging::query_all(host, CARDS, Some(filter)).await.map_err(|e| format!("cards: {e}"))?;
    Ok(cards.iter().any(|c| {
        c.card_type == card_type
            && c.record_id.as_deref() == Some(record_id)
            && c.direction == syneroym_roym_core::conversation::Direction::Outgoing
    }))
}

/// The matcher for a filed `eep` card of a deal cause.
pub(crate) fn eep_card_matches(data: &Value, matcher: &CardMatch<'_>) -> bool {
    card_is_for(&Some(data.clone()), matcher)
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
