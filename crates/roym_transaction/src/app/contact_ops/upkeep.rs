//! What `transaction.drive` does about questions that are over: it takes back
//! the cards that never went, and after a long time it removes the rows.

use serde::{Deserialize, de::DeserializeOwned};
use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    conversation::StoredState,
    method::{SiblingError, call_sibling},
    paging, services,
};

use super::store::{self, ANSWERS, OwnCard, RECEIVED, ReceivedRow, SENT, SentRow, received_id};
use crate::app::{delete_row, put_row, show_ops::store as shown_store};

/// The most cards that one run asks the chat about.
const MAX_CARDS_PER_RUN: usize = 20;
/// The most old questions that one run removes.
const MAX_REMOVED_PER_RUN: usize = 20;
/// How long a question and its answers stay after it expired.
const KEEP_SECS: u64 = 90 * 86_400;
const INTERNAL_ERROR: i64 = -32603;

/// A failure is a warning and stops nothing else. The next run tries again.
pub(crate) async fn run<H: AppHost>(host: &H, now: u64, warnings: &mut Vec<String>) {
    let mut budget = MAX_CARDS_PER_RUN;
    if let Err(e) = take_back(host, now, &mut budget, warnings).await {
        warnings.push(format!("contact cards not taken back: {e}"));
    }
    if let Err(e) = remove_old(host, now).await {
        warnings.push(format!("old contact questions not removed: {e}"));
    }
    if let Err(e) = shown_store::remove_old(host, now).await {
        warnings.push(format!("old shown records not removed: {e}"));
    }
}

/// A question that expired and may still have a card that waits.
enum Expired {
    Sent(SentRow),
    Received(ReceivedRow),
}

impl Expired {
    fn expires_at_secs(&self) -> u64 {
        match self {
            Self::Sent(row) => row.expires_at_secs,
            Self::Received(row) => row.expires_at_secs,
        }
    }

    /// The cards that this node sent for the question.
    fn cards(&mut self) -> Vec<&mut OwnCard> {
        match self {
            Self::Sent(row) => row.own_cards.iter_mut().collect(),
            Self::Received(row) => row.items.iter_mut().filter_map(|i| i.card.as_mut()).collect(),
        }
    }

    /// Marks the row when no card is left to look at, and stores it.
    async fn save<H: AppHost>(&mut self, host: &H) -> Result<(), String> {
        let done = self.cards().iter().all(|card| card.checked);
        match self {
            Self::Sent(row) => {
                row.cards_done = done;
                put_row(host, SENT, &row.question_id, row).await
            }
            Self::Received(row) => {
                row.cards_done = done;
                let id = received_id(&row.asker_did, &row.question_id);
                put_row(host, RECEIVED, &id, row).await
            }
        }
    }
}

async fn take_back<H: AppHost>(
    host: &H,
    now: u64,
    budget: &mut usize,
    warnings: &mut Vec<String>,
) -> Result<(), String> {
    let filter = json!({ "cards_done": false, "expires_at_secs": { "$lt": now } }).to_string();
    let sent: Vec<SentRow> = paging::query_all(host, SENT, Some(filter.clone())).await?;
    let received: Vec<ReceivedRow> = paging::query_all(host, RECEIVED, Some(filter)).await?;
    let mut rows: Vec<Expired> = sent
        .into_iter()
        .map(Expired::Sent)
        .chain(received.into_iter().map(Expired::Received))
        .collect();
    rows.sort_by_key(Expired::expires_at_secs);
    for mut row in rows {
        if let Err(e) = take_back_row(host, &mut row, budget).await {
            warnings.push(format!("a contact card was not taken back: {e}"));
        }
    }
    Ok(())
}

/// Looks at as many cards of the row as the run still may.
async fn take_back_row<H: AppHost>(
    host: &H,
    row: &mut Expired,
    budget: &mut usize,
) -> Result<(), String> {
    let count = row.cards().len();
    for index in 0..count {
        let message_id = {
            let cards = row.cards();
            let card = &cards[index];
            if card.checked {
                continue;
            }
            card.message_id.clone()
        };
        if *budget == 0 {
            return Ok(());
        }
        *budget -= 1;
        take_back_card(host, &message_id).await?;
        row.cards()[index].checked = true;
        // Stored after each card, so that a stop loses little.
        row.save(host).await?;
    }
    if count == 0 {
        row.save(host).await?;
    }
    Ok(())
}

#[derive(Deserialize)]
struct Delivery {
    state: StoredState,
}

#[derive(Deserialize)]
struct Deleted {}

/// Deletes a card that still waits to go. A delivered card stays, and so does
/// one that the chat no longer knows.
async fn take_back_card<H: AppHost>(host: &H, message_id: &str) -> Result<(), String> {
    let id = json!({ "message_id": message_id });
    let Some(delivery): Option<Delivery> =
        ask_chat(host, "conversation.delivery-status", &id).await?
    else {
        return Ok(());
    };
    if matches!(delivery.state, StoredState::Pending | StoredState::Deposited) {
        let delete = json!({ "message_id": message_id, "ask_peer": false });
        let _: Option<Deleted> = ask_chat(host, "conversation.delete-message", &delete).await?;
    }
    Ok(())
}

/// `None` when the chat refuses, as it does for a message that is gone.
async fn ask_chat<H: AppHost, O: DeserializeOwned>(
    host: &H,
    method: &str,
    input: &serde_json::Value,
) -> Result<Option<O>, String> {
    match call_sibling(host, services::CONVERSATION, method, input).await {
        Ok(output) => Ok(Some(output)),
        Err(SiblingError::Refused(error)) if error.code != INTERNAL_ERROR => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

async fn remove_old<H: AppHost>(host: &H, now: u64) -> Result<(), String> {
    let floor = now.saturating_sub(KEEP_SECS);
    let filter = json!({ "expires_at_secs": { "$lt": floor } }).to_string();
    let sent: Vec<SentRow> = paging::query_all(host, SENT, Some(filter.clone())).await?;
    let mut left = MAX_REMOVED_PER_RUN;
    for row in sent.iter().take(left) {
        remove_answers(host, &row.question_id).await?;
        delete_row(host, SENT, &row.question_id).await?;
    }
    left = left.saturating_sub(sent.len());
    let received: Vec<ReceivedRow> = paging::query_all(host, RECEIVED, Some(filter)).await?;
    for row in received.iter().take(left) {
        delete_row(host, RECEIVED, &received_id(&row.asker_did, &row.question_id)).await?;
    }
    Ok(())
}

async fn remove_answers<H: AppHost>(host: &H, question_id: &str) -> Result<(), String> {
    for answer in store::answers_of(host, question_id).await? {
        delete_row(host, ANSWERS, &answer.id()).await?;
    }
    Ok(())
}
