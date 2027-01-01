//! A person shows their own record to another person in a chat: one of their
//! deals, or a card of numbers about themself.

pub(crate) mod accept;
mod partner;
pub mod read;
pub mod send;
pub(crate) mod store;

use serde::Serialize;
use serde_json::{Value, json};
use syneroym_app_host::{
    AppHost, AppSigning,
    types::signing::{Principal, RecordDraft},
};
use syneroym_roym_core::{
    card,
    envelope::Response,
    presentation::{self, PRESENTATION_VERSION, Presentation},
    record::{Envelope, MAX_PAYLOAD_BYTES, RECORD_SHOWN_DEAL, RECORD_STANDING_CARD},
    reputation::{
        proof,
        show::{ShownDealPayload, StandingCardPayload},
    },
};

pub(crate) use self::store::ensure_collections;
use crate::app::{outcome_ops::collect, refusal::refusal};

/// Whether `card_type` is a card by which a person shows their own record.
pub(crate) fn is_shown_card(card_type: &str) -> bool {
    card_type == RECORD_SHOWN_DEAL || card_type == RECORD_STANDING_CARD
}

/// Both receipt halves and the newest progress record, with no quote and no
/// disclosure.
pub(in crate::app) async fn shown_deal<H: AppHost>(
    host: &H,
    owner: &str,
    agreement: &str,
    now: u64,
) -> Result<Presentation, Response> {
    let deal = collect::load_deal(host, agreement, owner, now).await?;
    let mut records = deal.halves.to_vec();
    records.extend(collect::snapshot(host, &deal).await?.map(|record| record.envelope));
    Ok(Presentation {
        presentation_version: PRESENTATION_VERSION,
        records,
        disclosures: Vec::new(),
    })
}

/// What to sign for a card of this person.
pub(in crate::app) struct CardDraft<'a> {
    pub(in crate::app) card_type: &'a str,
    pub(in crate::app) version: u32,
    pub(in crate::app) subject: &'a str,
}

/// Signs a card for a chat, and refuses one that is too large to send.
pub(in crate::app) async fn sign_card<H: AppHost, T: Serialize>(
    host: &H,
    principal: Principal,
    card: CardDraft<'_>,
    payload: &T,
) -> Result<String, Response> {
    let payload =
        serde_json::to_string(payload).map_err(|e| Response::internal_error(e.to_string()))?;
    if payload.len() > MAX_PAYLOAD_BYTES {
        return Err(refusal("answer-too-large"));
    }
    let draft = RecordDraft {
        version: card.version,
        record_type: card.card_type.to_string(),
        subject: card.subject.to_string(),
        payload,
        expires_at_secs: None,
        supersedes: None,
    };
    let envelope = AppSigning::sign_record(host, draft, principal)
        .await
        .map_err(|e| Response::internal_error(e.to_string()))?;
    if card::card_body(card.card_type, card.version, &envelope, &[]).is_err() {
        return Err(refusal("answer-too-large"));
    }
    Ok(envelope)
}

/// What the sender's own card row keeps, so that the chat can draw what was
/// shown. All of it comes from the signed card, so a card that is filed again
/// gives the same row.
pub(crate) fn own_card_data(card_type: &str, envelope: &Envelope, now: u64) -> Value {
    let data = match card_type {
        RECORD_SHOWN_DEAL => own_deal_data(envelope, now),
        _ => own_standing_data(envelope),
    };
    data.unwrap_or_else(|| json!({}))
}

fn own_deal_data(envelope: &Envelope, now: u64) -> Option<Value> {
    let payload: ShownDealPayload = serde_json::from_value(envelope.payload.clone()).ok()?;
    let view = presentation::verify_presentation(&payload.presentation, now).ok()?;
    let other = if view.deal.quote_author_did == envelope.issuer {
        &view.deal.counterparty_did
    } else {
        &view.deal.quote_author_did
    };
    Some(json!({
        "agreement": view.deal.agreement,
        "other_did": other,
        "formed_at_secs": proof::formed_at_secs(&view)?,
    }))
}

fn own_standing_data(envelope: &Envelope) -> Option<Value> {
    let payload: StandingCardPayload = serde_json::from_value(envelope.payload.clone()).ok()?;
    Some(json!({
        "first_agreement_at_secs": payload.first_agreement_at_secs,
        "agreements": payload.agreements,
        "distinct_counterparties": payload.distinct_counterparties,
        "outstanding": payload.outstanding,
    }))
}
