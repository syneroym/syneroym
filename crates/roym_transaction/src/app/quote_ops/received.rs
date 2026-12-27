//! Storing a quote version that arrived from the other party.

use syneroym_app_host::AppHost;
use syneroym_roym_core::transaction::{QuotePayload, RecordVerdict};

use super::{
    super::{QUOTE_HISTORY, QUOTES, RecordPointerRow, get_row, put_bytes, put_row},
    pointer_answers, pointer_request_ids,
};

pub(crate) async fn store_received_quote<H: AppHost>(
    host: &H,
    envelope: &str,
    v: &RecordVerdict<QuotePayload>,
    payload: &QuotePayload,
    now: u64,
    owner: &str,
) -> Result<u64, String> {
    let record_id = v.record_id.as_deref().unwrap_or_default();
    let prior: Option<RecordPointerRow> = get_row(host, QUOTES, &payload.quote_id).await?;
    if let Some(existing) = &prior {
        let prior_answers = pointer_answers(existing)
            .ok_or_else(|| "the prior quote version does not read back".to_string())?;
        if !prior_answers.same_request(&payload.answers) {
            return Err("a new version of a quote answers the same request".to_string());
        }
    }
    let incoming_issued = v.issued_at_secs.unwrap_or(now);
    if let Some(existing) = &prior
        && existing.record_id != record_id
        && incoming_issued <= existing.issued_at_secs
        && v.supersedes.as_deref() != Some(existing.record_id.as_str())
    {
        return Err("a newer or equal version of this quote is already held here".to_string());
    }
    put_bytes(host, QUOTE_HISTORY, record_id, envelope.as_bytes()).await?;
    let (version_count, declined_at_secs, decline_note) = if let Some(existing) = &prior {
        let count = if existing.record_id == record_id {
            existing.version_count
        } else {
            existing.version_count + 1
        };
        (count, existing.declined_at_secs, existing.decline_note.clone())
    } else {
        (1, None, None)
    };
    let mine = !owner.is_empty() && v.issuer.as_deref() == Some(owner);
    let (request_record_id, want_intent_id) = pointer_request_ids(&payload.answers);
    // An old result never stands beside a new quote.
    let same_version = prior.as_ref().filter(|e| e.record_id == record_id);
    let price_check = same_version.and_then(|e| e.price_check.clone());
    let checks = same_version.and_then(|e| e.checks.clone());
    let pointer = RecordPointerRow {
        envelope: envelope.to_string(),
        formed_as: None,
        record_id: record_id.to_string(),
        id: payload.quote_id.clone(),
        conversation: payload.conversation.clone(),
        sequence: payload.sequence,
        issuer: v.issuer.clone().unwrap_or_default(),
        mine,
        updated_at_secs: now,
        version_count,
        issued_at_secs: incoming_issued,
        request_record_id,
        want_intent_id,
        counterparty_did: Some(payload.counterparty_did.clone()),
        declined_at_secs,
        decline_note,
        price_check,
        checks,
    };
    put_row(host, QUOTES, &payload.quote_id, &pointer).await?;
    Ok(version_count)
}
