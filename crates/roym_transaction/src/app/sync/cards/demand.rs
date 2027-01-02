//! Card filing for quotes that answer an EEP demand.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    category,
    deal::DealTerms,
    eep::requests::PriceCheck,
    intent::IntentPayload,
    method::{
        SiblingError, call_sibling,
        obligation::{DemandAnsweredInput, DemandGetInput, DemandGetOutput},
    },
    record::Envelope,
    services,
    transaction::{QuotePayload, RecordVerdict},
};

use super::{VerifiedQuote, persist_verified_quote};
use crate::app::{
    CardRow, QUOTES, RecordPointerRow, get_row, put_row,
    quote_ops::{
        checks::{self, QuoteChecks},
        demand::issuer_given_lines,
        issuing_home,
    },
    sync::{FileCardResult, receipts::defer_or_refuse, refuse_card},
};

pub(super) struct DemandQuoteCard<'a> {
    pub(super) row: CardRow,
    pub(super) envelope: &'a str,
    pub(super) v: &'a RecordVerdict<QuotePayload>,
    pub(super) payload: &'a QuotePayload,
    pub(super) plain_terms: &'a DealTerms,
    pub(super) effective_disclosures: &'a [String],
    pub(super) demand_record_id: &'a str,
    pub(super) already_held: bool,
    pub(super) now: u64,
    pub(super) owner: &'a str,
}

pub(super) async fn file_demand_quote<H: AppHost>(
    host: &H,
    card: DemandQuoteCard<'_>,
) -> Result<FileCardResult, String> {
    let demand = match call_sibling::<_, DemandGetInput, DemandGetOutput>(
        host,
        services::OBLIGATION,
        "demand.get",
        &DemandGetInput { record_id: card.demand_record_id.to_string() },
    )
    .await
    {
        Ok(out) => out,
        Err(SiblingError::Refused(e)) => return refuse_card(host, card.row, e.message).await,
        Err(SiblingError::Transport(_) | SiblingError::BadReply(_)) => {
            return defer_or_refuse(
                host,
                card.row,
                card.envelope,
                card.now,
                "obligation unavailable",
            )
            .await;
        }
    };

    if card.v.issuer.as_deref() != Some(demand.issuer_did.as_str()) {
        return refuse_card(host, card.row, "quote issuer does not match demand issuer").await;
    }
    if card.payload.counterparty_did != demand.holder_did {
        return refuse_card(host, card.row, "quote counterparty_did does not match demand holder")
            .await;
    }

    let rid = card.v.record_id.as_deref().unwrap_or_default();
    let issuer_given = issuer_given_lines(card.plain_terms);
    let row = persist_verified_quote(
        host,
        VerifiedQuote {
            row: card.row.clone(),
            envelope: card.envelope,
            v: card.v,
            payload: card.payload,
            effective_disclosures: card.effective_disclosures,
            already_held: card.already_held,
            now: card.now,
            owner: card.owner,
        },
    )
    .await?;
    if !row.verified {
        return super::finish_quote_filing(host, row, &card.payload.answers, card.now, card.owner)
            .await;
    }

    let checks = if demand.role == "holder" {
        Some(holder_checks(host, &demand, card.plain_terms).await?)
    } else {
        None
    };

    let answered_input = DemandAnsweredInput {
        demand: card.demand_record_id.to_string(),
        quote_record_id: rid.to_string(),
        issuer_did: demand.issuer_did,
        intent_id: card.plain_terms.intent_id.clone(),
        currency: card.plain_terms.currency.clone(),
        issuer_given,
    };
    let price_check = match call_sibling::<_, DemandAnsweredInput, PriceCheck>(
        host,
        services::OBLIGATION,
        "demand.answered",
        &answered_input,
    )
    .await
    {
        Ok(check) => Some(check),
        Err(SiblingError::Refused(_)) => None,
        Err(SiblingError::Transport(_) | SiblingError::BadReply(_)) => {
            return defer_or_refuse(
                host,
                card.row,
                card.envelope,
                card.now,
                "obligation unavailable",
            )
            .await;
        }
    };

    store_results(host, &card.payload.quote_id, price_check, checks).await?;
    super::finish_quote_filing(host, row, &card.payload.answers, card.now, card.owner).await
}

/// What this node's own records say about a quote that answers its demand.
async fn holder_checks<H: AppHost>(
    host: &H,
    demand: &DemandGetOutput,
    terms: &DealTerms,
) -> Result<QuoteChecks, String> {
    let issuing = issuing_home::read(
        host,
        demand.issued_in.as_ref(),
        demand.version_home.as_ref(),
        &demand.issuer_did,
    )
    .await?;
    // The holder kept the offering it demanded, so the issuer cannot change
    // what the quote is compared with.
    let asked: Option<IntentPayload> = demand
        .intent_envelope
        .as_deref()
        .and_then(|envelope| Envelope::from_json(envelope).ok())
        .and_then(|envelope| serde_json::from_value(envelope.payload).ok());
    Ok(QuoteChecks {
        home_exchange: Some(checks::home_exchange(&issuing, terms.home_exchange.as_deref())),
        category: asked.and_then(|asked| {
            let expected = category::deal_category(&asked.categories);
            checks::category(expected, terms.category.as_deref())
        }),
        ..QuoteChecks::default()
    })
}

pub(super) async fn store_results<H: AppHost>(
    host: &H,
    quote_id: &str,
    price_check: Option<PriceCheck>,
    checks: Option<QuoteChecks>,
) -> Result<(), String> {
    if price_check.is_none() && checks.is_none() {
        return Ok(());
    }
    let Some(mut pointer) = get_row::<RecordPointerRow, _>(host, QUOTES, quote_id).await? else {
        return Ok(());
    };
    pointer.price_check = price_check.or(pointer.price_check);
    pointer.checks = checks.or(pointer.checks);
    put_row(host, QUOTES, quote_id, &pointer).await
}
