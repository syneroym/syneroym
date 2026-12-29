//! The opinion of one party about the other after a deal, the answer to the
//! other party's opinion, and taking an opinion back.

use serde::{Deserialize, Serialize};
use serde_json::json;
use syneroym_app_host::{AppDataLayer, AppHost, types::signing::Principal};
use syneroym_roym_core::{
    clock,
    deal::LocalText,
    envelope::Response,
    method::Reply,
    paging,
    presentation::{PRESENTATION_VERSION, Presentation},
    record::{MAX_PAYLOAD_BYTES, RECORD_OPINION, RECORD_RESPONSE, RECORD_WITHDRAWAL},
    reputation::{
        check::{self, OpenedOpinion},
        records::{
            MAX_OPINION_RATING, MAX_REPUTATION_TEXT_BYTES, OPINION_VERSION, OpinionPayload,
            RESPONSE_VERSION, ResponsePayload, Target, WITHDRAWAL_VERSION, WithdrawalLabel,
            WithdrawalPayload,
        },
    },
};

use super::{
    OutcomeOutput, RespondInput,
    collect::{self, Deal},
    pieces,
    state::{self, Draft, OpinionWords, OutcomeKind, OutcomeRow, OutcomeState},
};
use crate::app::{
    OUTCOMES, STEPS, get_row, refusal::refusal, resolve_principal_and_owner, step_ops::StepRow,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WriteOpinionInput {
    pub agreement: String,
    /// `0`, `1` or `2`, where a higher one is better, or no rating.
    #[serde(default)]
    pub rating: Option<u8>,
    pub text: LocalText,
    /// The record id of one work step of the deal that the opinion is about.
    #[serde(default)]
    pub step: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeleteOpinionInput {
    pub agreement: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeleteOpinionOutput {
    pub agreement: String,
}

pub(crate) async fn write_opinion<H: AppHost>(
    host: &H,
    input: WriteOpinionInput,
) -> Reply<OutcomeOutput> {
    let now = clock::now_secs();
    let (principal, owner) = resolve_principal_and_owner(host, now).await?;
    let deal = collect::load_deal(host, &input.agreement, &owner, now).await?;
    let prior = state::ready(host, &deal.agreement, OutcomeKind::Opinion).await?;
    let payload = payload_of(host, &deal, &input).await?;
    check_as_the_exchange_does(&deal, &payload, now)?;
    let supersedes = prior.as_ref().and_then(|row| row.latest_record_id.clone());
    let words = OpinionWords { rating: input.rating, text: input.text, step: input.step };
    let draft = Draft::new(
        OutcomeKind::Opinion,
        (RECORD_OPINION, OPINION_VERSION),
        deal.other.clone(),
        &payload,
        supersedes,
    )?
    .with_words(words);
    state::sign_and_queue(host, &deal, draft, prior, principal, Vec::new()).await
}

/// The two receipt halves and the newest progress report go with the words.
async fn payload_of<H: AppHost>(
    host: &H,
    deal: &Deal,
    input: &WriteOpinionInput,
) -> Result<OpinionPayload, Response> {
    if input.rating.is_some_and(|rating| rating > MAX_OPINION_RATING) {
        return Err(Response::invalid_params("the rating is not one of 0, 1 and 2"));
    }
    input
        .text
        .validate("text", MAX_REPUTATION_TEXT_BYTES)
        .map_err(|e| Response::invalid_params(e.to_string()))?;
    let step = match &input.step {
        Some(id) => Some(step_of(host, &deal.agreement, id).await?),
        None => None,
    };
    let mut records = deal.halves.to_vec();
    records.extend(collect::snapshot(host, deal).await?.map(|record| record.envelope));
    let payload = OpinionPayload {
        agreement: deal.agreement.clone(),
        subject_did: deal.other.clone(),
        home_exchange: deal.home_exchange.clone(),
        rating: input.rating,
        text: input.text.clone(),
        step,
        presentation: Presentation {
            presentation_version: PRESENTATION_VERSION,
            records,
            disclosures: Vec::new(),
        },
    };
    if pieces::payload_bytes(&payload)? > MAX_PAYLOAD_BYTES {
        return Err(refusal("outcome-too-large"));
    }
    Ok(payload)
}

/// The signed step with this record id, out of those of the deal.
async fn step_of<H: AppHost>(
    host: &H,
    agreement: &str,
    record_id: &str,
) -> Result<String, Response> {
    let filter = json!({ "agreement": agreement }).to_string();
    let rows: Vec<StepRow> =
        paging::query_all(host, STEPS, Some(filter)).await.map_err(Response::internal_error)?;
    rows.into_iter()
        .find(|row| row.half.record_id == record_id)
        .map(|row| row.half.envelope)
        .ok_or_else(|| refusal("no-such-record"))
}

/// Refuses before signing what the exchange would refuse after it.
fn check_as_the_exchange_does(
    deal: &Deal,
    payload: &OpinionPayload,
    now: u64,
) -> Result<(), Response> {
    let opened = OpenedOpinion {
        record_id: String::new(),
        author_did: deal.owner.clone(),
        supersedes: None,
        issued_at_secs: now,
        payload: payload.clone(),
    };
    let view = check::check_opinion(&opened, deal.home_exchange.as_deref(), now)
        .map_err(|e| refusal(e.code()))?;
    check::check_opinion_contents(&opened, view, now).map_err(|e| refusal(e.code()))?;
    Ok(())
}

/// Deletes an opinion that only this node has.
pub(crate) async fn delete_opinion<H: AppHost>(
    host: &H,
    input: DeleteOpinionInput,
) -> Reply<DeleteOpinionOutput> {
    let id = state::row_id(&input.agreement, OutcomeKind::Opinion);
    let row: Option<OutcomeRow> =
        get_row(host, OUTCOMES, &id).await.map_err(Response::internal_error)?;
    if row.is_none_or(|row| row.state != OutcomeState::Kept) {
        return Err(refusal("record-not-allowed"));
    }
    AppDataLayer::delete(host, OUTCOMES.to_string(), id)
        .await
        .map_err(|e| Response::internal_error(e.to_string()))?;
    Ok(DeleteOpinionOutput { agreement: input.agreement })
}

/// An answer to the other party's opinion holds text only. The stored opinion
/// ties its signer to the deal.
pub(super) async fn respond<H: AppHost>(
    host: &H,
    deal: &Deal,
    input: &RespondInput,
    principal: Principal,
) -> Reply<OutcomeOutput> {
    if input.records.as_ref().is_some_and(|records| !records.is_empty())
        || !input.declines.is_empty()
    {
        return Err(refusal("record-not-allowed"));
    }
    if input.author_did != deal.other {
        return Err(refusal("not-a-party"));
    }
    input
        .text
        .validate("text", MAX_REPUTATION_TEXT_BYTES)
        .map_err(|e| Response::invalid_params(e.to_string()))?;
    let prior = state::ready(host, &deal.agreement, OutcomeKind::OpinionResponse).await?;
    let payload = ResponsePayload {
        agreement: deal.agreement.clone(),
        target: Target::Opinion,
        author_did: input.author_did.clone(),
        text: input.text.clone(),
        records: Vec::new(),
        eep_records: Vec::new(),
    };
    let draft = Draft::new(
        OutcomeKind::OpinionResponse,
        (RECORD_RESPONSE, RESPONSE_VERSION),
        deal.owner.clone(),
        &payload,
        prior.as_ref().and_then(|row| row.latest_record_id.clone()),
    )?;
    state::sign_and_queue(host, deal, draft, prior, principal, Vec::new()).await
}

pub(super) async fn withdraw<H: AppHost>(
    host: &H,
    deal: &Deal,
    label: WithdrawalLabel,
    principal: Principal,
) -> Reply<OutcomeOutput> {
    // A withdrawal that arrives before its opinion is refused for good.
    state::ready(host, &deal.agreement, OutcomeKind::Opinion).await?;
    let prior = state::ready(host, &deal.agreement, OutcomeKind::OpinionWithdrawal).await?;
    let payload = WithdrawalPayload {
        agreement: deal.agreement.clone(),
        subject_did: deal.other.clone(),
        target: Target::Opinion,
        label,
    };
    let draft = Draft::new(
        OutcomeKind::OpinionWithdrawal,
        (RECORD_WITHDRAWAL, WITHDRAWAL_VERSION),
        deal.other.clone(),
        &payload,
        None,
    )?;
    state::sign_and_queue(host, deal, draft, prior, principal, Vec::new()).await
}
