//! Filing a shown deal or a standing card that arrived. Filing sends nothing
//! and signs nothing.

use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    conversation::Direction,
    record::{Envelope, RECORD_SHOWN_DEAL},
    reputation::{check, error::CheckError},
};

use super::{
    own_card_data,
    partner::{self, NOT_THE_SENDER},
    store::{self, SHOWN_DEALS, STANDING_CARDS, ShownDealRow, StandingRow, deal_row_id},
};
use crate::app::{
    CardRow,
    contact_ops::receive::store_card,
    get_row, put_row,
    sync::{FileCardResult, refuse_card},
};

/// The card that arrived, with what filing it needs to know.
pub(crate) struct Arrived<'a> {
    pub(crate) envelope: &'a str,
    /// The chat address that the message came from.
    pub(crate) author: &'a str,
    pub(crate) conversation: &'a str,
    pub(crate) now: u64,
}

/// What a checked card holds.
enum Shown {
    Deal(Box<ShownDealRow>),
    Standing(StandingRow),
}

/// Files a shown deal or a standing card, and keeps what a received one
/// proves.
pub(crate) async fn file_card<H: AppHost>(
    host: &H,
    mut row: CardRow,
    card: Arrived<'_>,
) -> Result<FileCardResult, String> {
    let shown = match open(&row.card_type, &card) {
        Ok(shown) => shown,
        Err(e) => return refuse_card(host, row, e.code()).await,
    };
    let (signer, record_id) = shown.signed_by();
    if row.direction == Direction::Incoming
        && partner::is_another_person(host, &signer, card.author, card.conversation).await?
    {
        return refuse_card(host, row, NOT_THE_SENDER).await;
    }
    row.issuer = Some(signer);
    row.record_id = Some(record_id);
    // The record row is written before the card row, so that a stop in between
    // is repaired by the next sync.
    row.data = Some(if row.direction == Direction::Incoming {
        keep(host, shown).await?;
        json!({ "kind": kind_of(&row.card_type) })
    } else {
        let envelope = Envelope::from_json(card.envelope).map_err(|e| e.to_string())?;
        own_card_data(&row.card_type, &envelope, card.now)
    });
    store_card(host, row).await
}

fn kind_of(card_type: &str) -> &'static str {
    if card_type == RECORD_SHOWN_DEAL { "deal" } else { "standing-card" }
}

fn open(card_type: &str, card: &Arrived<'_>) -> Result<Shown, CheckError> {
    if card_type == RECORD_SHOWN_DEAL { open_deal(card) } else { open_standing(card) }
}

fn open_deal(card: &Arrived<'_>) -> Result<Shown, CheckError> {
    let opened = check::open_shown_deal(card.envelope, card.conversation, card.now)?;
    let view = check::check_shown_deal(&opened, card.now)?;
    Ok(Shown::Deal(Box::new(ShownDealRow {
        signer_did: opened.signer_did,
        agreement: view.deal.agreement.clone(),
        record_id: opened.record_id,
        signed_at_secs: opened.issued_at_secs,
        arrived_at_secs: card.now,
        view,
    })))
}

fn open_standing(card: &Arrived<'_>) -> Result<Shown, CheckError> {
    let opened = check::open_standing_card(card.envelope, card.conversation, card.now)?;
    let payload = opened.payload;
    Ok(Shown::Standing(StandingRow {
        signer_did: opened.signer_did,
        record_id: opened.record_id,
        signed_at_secs: opened.issued_at_secs,
        arrived_at_secs: card.now,
        first_agreement_at_secs: payload.first_agreement_at_secs,
        agreements: payload.agreements,
        distinct_counterparties: payload.distinct_counterparties,
        outstanding: payload.outstanding,
    }))
}

impl Shown {
    fn signed_by(&self) -> (String, String) {
        match self {
            Self::Deal(row) => (row.signer_did.clone(), row.record_id.clone()),
            Self::Standing(row) => (row.signer_did.clone(), row.record_id.clone()),
        }
    }
}

/// Keeps the record unless the node holds one that was signed later, and then
/// removes what is over a limit.
async fn keep<H: AppHost>(host: &H, shown: Shown) -> Result<(), String> {
    match shown {
        Shown::Deal(row) => keep_deal(host, &row).await,
        Shown::Standing(row) => keep_standing(host, &row).await,
    }
}

async fn keep_deal<H: AppHost>(host: &H, row: &ShownDealRow) -> Result<(), String> {
    let id = deal_row_id(&row.signer_did, &row.agreement);
    let held: Option<ShownDealRow> = get_row(host, SHOWN_DEALS, &id).await?;
    if held.is_some_and(|h| h.record_id == row.record_id || h.signed_at_secs >= row.signed_at_secs)
    {
        return Ok(());
    }
    put_row(host, SHOWN_DEALS, &id, row).await?;
    store::trim_deals(host, &row.signer_did).await
}

async fn keep_standing<H: AppHost>(host: &H, row: &StandingRow) -> Result<(), String> {
    let held: Option<StandingRow> = get_row(host, STANDING_CARDS, &row.signer_did).await?;
    if held.is_some_and(|h| h.record_id == row.record_id || h.signed_at_secs >= row.signed_at_secs)
    {
        return Ok(());
    }
    put_row(host, STANDING_CARDS, &row.signer_did, row).await?;
    store::trim_standing(host).await
}
