//! Sending one card of the owner's own record into a direct chat.

use serde::{Deserialize, Serialize};
use syneroym_app_host::{AppHost, types::signing::Principal};
use syneroym_roym_core::{
    clock,
    envelope::Response,
    method::Reply,
    record::{Envelope, RECORD_SHOWN_DEAL, RECORD_STANDING_CARD},
    reputation::show::{
        SHOWN_DEAL_VERSION, STANDING_CARD_VERSION, ShownDealPayload, StandingCardPayload,
    },
};

use super::{CardDraft, read, shown_deal, sign_card};
use crate::app::{
    OutgoingCard, enquiry_ops::as_listed::conversation_peer, ensure_collections, refusal::refusal,
    resolve_principal_and_owner, send_card_and_file,
};

/// What to show.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ShowItem {
    Deal { agreement: String },
    StandingCard {},
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShowInput {
    pub conversation: String,
    pub item: ShowItem,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShowOutput {
    /// False when the card did not go.
    pub sent: bool,
    pub record_id: String,
}

/// A signed card that is ready to go.
struct Signed {
    card_type: &'static str,
    version: u32,
    envelope: String,
}

pub async fn show<H: AppHost>(host: &H, input: ShowInput) -> Reply<ShowOutput> {
    show_at(host, input, clock::now_secs()).await
}

pub(crate) async fn show_at<H: AppHost>(host: &H, input: ShowInput, now: u64) -> Reply<ShowOutput> {
    ensure_collections(host).await.map_err(Response::internal_error)?;
    if conversation_peer(host, &input.conversation).await?.is_none() {
        return Err(refusal("not-a-direct-chat"));
    }
    let (principal, owner) = resolve_principal_and_owner(host, now).await?;
    let signed = sign_item(host, principal, &owner, &input, now).await?;
    let record_id = Envelope::from_json(&signed.envelope)
        .and_then(|envelope| envelope.record_id())
        .map_err(|e| Response::internal_error(e.to_string()))?;
    let card = OutgoingCard {
        card_type: signed.card_type,
        version: signed.version,
        envelope: &signed.envelope,
        send: &[],
        view: &[],
    };
    let (message_id, _, _) = send_card_and_file(host, &input.conversation, &card, now, None).await;
    Ok(ShowOutput { sent: !message_id.is_empty(), record_id })
}

async fn sign_item<H: AppHost>(
    host: &H,
    principal: Principal,
    owner: &str,
    input: &ShowInput,
    now: u64,
) -> Result<Signed, Response> {
    let conversation = input.conversation.clone();
    match &input.item {
        ShowItem::Deal { agreement } => {
            signed_deal(host, principal, owner, conversation, agreement, now).await
        }
        ShowItem::StandingCard {} => signed_standing(host, principal, owner, conversation).await,
    }
}

async fn signed_deal<H: AppHost>(
    host: &H,
    principal: Principal,
    owner: &str,
    conversation: String,
    agreement: &str,
    now: u64,
) -> Result<Signed, Response> {
    let presentation = shown_deal(host, owner, agreement, now).await?;
    let payload = ShownDealPayload { conversation, presentation };
    let draft =
        CardDraft { card_type: RECORD_SHOWN_DEAL, version: SHOWN_DEAL_VERSION, subject: owner };
    let envelope = sign_card(host, principal, draft, &payload).await?;
    Ok(Signed { card_type: RECORD_SHOWN_DEAL, version: SHOWN_DEAL_VERSION, envelope })
}

async fn signed_standing<H: AppHost>(
    host: &H,
    principal: Principal,
    owner: &str,
    conversation: String,
) -> Result<Signed, Response> {
    let numbers = read::standing_numbers(host, owner).await?;
    let payload = StandingCardPayload {
        conversation,
        first_agreement_at_secs: numbers.first_agreement_at_secs,
        agreements: numbers.agreements,
        distinct_counterparties: numbers.distinct_counterparties,
        outstanding: numbers.outstanding,
    };
    let draft = CardDraft {
        card_type: RECORD_STANDING_CARD,
        version: STANDING_CARD_VERSION,
        subject: owner,
    };
    let envelope = sign_card(host, principal, draft, &payload).await?;
    Ok(Signed { card_type: RECORD_STANDING_CARD, version: STANDING_CARD_VERSION, envelope })
}
