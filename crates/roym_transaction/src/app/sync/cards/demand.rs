//! Card filing for quotes that answer an EEP demand.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    deal::DealTerms,
    eep::requests::{IssuerGivenLine, PriceCheck},
    method::{
        SiblingError, call_sibling,
        obligation::{DemandAnsweredInput, DemandGetInput, DemandGetOutput},
    },
    services,
    transaction::{DealRole, QuotePayload, RecordVerdict},
};

use super::persist_verified_quote;
use crate::app::{
    CardRow, QUOTES, RecordPointerRow, get_row, put_row,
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
    let issuer_given: Vec<IssuerGivenLine> = card
        .plain_terms
        .commitments
        .iter()
        .filter(|c| c.giver == DealRole::QuoteAuthor)
        .map(|c| IssuerGivenLine { kind: c.kind, declared_value_minor: c.declared_value_minor })
        .collect();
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
        Ok(check) => check,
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

    let row = persist_verified_quote(
        host,
        card.row,
        card.envelope,
        card.v,
        card.payload,
        card.effective_disclosures,
        card.already_held,
        card.now,
        card.owner,
    )
    .await?;
    if row.verified
        && let Some(mut ptr) =
            get_row::<RecordPointerRow, _>(host, QUOTES, &card.payload.quote_id).await?
    {
        ptr.price_check = Some(price_check);
        put_row(host, QUOTES, &card.payload.quote_id, &ptr).await?;
    }
    super::finish_quote_filing(host, row, &card.payload.answers, card.now).await
}
