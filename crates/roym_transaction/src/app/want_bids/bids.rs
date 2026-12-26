//! `transaction.bids`: the wanter's side of every bid on one want.

use std::cmp::Reverse;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    category, clock,
    deal::{Commitment, ResourceKind, SideTotals, side_totals},
    envelope::Response,
    intent::{self, GiveEntry, IntentKind, IntentPayload, IntentStatus},
    method::{
        Reply, SiblingError, call_sibling,
        catalog::{IntentGetOutput, IntentKeyInput},
    },
    paging,
    progress::AgreementState,
    record::Envelope,
    services, signing,
    transaction::{Answers, DealDeclinePayload, DealRole, QuotePayload},
};

use super::MAX_BID_ROWS;
use crate::app::{
    AGREEMENTS, AgreementRow, LEDGER, QUOTES, RecordPointerRow,
    decide::{DecisionRow, DecisionState, decision_id},
    decline_ops, disclosures, ensure_collections, get_row,
};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BidsInput {
    pub intent_id: String,
}

#[derive(Debug, Serialize)]
pub struct BidsOutput {
    pub intent_id: String,
    pub latest_record_id: String,
    pub bids: Vec<BidView>,
    pub truncated: bool,
}

#[derive(Debug, Serialize)]
pub struct BidView {
    pub conversation: String,
    pub bidder_did: String,
    pub quote_id: String,
    pub quote_record_id: String,
    pub sequence: u32,
    pub version_count: u64,
    pub state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decline_code: Option<String>,
    pub answers_record_id: String,
    pub gives: Vec<Commitment>,
    pub receives: Vec<Commitment>,
    pub totals: BidTotals,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub difference_minor: Option<i64>,
    pub quote_expires_at_secs: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub home_exchange: Option<String>,
    pub notices: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct BidTotals {
    pub currency: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gives_minor: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub receives_minor: Option<i64>,
}

pub(crate) struct OwnedWant {
    pub(crate) record_id: String,
    pub(crate) payload: IntentPayload,
}

pub(crate) fn want_unknown() -> Response {
    Response::invalid_params("this node holds no such want of yours")
        .with_data(json!({ "code": "want-unknown" }))
}

pub(crate) async fn load_owned_want<H: AppHost>(
    host: &H,
    intent_id: &str,
    now: u64,
) -> Result<OwnedWant, Response> {
    let owner =
        signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;
    let input = IntentKeyInput { intent_id: intent_id.to_string() };
    let found: Option<IntentGetOutput> =
        call_sibling(host, services::CATALOG, "intent.get", &input)
            .await
            .map_err(map_catalog_error)?;
    let Some(found) = found else {
        return Err(want_unknown());
    };
    if found.kind != IntentKind::Want {
        return Err(want_unknown());
    }
    let verdict = intent::verify_envelope(&found.envelope, now);
    let Some(payload) = verdict.payload else {
        return Err(want_unknown());
    };
    if payload.kind != IntentKind::Want || verdict.issuer.as_deref() != Some(owner.as_str()) {
        return Err(want_unknown());
    }
    Ok(OwnedWant { record_id: found.record_id, payload })
}

fn map_catalog_error(err: SiblingError) -> Response {
    match err {
        SiblingError::Refused(e) => {
            let response = Response::invalid_params(e.message);
            match e.data {
                Some(data) => response.with_data(data),
                None => response,
            }
        }
        other => Response::internal_error(other.to_string()),
    }
}

pub(crate) async fn pointer_rows<H: AppHost>(
    host: &H,
    intent_id: &str,
) -> Result<Vec<RecordPointerRow>, String> {
    let filter = json!({ "want_intent_id": intent_id, "mine": false }).to_string();
    let mut rows: Vec<RecordPointerRow> = paging::query_all(host, QUOTES, Some(filter)).await?;
    rows.retain(|p| p.want_intent_id.as_deref() == Some(intent_id) && !p.mine);
    Ok(rows)
}

pub(crate) fn pointer_expiry(pointer: &RecordPointerRow) -> Option<u64> {
    let env = Envelope::from_json(&pointer.envelope).ok()?;
    let payload: QuotePayload = serde_json::from_value(env.payload).ok()?;
    Some(payload.terms.quote_expires_at_secs)
}

pub(crate) async fn bid_state<H: AppHost>(
    host: &H,
    pointer: &RecordPointerRow,
    now: u64,
) -> Result<&'static str, String> {
    let filter = json!({ "quote_id": pointer.id }).to_string();
    let agreements: Vec<AgreementRow> = paging::query_all(host, AGREEMENTS, Some(filter)).await?;
    let has_cp_half = agreements.iter().any(|a| a.counterparty.is_some());
    let has_author_half = agreements.iter().any(|a| a.quote_author.is_some());
    let unrefused = decline_ops::has_unrefused_counterparty_half(host, &pointer.id).await?;
    let any_not_formed = agreements.iter().any(|a| a.state == Some(AgreementState::NotFormed));
    let writer_refused =
        match get_row::<DecisionRow, _>(host, LEDGER, &decision_id(&pointer.id)).await? {
            Some(decision) => decision.state == DecisionState::NotFormed,
            None => false,
        };
    let refused_half = has_cp_half && !unrefused;
    if any_not_formed || writer_refused || refused_half {
        return Ok("not-formed");
    }
    let accepted = agreements.iter().any(|a| a.counterparty.is_some() && a.quote_author.is_some());
    if accepted {
        return Ok("accepted");
    }
    if unrefused && !has_author_half {
        return Ok("accepting");
    }
    if pointer.declined_at_secs.is_some() {
        return Ok("declined");
    }
    if pointer_expiry(pointer).unwrap_or(0) <= now {
        return Ok("expired");
    }
    Ok("open")
}

pub(crate) async fn entry<H: AppHost>(host: &H, input: BidsInput) -> Reply<BidsOutput> {
    bids_at(host, input, clock::now_secs()).await
}

pub(crate) async fn bids_at<H: AppHost>(host: &H, input: BidsInput, now: u64) -> Reply<BidsOutput> {
    ensure_collections(host).await.map_err(Response::internal_error)?;
    let want = load_owned_want(host, &input.intent_id, now).await?;
    let pointers = pointer_rows(host, &input.intent_id).await.map_err(Response::internal_error)?;
    let mut rows: Vec<(RecordPointerRow, &'static str)> = Vec::with_capacity(pointers.len());
    for pointer in pointers {
        let state = bid_state(host, &pointer, now).await.map_err(Response::internal_error)?;
        rows.push((pointer, state));
    }
    let truncated = rows.len() > MAX_BID_ROWS;
    rows.sort_by_key(|(pointer, state)| {
        (*state != "open", Reverse(pointer.updated_at_secs), pointer.id.clone())
    });
    rows.truncate(MAX_BID_ROWS);

    let mut loaded = Vec::with_capacity(rows.len());
    for (pointer, state) in rows {
        let held =
            disclosures::load_quote(host, &pointer.record_id, now).await.map_err(map_load_quote)?;
        loaded.push((pointer, state, held));
    }
    let needs_published = loaded.iter().any(|(_, _, held)| held.terms.home_exchange.is_some());
    let published =
        if needs_published { load_published_to(host, &input.intent_id).await } else { Vec::new() };

    let mut bids = Vec::with_capacity(loaded.len());
    for (pointer, state, held) in loaded {
        let Answers::Want { record_id: answers_record_id, .. } = &held.signed.answers else {
            continue;
        };
        let decline_code =
            if state == "declined" { load_decline_code(host, &pointer.id).await } else { None };
        let terms = held.terms;
        let gives: Vec<Commitment> = terms
            .commitments
            .iter()
            .filter(|c| c.giver == DealRole::Counterparty)
            .cloned()
            .collect();
        let receives: Vec<Commitment> = terms
            .commitments
            .iter()
            .filter(|c| c.giver == DealRole::QuoteAuthor)
            .cloned()
            .collect();
        let totals = side_totals(&terms.commitments, DealRole::Counterparty);
        let notices = bid_notices(
            &want,
            answers_record_id,
            &terms.home_exchange,
            terms.category.as_deref(),
            &gives,
            &published,
            &totals,
        );
        bids.push(BidView {
            conversation: pointer.conversation.clone(),
            bidder_did: pointer.issuer.clone(),
            quote_id: pointer.id.clone(),
            quote_record_id: pointer.record_id.clone(),
            sequence: held.signed.sequence,
            version_count: pointer.version_count,
            state: state.to_string(),
            decline_code,
            answers_record_id: answers_record_id.clone(),
            gives,
            receives,
            totals: BidTotals {
                currency: terms.currency.clone(),
                gives_minor: totals.gives_minor,
                receives_minor: totals.receives_minor,
            },
            difference_minor: totals.difference_minor,
            quote_expires_at_secs: terms.quote_expires_at_secs,
            home_exchange: terms.home_exchange,
            notices,
        });
    }
    Ok(BidsOutput { intent_id: input.intent_id, latest_record_id: want.record_id, bids, truncated })
}

fn map_load_quote(err: disclosures::LoadQuoteError) -> Response {
    match err {
        disclosures::LoadQuoteError::Missing => {
            Response::internal_error("a bid names a quote this node does not hold")
        }
        disclosures::LoadQuoteError::Storage(e) => Response::internal_error(e),
        disclosures::LoadQuoteError::Invalid(e) => {
            Response::internal_error(format!("a held bid quote does not verify: {e}"))
        }
    }
}

fn bid_notices(
    want: &OwnedWant,
    answers_record_id: &str,
    home_exchange: &Option<String>,
    bid_category: Option<&str>,
    gives: &[Commitment],
    published: &[PublishedRow],
    totals: &SideTotals,
) -> Vec<String> {
    let mut notices = Vec::new();
    let allowed: Vec<ResourceKind> = want
        .payload
        .want
        .as_ref()
        .map(|w| w.gives.iter().map(give_resource_kind).collect())
        .unwrap_or_default();
    if gives.iter().any(|commitment| !allowed.contains(&commitment.resource_kind)) {
        notices.push("kind-not-in-gives".to_string());
    }
    if want.payload.status != IntentStatus::Withdrawn && want.record_id != answers_record_id {
        notices.push("answers-earlier-version".to_string());
    }
    // Only against the version the bid answers: the category of a want may
    // change honestly between versions.
    if want.record_id == answers_record_id
        && bid_category != category::deal_category(&want.payload.categories).as_deref()
    {
        notices.push("category-differs".to_string());
    }
    let home_published = home_exchange
        .as_ref()
        .is_some_and(|home| published.iter().any(|row| row.address == home.as_str()));
    if !home_published {
        notices.push("home-exchange-not-published".to_string());
    }
    if totals.gives_minor.is_none()
        || totals.receives_minor.is_none()
        || totals.difference_minor.is_none()
    {
        notices.push("totals-overflow".to_string());
    }
    notices
}

fn give_resource_kind(give: &GiveEntry) -> ResourceKind {
    match give {
        GiveEntry::Currency { .. } => ResourceKind::Currency,
        GiveEntry::Eep => ResourceKind::Eep,
        GiveEntry::GoodsOrService { .. } => ResourceKind::GoodsOrService,
    }
}

#[derive(Debug, Deserialize)]
struct PublishedOutput {
    #[serde(default)]
    rows: Vec<PublishedRow>,
}

#[derive(Debug, Deserialize)]
struct PublishedRow {
    #[serde(default)]
    address: String,
}

async fn load_published_to<H: AppHost>(host: &H, intent_id: &str) -> Vec<PublishedRow> {
    let input = json!({ "intent_id": intent_id });
    match call_sibling::<_, Value, PublishedOutput>(
        host,
        services::EXCHANGE,
        "exchange.published-to",
        &input,
    )
    .await
    {
        Ok(out) => out.rows,
        Err(_) => Vec::new(),
    }
}

async fn load_decline_code<H: AppHost>(host: &H, quote_id: &str) -> Option<String> {
    let row =
        get_row::<decline_ops::DeclineRow, _>(host, LEDGER, &decline_ops::decline_id(quote_id))
            .await
            .ok()
            .flatten()?;
    let env = Envelope::from_json(&row.envelope).ok()?;
    let payload: DealDeclinePayload = serde_json::from_value(env.payload).ok()?;
    payload.code
}
