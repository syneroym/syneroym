//! Card checks for a bid (a quote that answers a want).

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    intent::{self, IntentKind, IntentStatus},
    method::{
        SiblingError, call_sibling,
        catalog::{IntentGetOutput, IntentKeyInput},
    },
    services,
    transaction::{Answers, QuotePayload, RecordVerdict},
};

use super::{VerifiedQuote, demand, persist_verified_quote};
use crate::app::{
    CardRow,
    quote_ops::checks::{self, CategoryDiffers, QuoteChecks},
    sync::{FileCardResult, receipts::defer_or_refuse, refuse_card},
    want_bids::{
        MAX_AUTO_DECLINES_PER_DAY, MAX_OPEN_BIDS_PER_BIDDER, MAX_OPEN_BIDS_PER_WANT,
        bids::{bid_state, pointer_expiry, pointer_rows},
        waiting,
    },
};

pub(crate) struct WantQuoteCard<'a> {
    pub(crate) row: CardRow,
    pub(crate) envelope: &'a str,
    pub(crate) v: &'a RecordVerdict<QuotePayload>,
    pub(crate) payload: &'a QuotePayload,
    pub(crate) effective_disclosures: &'a [String],
    pub(crate) already_held: bool,
    pub(crate) now: u64,
    pub(crate) owner: &'a str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BidCheck {
    /// File the bid. It carries the category warning of its card, if any.
    Take(Option<CategoryDiffers>),
    Decline(&'static str),
    Refuse(String),
    Defer(&'static str),
}

pub(crate) async fn file_want_quote<H: AppHost>(
    host: &H,
    card: WantQuoteCard<'_>,
) -> Result<FileCardResult, String> {
    let WantQuoteCard {
        row,
        envelope,
        v,
        payload,
        effective_disclosures,
        already_held,
        now,
        owner,
    } = card;
    let issuer = v.issuer.as_deref().unwrap_or_default();
    let (decline_code, category) = match check_bid(host, payload, owner, issuer, now).await? {
        BidCheck::Refuse(reason) => return refuse_card(host, row, reason).await,
        BidCheck::Defer(reason) => {
            return defer_or_refuse(host, row, envelope, now, reason).await;
        }
        BidCheck::Decline(code) => (Some(code), None),
        BidCheck::Take(category) => (None, category),
    };
    let persisted = persist_verified_quote(
        host,
        VerifiedQuote {
            row,
            envelope,
            v,
            payload,
            effective_disclosures,
            already_held,
            now,
            owner,
        },
    )
    .await?;
    if persisted.verified
        && let Some(code) = decline_code
    {
        let quote_record_id = persisted.record_id.as_deref().unwrap_or_default();
        let intent_id = match &payload.answers {
            Answers::Want { intent_id, .. } => intent_id.as_str(),
            _ => "",
        };
        let _ = waiting::queue_want_decline(host, intent_id, quote_record_id, issuer, code, now)
            .await?;
    }
    if persisted.verified && category.is_some() {
        let found = QuoteChecks { category, ..QuoteChecks::default() };
        demand::store_results(host, &payload.quote_id, None, Some(found)).await?;
    }
    super::finish_quote_filing(host, persisted, &payload.answers, now, owner).await
}

pub(crate) async fn check_bid<H: AppHost>(
    host: &H,
    payload: &QuotePayload,
    owner: &str,
    issuer: &str,
    now: u64,
) -> Result<BidCheck, String> {
    if payload.counterparty_did != owner {
        return Ok(BidCheck::Refuse("bid for another person".to_string()));
    }
    let Answers::Want { intent_id, record_id: answers_record_id } = &payload.answers else {
        return Ok(BidCheck::Refuse("quote does not answer a want".to_string()));
    };
    let input = IntentKeyInput { intent_id: intent_id.clone() };
    let found: Option<IntentGetOutput> =
        match call_sibling(host, services::CATALOG, "intent.get", &input).await {
            Ok(found) => found,
            Err(SiblingError::Refused(e)) => return Ok(BidCheck::Refuse(e.message)),
            Err(SiblingError::Transport(_) | SiblingError::BadReply(_)) => {
                return Ok(BidCheck::Defer("catalog unavailable"));
            }
        };
    let Some(found) = found else {
        return capped_decline(host, issuer, "want-unknown", now).await;
    };
    if found.kind != IntentKind::Want {
        return capped_decline(host, issuer, "want-unknown", now).await;
    }
    let verdict = intent::verify_envelope(&found.envelope, now);
    let Some(want_payload) = verdict.payload else {
        return capped_decline(host, issuer, "want-unknown", now).await;
    };
    if want_payload.kind != IntentKind::Want {
        return capped_decline(host, issuer, "want-unknown", now).await;
    }
    let unusable = found.status != IntentStatus::Active
        || want_payload.closes_at_secs().is_none_or(|closes| closes <= now);
    if unusable {
        return capped_decline(host, issuer, "want-closed", now).await;
    }

    let pointers = pointer_rows(host, intent_id).await?;
    let mut bidder_open = 0usize;
    let mut want_open = 0usize;
    for pointer in pointers {
        if pointer.id == payload.quote_id || pointer.declined_at_secs.is_some() {
            continue;
        }
        if pointer_expiry(&pointer).is_some_and(|expiry| expiry <= now) {
            continue;
        }
        if bid_state(host, &pointer, now).await? == "open" {
            want_open += 1;
            if pointer.issuer == issuer {
                bidder_open += 1;
            }
            if bidder_open >= MAX_OPEN_BIDS_PER_BIDDER {
                return Ok(BidCheck::Refuse("bidder-limit".to_string()));
            }
            if want_open >= MAX_OPEN_BIDS_PER_WANT {
                return Ok(BidCheck::Refuse("want-bid-limit".to_string()));
            }
        }
    }
    Ok(BidCheck::Take(checks::bid_category(
        &found.record_id,
        answers_record_id,
        &want_payload.categories,
        payload.terms.category.as_deref(),
    )))
}

async fn capped_decline<H: AppHost>(
    host: &H,
    issuer: &str,
    code: &'static str,
    now: u64,
) -> Result<BidCheck, String> {
    let count = waiting::auto_decline_count(host, issuer, now).await?;
    if count >= MAX_AUTO_DECLINES_PER_DAY {
        Ok(BidCheck::Refuse("auto-decline-limit".to_string()))
    } else {
        Ok(BidCheck::Decline(code))
    }
}
