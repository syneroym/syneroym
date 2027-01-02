//! Card filing helpers for enquiry and quote messages.

pub mod demand;
pub mod want;

use serde_json::Value;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    conversation::Direction,
    deal::{DealTerms, sd::reveal_terms_strict},
    record::RECORD_QUOTE,
    transaction::{self, Answers, QuotePayload, RecordVerdict},
};

use super::{FileCardResult, refuse_card};
use crate::app::{
    AS_LISTED, CardRow, ENQUIRY_HISTORY, QUOTE_HISTORY, as_listed_ops, cards as app_cards,
    disclosures,
    enquiry_ops::{
        as_listed::{AsListedRow, AsListedState},
        store_received_enquiry,
    },
    get_bytes, get_row,
    quote_ops::store_received_quote,
};

pub(super) async fn file_enquiry_card<H: AppHost>(
    host: &H,
    mut row: CardRow,
    envelope: &str,
    disclosures: &[String],
    conversation: &str,
    now: u64,
    owner: &str,
) -> Result<FileCardResult, String> {
    if !disclosures.is_empty() {
        return refuse_card(host, row, "disclosures not permitted on enquiry card").await;
    }
    let v = transaction::verify_enquiry(envelope, now);
    if !v.verified {
        let reason = v.reason.unwrap_or_else(|| "enquiry does not verify".to_string());
        return refuse_card(host, row, reason).await;
    }
    let payload = match v.payload.as_ref() {
        Some(p) => p,
        None => return refuse_card(host, row, "missing payload").await,
    };
    if payload.conversation != conversation {
        return refuse_card(host, row, "card names another conversation").await;
    }
    let rid = v.record_id.as_deref().unwrap_or_default();
    let already_held = !rid.is_empty() && get_bytes(host, ENQUIRY_HISTORY, rid).await?.is_some();
    let is_repeat = app_cards::claim_card_record(
        host,
        conversation,
        rid,
        &row.message_id,
        row.direction == Direction::Outgoing,
        already_held,
    )
    .await?;
    let version_count = match store_received_enquiry(host, envelope, &v, payload, now, owner).await
    {
        Ok(vc) => vc,
        Err(e) => return refuse_card(host, row, e).await,
    };
    row.verified = true;
    row.repeat = is_repeat;
    row.version_count = Some(version_count);
    row.data = Some(serde_json::to_value(payload).unwrap_or(Value::Null));
    row.issuer = v.issuer;
    row.record_id = v.record_id.clone();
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

pub(super) async fn file_quote_card<H: AppHost>(
    host: &H,
    row: CardRow,
    envelope: &str,
    disclosures: &[String],
    conversation: &str,
    now: u64,
    owner: &str,
) -> Result<FileCardResult, String> {
    let v = transaction::verify_quote(envelope, now);
    if !v.verified {
        let reason = v.reason.unwrap_or_else(|| "quote does not verify".to_string());
        return refuse_card(host, row, reason).await;
    }
    let payload = match v.payload.as_ref() {
        Some(p) => p,
        None => return refuse_card(host, row, "missing payload").await,
    };
    if payload.conversation != conversation {
        return refuse_card(host, row, "card names another conversation").await;
    }
    let rid = v.record_id.as_deref().unwrap_or_default();
    let already_held = match &v.record_id {
        Some(rid) => get_bytes(host, QUOTE_HISTORY, rid).await?.is_some(),
        None => false,
    };

    let effective_disclosures = if already_held && disclosures.is_empty() {
        match disclosures::load(host, rid).await? {
            Some(dr) => dr,
            None => return refuse_card(host, row, "disclosures missing for held quote").await,
        }
    } else {
        disclosures.to_vec()
    };

    let plain_terms = match reveal_terms_strict(&payload.terms, &effective_disclosures) {
        Ok(t) => t,
        Err(e) => {
            return refuse_card(host, row, format!("quote disclosures invalid: {}", e.code()))
                .await;
        }
    };
    if let Err(e) = plain_terms.validate() {
        return refuse_card(host, row, e.to_string()).await;
    }
    if let Err(e) = plain_terms
        .check_parties(v.issuer.as_deref().unwrap_or_default(), &payload.counterparty_did)
    {
        return refuse_card(host, row, e.code().to_string()).await;
    }

    match &payload.answers {
        transaction::Answers::Enquiry { record_id } => {
            if let Err(reason) =
                verify_enquiry_match(host, record_id, &payload.counterparty_did, now).await?
            {
                return refuse_card(host, row, reason).await;
            }
        }
        transaction::Answers::Demand { record_id } => {
            return demand::file_demand_quote(
                host,
                demand::DemandQuoteCard {
                    row,
                    envelope,
                    v: &v,
                    payload,
                    plain_terms: &plain_terms,
                    effective_disclosures: &effective_disclosures,
                    demand_record_id: record_id,
                    already_held,
                    now,
                    owner,
                },
            )
            .await;
        }
        transaction::Answers::Want { .. } => {
            return want::file_want_quote(
                host,
                want::WantQuoteCard {
                    row,
                    envelope,
                    v: &v,
                    payload,
                    effective_disclosures: &effective_disclosures,
                    already_held,
                    now,
                    owner,
                },
            )
            .await;
        }
    }

    let row = persist_verified_quote(
        host,
        VerifiedQuote {
            row,
            envelope,
            v: &v,
            payload,
            effective_disclosures: &effective_disclosures,
            already_held,
            now,
            owner,
        },
    )
    .await?;
    finish_quote_filing(host, row, &payload.answers, now, owner).await
}

/// Stores a filed quote card and runs the enquiry's as-listed tap when one is
/// waiting. The price check of a demand quote is stored before this call.
pub(super) async fn finish_quote_filing<H: AppHost>(
    host: &H,
    row: CardRow,
    answers: &Answers,
    now: u64,
    owner: &str,
) -> Result<FileCardResult, String> {
    if !row.verified {
        // persist_verified_quote already stored a refusal card on store error
        return Ok(refused());
    }
    if let Some(data) = &row.data
        && let (Some(terms_val), Some(quote_id), Some(cp)) = (
            data.get("terms"),
            data.get("quote_id").and_then(Value::as_str),
            data.get("counterparty_did").and_then(Value::as_str),
        )
        && let Ok(terms) = serde_json::from_value::<DealTerms>(terms_val.clone())
        && let Some(author) = row.issuer.as_deref()
    {
        let checks =
            crate::app::eep_transfer::quote_transfer_checks(host, &terms, author, cp, owner, now)
                .await;
        let _ = crate::app::eep_transfer::merge_transfer_checks(host, quote_id, checks).await;
    }
    app_cards::store_verified_card(host, &row).await?;
    let rid = row.record_id.as_deref().unwrap_or_default();
    if let Answers::Enquiry { record_id } = answers
        && let Ok(Some(held)) = get_row::<AsListedRow, _>(host, AS_LISTED, record_id).await
        && held.state == AsListedState::Waiting
    {
        // A failed acceptance leaves the tap waiting; the drive tries again.
        let _ = as_listed_ops::auto_accept(host, record_id, rid, now).await;
    }
    Ok(filed())
}

fn filed() -> FileCardResult {
    FileCardResult {
        filed: true,
        refused: false,
        unknown: false,
        countersigned: false,
        deferred: false,
    }
}

fn refused() -> FileCardResult {
    FileCardResult {
        filed: true,
        refused: true,
        unknown: false,
        countersigned: false,
        deferred: false,
    }
}

async fn verify_enquiry_match<H: AppHost>(
    host: &H,
    enquiry_rec_id: &str,
    counterparty_did: &str,
    now: u64,
) -> Result<Result<(), &'static str>, String> {
    let Some(req_bytes) = get_bytes(host, ENQUIRY_HISTORY, enquiry_rec_id).await? else {
        return Ok(Err("answers an enquiry this node does not hold"));
    };
    let Ok(req_str) = String::from_utf8(req_bytes) else {
        return Ok(Err("stored enquiry envelope is invalid utf8"));
    };
    let req_v = transaction::verify_enquiry(&req_str, now);
    if !req_v.verified || req_v.issuer.as_deref() != Some(counterparty_did) {
        return Ok(Err("quote counterparty_did does not match enquiry issuer"));
    }
    Ok(Ok(()))
}

/// One verified quote card to store, with the facts its store needs.
pub(super) struct VerifiedQuote<'a> {
    pub(super) row: CardRow,
    pub(super) envelope: &'a str,
    pub(super) v: &'a RecordVerdict<QuotePayload>,
    pub(super) payload: &'a QuotePayload,
    pub(super) effective_disclosures: &'a [String],
    pub(super) already_held: bool,
    pub(super) now: u64,
    pub(super) owner: &'a str,
}

pub(super) async fn persist_verified_quote<H: AppHost>(
    host: &H,
    quote: VerifiedQuote<'_>,
) -> Result<CardRow, String> {
    let VerifiedQuote {
        mut row,
        envelope,
        v,
        payload,
        effective_disclosures,
        already_held,
        now,
        owner,
    } = quote;
    let rid = v.record_id.as_deref().unwrap_or_default();
    let conversation = &payload.conversation;
    let is_repeat = app_cards::claim_card_record(
        host,
        conversation,
        rid,
        &row.message_id,
        row.direction == Direction::Outgoing,
        already_held,
    )
    .await?;
    disclosures::store(host, rid, RECORD_QUOTE, effective_disclosures, now).await?;

    let version_count = match store_received_quote(host, envelope, v, payload, now, owner).await {
        Ok(vc) => vc,
        Err(e) => {
            let _ = refuse_card(host, row.clone(), e).await?;
            row.verified = false;
            return Ok(row);
        }
    };
    row.verified = true;
    row.repeat = is_repeat;
    row.expired = v.expired;
    row.version_count = Some(version_count);
    row.data = Some(disclosures::plain_view(
        &serde_json::to_value(payload).unwrap_or(Value::Null),
        effective_disclosures,
    ));
    row.issuer = v.issuer.clone();
    row.record_id = v.record_id.clone();
    row.revocation_status = v.revocation_status.clone();
    Ok(row)
}
