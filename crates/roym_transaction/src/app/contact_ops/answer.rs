//! Sending one card of an answer: one deal, or one opinion.

use serde::{Deserialize, Serialize, de::IgnoredAny};
use syneroym_app_host::{
    AppHost, AppSigning,
    types::signing::{Principal, RecordDraft},
};
use syneroym_roym_core::{
    card, clock,
    envelope::Response,
    method::{
        Reply, call_sibling,
        exchange::{opinions::ReadOpinionStateInput, reputation::CheckState},
    },
    presentation::{PRESENTATION_VERSION, Presentation},
    record::{MAX_PAYLOAD_BYTES, RECORD_REPUTATION_ANSWER},
    reputation::{
        contact::{ANSWER_VERSION, AnswerKind, MAX_ANSWER_PARTS, ReputationAnswerPayload},
        windows::OpinionState,
    },
    services,
};

use super::{
    choose::{self, OfferedOpinion, QuestionKey},
    store::{self, NotedItem, OwnCard, RECEIVED, ReceivedRow, ReceivedState},
};
use crate::app::{
    AgreementRow, OUTCOMES, OutgoingCard, SendCardError, get_row,
    outcome_ops::{
        WriteOpinionInput, collect,
        state::{self, OutcomeKind, OutcomeRow},
        write_opinion,
    },
    put_row,
    refusal::refusal,
    resolve_principal_and_owner, send_card_and_file,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnswerItem {
    pub kind: AnswerKind,
    pub agreement: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnswerContactInput {
    pub asker_did: String,
    pub question_id: String,
    pub item: AnswerItem,
    /// The number of cards the owner chose.
    pub of: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnswerContactOutput {
    pub part: u32,
    pub of: u32,
    /// False when the card did not go. The same call sends it again.
    pub sent: bool,
}

pub async fn answer_contact<H: AppHost>(
    host: &H,
    input: AnswerContactInput,
) -> Reply<AnswerContactOutput> {
    answer_at(host, input, clock::now_secs()).await
}

pub(crate) async fn answer_at<H: AppHost>(
    host: &H,
    input: AnswerContactInput,
    now: u64,
) -> Reply<AnswerContactOutput> {
    let key =
        QuestionKey { asker_did: input.asker_did.clone(), question_id: input.question_id.clone() };
    let row = choose::load_question(host, &key).await?;
    // Before the state and the expiry, so that a repeat of the last card after
    // its reply was lost is not refused.
    if let Some((item, of)) = noted(&row, &input.item).zip(row.of)
        && item.card.is_some()
    {
        return Ok(AnswerContactOutput { part: item.part, of, sent: true });
    }
    let slot = take_slot(&row, &input, now)?;
    let (principal, owner) = resolve_principal_and_owner(host, now).await?;
    let envelope = sign_card(host, principal, &owner, &row, &input, slot, now).await?;
    note_and_send(host, row, input, slot, &envelope, now).await
}

fn noted<'a>(row: &'a ReceivedRow, item: &AnswerItem) -> Option<&'a NotedItem> {
    row.items.iter().find(|i| i.kind == item.kind && i.agreement == item.agreement)
}

#[derive(Debug, Clone, Copy)]
struct Slot {
    part: u32,
    of: u32,
}

/// The number of the card that the item becomes. The first noted item fixes
/// how many cards there are.
fn take_slot(row: &ReceivedRow, input: &AnswerContactInput, now: u64) -> Result<Slot, Response> {
    if !matches!(row.state, ReceivedState::Waiting | ReceivedState::Begun) {
        return Err(refusal("question-closed"));
    }
    if row.expires_at_secs <= now {
        return Err(refusal("question-expired"));
    }
    let of = input.of;
    if !(1..=MAX_ANSWER_PARTS).contains(&of) || row.of.is_some_and(|held| held != of) {
        return Err(refusal("bad-count"));
    }
    if let Some(item) = noted(row, &input.item) {
        return Ok(Slot { part: item.part, of });
    }
    let part = (1..=of)
        .find(|part| row.items.iter().all(|item| item.part != *part))
        .ok_or_else(|| refusal("bad-count"))?;
    Ok(Slot { part, of })
}

/// Builds and signs the card. A failure here notes nothing.
async fn sign_card<H: AppHost>(
    host: &H,
    principal: Principal,
    owner: &str,
    row: &ReceivedRow,
    input: &AnswerContactInput,
    slot: Slot,
    now: u64,
) -> Result<String, Response> {
    let payload = payload_of(host, owner, row, input, slot, now).await?;
    let payload =
        serde_json::to_string(&payload).map_err(|e| Response::internal_error(e.to_string()))?;
    if payload.len() > MAX_PAYLOAD_BYTES {
        return Err(refusal("answer-too-large"));
    }
    let draft = RecordDraft {
        version: ANSWER_VERSION,
        record_type: RECORD_REPUTATION_ANSWER.to_string(),
        subject: row.asker_did.clone(),
        payload,
        expires_at_secs: None,
        supersedes: None,
    };
    let envelope = AppSigning::sign_record(host, draft, principal)
        .await
        .map_err(|e| Response::internal_error(e.to_string()))?;
    if card::card_body(RECORD_REPUTATION_ANSWER, ANSWER_VERSION, &envelope, &[]).is_err() {
        return Err(refusal("answer-too-large"));
    }
    Ok(envelope)
}

async fn payload_of<H: AppHost>(
    host: &H,
    owner: &str,
    row: &ReceivedRow,
    input: &AnswerContactInput,
    slot: Slot,
    now: u64,
) -> Result<ReputationAnswerPayload, Response> {
    let subject = row.subject_did.as_deref().ok_or_else(|| refusal("question-closed"))?;
    let agreement = &input.item.agreement;
    let deal = choose::formed_deals_with(host, owner, subject)
        .await?
        .into_iter()
        .find(|deal| &deal.quote_record_id == agreement)
        .ok_or_else(|| refusal("item-not-allowed"))?;
    let (presentation, opinion) = match input.item.kind {
        AnswerKind::Deal => (Some(shown_deal(host, owner, agreement, now).await?), None),
        AnswerKind::Opinion => (None, Some(opinion_text(host, &deal).await?)),
    };
    Ok(ReputationAnswerPayload {
        question_id: row.question_id.clone(),
        part: slot.part,
        of: slot.of,
        presentation,
        opinion,
    })
}

/// Both receipt halves and the newest progress record, with no quote and no
/// disclosure.
async fn shown_deal<H: AppHost>(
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

/// The signed text of the owner's opinion about `deal`.
async fn opinion_text<H: AppHost>(host: &H, deal: &AgreementRow) -> Result<String, Response> {
    match choose::opinion_of(host, deal).await.map_err(Response::internal_error)? {
        None => Err(refusal("item-not-allowed")),
        Some(OfferedOpinion::Kept) => kept_text(host, &deal.quote_record_id).await,
        Some(OfferedOpinion::AtExchange { home_exchange }) => {
            published_text(host, &deal.quote_record_id, home_exchange).await
        }
    }
}

async fn kept_text<H: AppHost>(host: &H, agreement: &str) -> Result<String, Response> {
    let id = state::row_id(agreement, OutcomeKind::Opinion);
    let read = || get_row::<OutcomeRow, _>(host, OUTCOMES, &id);
    let row = read().await.map_err(Response::internal_error)?;
    let row = row.ok_or_else(|| refusal("item-not-allowed"))?;
    if let Some(envelope) = row.envelope {
        return Ok(envelope);
    }
    // A restored row has the words and no signed text, so the same words are
    // signed again. The owner makes this call, so the node may sign.
    let words = row.words.ok_or_else(|| refusal("item-not-allowed"))?;
    let input = WriteOpinionInput {
        agreement: agreement.to_string(),
        rating: words.rating,
        text: words.text,
        step: words.step,
    };
    write_opinion(host, input).await?;
    let row = read().await.map_err(Response::internal_error)?;
    row.and_then(|row| row.envelope)
        .ok_or_else(|| Response::internal_error("the signed opinion was not stored"))
}

async fn published_text<H: AppHost>(
    host: &H,
    agreement: &str,
    home_exchange: String,
) -> Result<String, Response> {
    let input = ReadOpinionStateInput {
        agreement: agreement.to_string(),
        home_exchange,
        with_signed_text: true,
    };
    let read: OwnOpinionState =
        call_sibling(host, services::EXCHANGE, "exchange.read-opinion-state", &input)
            .await
            .map_err(|_| refusal("home-exchange-silent"))?;
    if read.state != OpinionState::Published {
        return Err(refusal("opinion-not-published"));
    }
    if read.mine.as_ref().is_some_and(|m| m.withdrawal.is_some() || m.removed_at_secs.is_some()) {
        return Err(refusal("opinion-withdrawn"));
    }
    let checked = read.mine.as_ref().is_some_and(|m| m.state == CheckState::Checked);
    match read.mine_signed_text {
        Some(text) if checked => Ok(text),
        _ => Err(refusal("opinion-not-published")),
    }
}

/// The fields of the exchange's answer that decide whether the opinion can be
/// shown. Decoding only these keeps the types of a whole answer out of the
/// component.
#[derive(Deserialize)]
struct OwnOpinionState {
    state: OpinionState,
    #[serde(default)]
    mine: Option<OwnOpinion>,
    #[serde(default)]
    mine_signed_text: Option<String>,
}

#[derive(Deserialize)]
struct OwnOpinion {
    state: CheckState,
    #[serde(default)]
    removed_at_secs: Option<u64>,
    #[serde(default)]
    withdrawal: Option<IgnoredAny>,
}

/// Notes the item before the send, so that a stop cannot forget a card that
/// may be in the outbox.
async fn note_and_send<H: AppHost>(
    host: &H,
    mut row: ReceivedRow,
    input: AnswerContactInput,
    slot: Slot,
    envelope: &str,
    now: u64,
) -> Reply<AnswerContactOutput> {
    let id = store::received_id(&row.asker_did, &row.question_id);
    let noted_now = noted(&row, &input.item).is_none();
    if noted_now {
        row.items.push(NotedItem {
            kind: input.item.kind,
            agreement: input.item.agreement.clone(),
            part: slot.part,
            card: None,
        });
        row.of = Some(slot.of);
        row.state = ReceivedState::Begun;
        put_row(host, RECEIVED, &id, &row).await.map_err(Response::internal_error)?;
    }

    let card = OutgoingCard {
        card_type: RECORD_REPUTATION_ANSWER,
        version: ANSWER_VERSION,
        envelope,
        send: &[],
        view: &[],
    };
    let (message_id, _, error) =
        send_card_and_file(host, &row.conversation, &card, now, None).await;
    let sent = !message_id.is_empty();
    if sent {
        mark_sent(&mut row, &input.item, message_id, slot.of);
    } else if noted_now && matches!(error, Some(SendCardError::Refused(_))) {
        forget(&mut row, &input.item);
    }
    put_row(host, RECEIVED, &id, &row).await.map_err(Response::internal_error)?;
    Ok(AnswerContactOutput { part: slot.part, of: slot.of, sent })
}

fn mark_sent(row: &mut ReceivedRow, item: &AnswerItem, message_id: String, of: u32) {
    let noted = row.items.iter_mut().find(|i| i.kind == item.kind && i.agreement == item.agreement);
    if let Some(noted) = noted {
        noted.card = Some(OwnCard::new(message_id));
    }
    let sent = row.items.iter().filter(|i| i.card.is_some()).count() as u32;
    if sent == of {
        row.state = ReceivedState::Answered;
    }
}

/// A clearly refused card was not sent, so its part is free again. With no
/// other item noted, the number of cards is free again too.
fn forget(row: &mut ReceivedRow, item: &AnswerItem) {
    row.items.retain(|i| !(i.kind == item.kind && i.agreement == item.agreement));
    if row.items.is_empty() {
        row.of = None;
        row.state = ReceivedState::Waiting;
    }
}
