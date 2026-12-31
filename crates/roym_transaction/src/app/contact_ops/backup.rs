//! The contact question sections of a backup.
//!
//! No section holds the signed text of an answer, or the checked view of one:
//! an export is one answer of bounded size. The row of a sent question keeps
//! which parts arrived, so a restored node can say that an answer came.

use std::cmp::Reverse;

use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    envelope::Response,
    paging,
    reputation::contact::{MAX_ANSWER_PARTS, ReputationQuestionPayload, is_question_id},
};

use super::{
    settings::{SETTINGS_ROW, SettingsRow},
    store::{RECEIVED, ReceivedRow, ReceivedState, SENT, SETTINGS, SentRow, received_id},
};
use crate::app::{put_row, refusal::refusal};

/// The most rows of one kind that a backup holds.
pub(crate) const MAX_EXPORTED: usize = 100;

pub(crate) struct Rows {
    pub(crate) sent: Vec<Value>,
    pub(crate) received: Vec<Value>,
    pub(crate) settings: Vec<Value>,
}

pub(crate) async fn export_rows<H: AppHost>(host: &H, now: u64) -> Result<Rows, String> {
    let mut sent: Vec<SentRow> = paging::query_all(host, SENT, None).await?;
    sent.sort_by_key(|row| Reverse(row.asked_at_secs));
    let mut received: Vec<ReceivedRow> = paging::query_all(host, RECEIVED, None).await?;
    received.retain(|row| row.expires_at_secs > now);
    // A question that the owner can still answer is never pushed out by one
    // that needs nothing more.
    received.sort_by_key(|row| (!is_open(row.state), Reverse(row.received_at_secs)));
    let settings: Vec<SettingsRow> = paging::query_all(host, SETTINGS, None).await?;
    Ok(Rows {
        sent: exported(&sent, |row| row.question_id.clone()),
        received: exported(&received, |row| received_id(&row.asker_did, &row.question_id)),
        settings: exported(&settings, |_| SETTINGS_ROW.to_string()),
    })
}

fn is_open(state: ReceivedState) -> bool {
    matches!(state, ReceivedState::Waiting | ReceivedState::Begun)
}

fn exported<T: Serialize>(rows: &[T], id: impl Fn(&T) -> String) -> Vec<Value> {
    rows.iter().take(MAX_EXPORTED).map(|row| json!({ "id": id(row), "payload": row })).collect()
}

pub(crate) struct Validated {
    sent: Vec<SentRow>,
    received: Vec<ReceivedRow>,
    settings: Option<SettingsRow>,
}

/// Checks every row before anything is written.
pub(crate) fn validate_sections(
    sent: &[Value],
    received: &[Value],
    settings: &[Value],
) -> Result<Validated, Response> {
    if sent.len() > MAX_EXPORTED || received.len() > MAX_EXPORTED || settings.len() > 1 {
        return Err(bad_row());
    }
    Ok(Validated {
        sent: sent.iter().map(sent_row).collect::<Result<_, _>>()?,
        received: received.iter().map(received_row).collect::<Result<_, _>>()?,
        settings: settings.first().map(settings_row).transpose()?,
    })
}

fn bad_row() -> Response {
    refusal("bad-contact-row")
}

fn payload<T: DeserializeOwned>(row: &Value) -> Result<T, Response> {
    serde_json::from_value(row["payload"].clone()).map_err(|_| bad_row())
}

fn sent_row(value: &Value) -> Result<SentRow, Response> {
    let row: SentRow = payload(value)?;
    let parts = 1..=MAX_ANSWER_PARTS;
    let good = value["id"].as_str() == Some(row.question_id.as_str())
        && is_question_id(&row.question_id)
        && row.arrived.len() <= MAX_ANSWER_PARTS as usize
        && row.arrived.iter().all(|part| parts.contains(part))
        && row.of.is_none_or(|of| parts.contains(&of))
        && row.own_cards.len() <= MAX_ANSWER_PARTS as usize;
    good.then_some(row).ok_or_else(bad_row)
}

fn received_row(value: &Value) -> Result<ReceivedRow, Response> {
    let row: ReceivedRow = payload(value)?;
    let id = received_id(&row.asker_did, &row.question_id);
    let good = value["id"].as_str() == Some(id.as_str())
        && has_question_form(&row)
        && has_sound_parts(&row)
        && state_fits(&row);
    good.then_some(row).ok_or_else(bad_row)
}

/// The same rule as for a question that arrives.
fn has_question_form(row: &ReceivedRow) -> bool {
    let question = ReputationQuestionPayload {
        question_id: row.question_id.clone(),
        conversation: row.conversation.clone(),
        salt: row.salt.clone(),
        subject_hash: row.subject_hash.clone(),
        expires_at_secs: row.expires_at_secs,
    };
    question.is_well_formed()
}

/// The first noted item fixes the number of cards, and each item has a part of
/// its own up to it.
fn has_sound_parts(row: &ReceivedRow) -> bool {
    let Some(of) = row.of else { return row.items.is_empty() };
    let own_part = |part: u32| {
        (1..=of).contains(&part) && row.items.iter().filter(|item| item.part == part).count() == 1
    };
    (1..=MAX_ANSWER_PARTS).contains(&of)
        && !row.items.is_empty()
        && row.items.len() <= of as usize
        && row.items.iter().all(|item| own_part(item.part))
}

fn state_fits(row: &ReceivedRow) -> bool {
    let named = row.subject_did.is_some();
    let sent = row.items.iter().filter(|item| item.card.is_some()).count();
    match row.state {
        ReceivedState::Waiting => named && row.items.is_empty(),
        ReceivedState::NoMatch | ReceivedState::AboutTheAsker => !named && row.items.is_empty(),
        ReceivedState::Begun => named && !row.items.is_empty(),
        ReceivedState::Answered => named && row.of == Some(sent as u32),
        ReceivedState::Declined => named,
    }
}

fn settings_row(value: &Value) -> Result<SettingsRow, Response> {
    if value["id"].as_str() != Some(SETTINGS_ROW) {
        return Err(bad_row());
    }
    payload(value)
}

pub(crate) async fn write_rows<H: AppHost>(host: &H, rows: &Validated) -> Result<(), Response> {
    for row in &rows.sent {
        put_row(host, SENT, &row.question_id, row).await.map_err(Response::internal_error)?;
    }
    for row in &rows.received {
        let id = received_id(&row.asker_did, &row.question_id);
        put_row(host, RECEIVED, &id, row).await.map_err(Response::internal_error)?;
    }
    if let Some(settings) = &rows.settings {
        put_row(host, SETTINGS, SETTINGS_ROW, settings).await.map_err(Response::internal_error)?;
    }
    Ok(())
}
