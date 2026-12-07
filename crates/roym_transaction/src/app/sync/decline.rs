//! Filing and verification of deal-decline cards.

use serde_json::Value;
use syneroym_app_host::{AppDataLayer, AppHost, types::data_layer::RecordWriteValue};
use syneroym_roym_core::{
    conversation::Direction,
    transaction::{self, DealDeclinePayload},
};

use super::{FileCardResult, refuse_card};
use crate::app::{
    CardRow, ENQUIRIES, ENQUIRY_HISTORY, LEDGER, QUOTES, RecordPointerRow, cards as app_cards,
    decline_ops,
    disclosures::{self, HeldQuote, LoadQuoteError},
    get_bytes, get_row, put_row,
};

#[derive(Debug)]
enum DeclineVerification {
    Valid,
    Refused(&'static str),
}

async fn verify_and_apply_declined_quote<H: AppHost>(
    host: &H,
    payload: &DealDeclinePayload,
    held: &HeldQuote,
    signer: &str,
    conversation: &str,
    now: u64,
) -> Result<DeclineVerification, String> {
    if held.signed.conversation != conversation {
        return Ok(DeclineVerification::Refused("declined quote belongs to another conversation"));
    }
    if payload.deal != held.signed.quote_id {
        return Ok(DeclineVerification::Refused("deal does not match quote_id"));
    }
    if signer != held.signed.counterparty_did {
        return Ok(DeclineVerification::Refused("only the counterparty can decline this quote"));
    }
    if decline_ops::has_unrefused_counterparty_half(host, &held.signed.quote_id).await? {
        return Ok(DeclineVerification::Refused(
            "cannot decline a quote with an unrefused acceptance",
        ));
    }

    if let Some(mut ptr) =
        get_row::<RecordPointerRow, _>(host, QUOTES, &held.signed.quote_id).await?
    {
        ptr.declined_at_secs = Some(now);
        ptr.decline_note = payload.reason.as_ref().map(|r| r.text.clone());
        ptr.updated_at_secs = now;
        put_row(host, QUOTES, &held.signed.quote_id, &ptr).await?;
    }
    Ok(DeclineVerification::Valid)
}

async fn verify_and_apply_declined_enquiry<H: AppHost>(
    host: &H,
    payload: &DealDeclinePayload,
    e_bytes: &[u8],
    signer: &str,
    conversation: &str,
    now: u64,
) -> Result<DeclineVerification, String> {
    let e_str = match String::from_utf8(e_bytes.to_vec()) {
        Ok(s) => s,
        Err(_) => {
            return Ok(DeclineVerification::Refused("stored enquiry envelope is invalid utf8"));
        }
    };
    let ev = transaction::verify_enquiry(&e_str, now);
    if !ev.verified {
        return Ok(DeclineVerification::Refused("the enquiry it declines does not verify"));
    }
    let ep = match ev.payload.as_ref() {
        Some(ep) => ep,
        None => return Ok(DeclineVerification::Refused("enquiry missing payload")),
    };
    if ep.conversation != conversation {
        return Ok(DeclineVerification::Refused(
            "declined enquiry belongs to another conversation",
        ));
    }
    if payload.deal != ep.enquiry_id {
        return Ok(DeclineVerification::Refused("deal does not match enquiry_id"));
    }
    let mut ptr = match get_row::<RecordPointerRow, _>(host, ENQUIRIES, &ep.enquiry_id).await? {
        Some(p) => p,
        None => return Ok(DeclineVerification::Refused("enquiry pointer not found")),
    };
    let enq_issuer = ev.issuer.as_deref().unwrap_or(&ptr.issuer);
    if signer != enq_issuer {
        if let Some(cp) = ptr.counterparty_did.as_deref() {
            if signer != cp {
                return Ok(DeclineVerification::Refused(
                    "only the counterparty or quote author can decline this enquiry",
                ));
            }
        } else if ptr.mine {
            ptr.counterparty_did = Some(signer.to_string());
        } else {
            return Ok(DeclineVerification::Refused(
                "only the counterparty or quote author can decline this enquiry",
            ));
        }
    }
    if decline_ops::has_unrefused_counterparty_half_for_enquiry(host, &ep.enquiry_id).await? {
        return Ok(DeclineVerification::Refused(
            "cannot decline an enquiry with an accepted quote",
        ));
    }

    ptr.declined_at_secs = Some(now);
    ptr.decline_note = payload.reason.as_ref().map(|r| r.text.clone());
    ptr.updated_at_secs = now;
    put_row(host, ENQUIRIES, &ep.enquiry_id, &ptr).await?;
    Ok(DeclineVerification::Valid)
}

async fn record_decline_ledger<H: AppHost>(
    host: &H,
    row: &mut CardRow,
    payload: &DealDeclinePayload,
    rid: &str,
    envelope: &str,
    conversation: &str,
    now: u64,
) -> Result<(), String> {
    let dec_key = decline_ops::decline_id(&payload.deal);
    let existing_dec = get_row::<decline_ops::DeclineRow, _>(host, LEDGER, &dec_key).await?;
    let already_held = existing_dec.as_ref().is_some_and(|ex| ex.record_id == rid);
    row.repeat = app_cards::claim_card_record(
        host,
        conversation,
        rid,
        &row.message_id,
        row.direction == Direction::Outgoing,
        already_held,
    )
    .await?;

    if !already_held {
        let dec_row = decline_ops::DeclineRow {
            kind: "decline".to_string(),
            deal: payload.deal.clone(),
            declines: payload.declines.clone(),
            record_id: rid.to_string(),
            envelope: envelope.to_string(),
            created_at_secs: now,
            message_id: Some(row.message_id.clone()),
        };
        let dec_payload = serde_json::to_vec(&dec_row).map_err(|e| e.to_string())?;
        let dec_write = RecordWriteValue { id: dec_key.clone(), payload: dec_payload };
        if AppDataLayer::create(host, LEDGER.to_string(), vec![dec_write])
            .await
            .map_err(|e| e.to_string())?
            .is_some()
        {
            // A distinct concurrent decline for the same deal supersedes the earlier row.
            let current = get_row::<decline_ops::DeclineRow, _>(host, LEDGER, &dec_key).await?;
            if current.as_ref().is_none_or(|ex| ex.record_id != rid) {
                put_row(host, LEDGER, &dec_key, &dec_row).await?;
            }
        }
    }
    Ok(())
}

pub(crate) async fn file_deal_decline_card<H: AppHost>(
    host: &H,
    mut row: CardRow,
    envelope: &str,
    disclosures: &[String],
    conversation: &str,
    now: u64,
) -> Result<FileCardResult, String> {
    if !disclosures.is_empty() {
        return refuse_card(host, row, "disclosures not permitted on deal decline card").await;
    }
    let v = transaction::verify_deal_decline(envelope, now);
    if !v.verified {
        let reason = v.reason.unwrap_or_else(|| "deal decline does not verify".to_string());
        return refuse_card(host, row, reason).await;
    }
    let payload = match v.payload.as_ref() {
        Some(p) => p,
        None => return refuse_card(host, row, "missing payload").await,
    };
    if payload.conversation != conversation {
        return refuse_card(host, row, "card names another conversation").await;
    }

    let signer = v.issuer.as_deref().unwrap_or_default();

    match disclosures::load_quote(host, &payload.declines, now).await {
        Ok(held) => {
            match verify_and_apply_declined_quote(host, payload, &held, signer, conversation, now)
                .await?
            {
                DeclineVerification::Valid => {}
                DeclineVerification::Refused(reason) => {
                    return refuse_card(host, row, reason).await;
                }
            }
        }
        Err(LoadQuoteError::Invalid(e)) => {
            return refuse_card(host, row, format!("the quote it declines does not verify: {e}"))
                .await;
        }
        Err(LoadQuoteError::Storage(e)) => return Err(e),
        Err(LoadQuoteError::Missing) => {
            if let Some(e_bytes) = get_bytes(host, ENQUIRY_HISTORY, &payload.declines).await? {
                match verify_and_apply_declined_enquiry(
                    host,
                    payload,
                    &e_bytes,
                    signer,
                    conversation,
                    now,
                )
                .await?
                {
                    DeclineVerification::Valid => {}
                    DeclineVerification::Refused(reason) => {
                        return refuse_card(host, row, reason).await;
                    }
                }
            } else {
                return refuse_card(host, row, "declined record this node does not hold").await;
            }
        }
    }

    let rid = v.record_id.as_deref().unwrap_or_default();
    record_decline_ledger(host, &mut row, payload, rid, envelope, conversation, now).await?;

    row.verified = true;
    row.data = Some(serde_json::to_value(payload).unwrap_or(Value::Null));
    row.issuer = v.issuer;
    row.record_id = v.record_id;
    row.revocation_status = v.revocation_status;
    app_cards::store_verified_card(host, &row).await?;

    Ok(FileCardResult {
        filed: true,
        refused: false,
        unknown: false,
        countersigned: false,
        deferred: false,
    })
}
