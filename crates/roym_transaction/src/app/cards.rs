//! Card record claims and write helpers for the `cards` collection.

use serde::{Deserialize, Serialize};
use syneroym_app_host::{AppDataLayer, AppHost, types::data_layer::RecordWriteValue};

use super::{CARD_CLAIMS, CARDS, CardRow, EVENT_CARD, get_row, put_row};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CardClaimRow {
    message_id: String,
}

/// Files the claim only when this node does not hold the record yet, or when
/// the card is our own outgoing one — we stored that record before sending, so
/// we are its first claimer.
///
/// Returns `true` if another message already claimed the record, and `false`
/// when `message_id` is the first message to claim it (including when two
/// concurrent syncs file the exact same `message_id`).
pub(crate) async fn claim_card_record<H: AppHost>(
    host: &H,
    conversation: &str,
    record_id: &str,
    message_id: &str,
    is_own_card: bool,
    already_held: bool,
) -> Result<bool, String> {
    if record_id.is_empty() || message_id.is_empty() {
        return Ok(already_held);
    }
    // `|` cannot appear in conversation IDs (`conv:<hex>` / `grp:<hex>`) or
    // record IDs (`rec_<base32>`), so key pairs cannot collide.
    let key = format!("{conversation}|{record_id}");
    let claim = CardClaimRow { message_id: message_id.to_string() };
    if !already_held || is_own_card {
        let payload = serde_json::to_vec(&claim).map_err(|e| e.to_string())?;
        let write_val = RecordWriteValue { id: key.clone(), payload };
        if AppDataLayer::create(host, CARD_CLAIMS.to_string(), vec![write_val])
            .await
            .map_err(|e| e.to_string())?
            .is_none()
        {
            return Ok(false);
        }
    }
    match get_row::<CardClaimRow, _>(host, CARD_CLAIMS, &key).await? {
        Some(existing) => Ok(existing.message_id != message_id),
        // `already_held` was true for an incoming card with no claim row
        // (such as a record restored from backup): treat it as a repeat.
        None => Ok(true),
    }
}

async fn emit_card_event<H: AppHost>(host: &H, card: &CardRow) {
    // The row is stored either way; a missed event only delays a client's refresh.
    let _ = host
        .record_event(
            EVENT_CARD.to_string(),
            card.conversation.clone(),
            Some(card.message_id.clone()),
        )
        .await;
}

/// Inserts `card` into `CARDS` only when `card.message_id` has no row yet,
/// leaving any existing row untouched and emitting `EVENT_CARD` only when
/// inserted. Used for refused and unknown cards so a refusal never overwrites
/// an already-verified row.
pub(crate) async fn insert_card_once<H: AppHost>(host: &H, card: &CardRow) -> Result<(), String> {
    let payload = serde_json::to_vec(card).map_err(|e| e.to_string())?;
    let write_val = RecordWriteValue { id: card.message_id.clone(), payload };
    if AppDataLayer::create(host, CARDS.to_string(), vec![write_val])
        .await
        .map_err(|e| e.to_string())?
        .is_some()
    {
        return Ok(());
    }
    emit_card_event(host, card).await;
    Ok(())
}

/// Stores a verified `card` into `CARDS`, replacing an earlier unverified or
/// refused row for the same `message_id` if a concurrent sync raced on
/// partially written state, while leaving an already-verified row untouched.
pub(crate) async fn store_verified_card<H: AppHost>(
    host: &H,
    card: &CardRow,
) -> Result<(), String> {
    let payload = serde_json::to_vec(card).map_err(|e| e.to_string())?;
    let write_val = RecordWriteValue { id: card.message_id.clone(), payload };
    if AppDataLayer::create(host, CARDS.to_string(), vec![write_val])
        .await
        .map_err(|e| e.to_string())?
        .is_some()
    {
        if let Some(existing) = get_row::<CardRow, _>(host, CARDS, &card.message_id).await?
            && existing.verified
        {
            return Ok(());
        }
        put_row(host, CARDS, &card.message_id, card).await?;
    }
    emit_card_event(host, card).await;
    Ok(())
}
