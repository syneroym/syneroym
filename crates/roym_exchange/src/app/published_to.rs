//! Client-half record of each exchange an intent was published to, and the
//! withdrawal state of an exchange that still has to take a withdrawn version.

use serde::{Deserialize, Serialize};
use serde_json::json;
use syneroym_app_host::{AppDataLayer, AppHost, types::data_layer::IndexType};
use syneroym_roym_core::{
    envelope::Response,
    intent::{IntentKind, IntentStatus},
    method::Reply,
    paging, store,
};

use super::{PUBLISHED_TO, idx};

pub(crate) const MAX_PUBLISHED_TO_PER_INTENT: usize = 16;
pub(crate) const WITHDRAWN_ROW_KEEP_SECS: u64 = 30 * 86_400;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct PublishedToWithdrawal {
    pub(crate) record_id: String,
    pub(crate) key: String,
    pub(crate) queued_at_secs: u64,
    #[serde(default)]
    pub(crate) tries: u32,
    #[serde(default)]
    pub(crate) stopped: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct PublishedToRow {
    pub(crate) intent_id: String,
    pub(crate) address: String,
    #[serde(default)]
    pub(crate) kind: IntentKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) closes_at_secs: Option<u64>,
    pub(crate) record_id: String,
    pub(crate) published_at_secs: u64,
    #[serde(default)]
    pub(crate) checked_at_secs: u64,
    #[serde(default)]
    pub(crate) withdrawn: bool,
    #[serde(default)]
    pub(crate) done: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) withdrawal: Option<PublishedToWithdrawal>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PublishedToInput {
    pub intent_id: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct PublishedToWithdrawalView {
    pub record_id: String,
    pub tries: u32,
    pub stopped: bool,
}

#[derive(Debug, Serialize)]
pub(crate) struct PublishedToView {
    pub address: String,
    pub record_id: String,
    pub published_at_secs: u64,
    pub withdrawn: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub withdrawal: Option<PublishedToWithdrawalView>,
}

#[derive(Debug, Serialize)]
pub(crate) struct PublishedToOutput {
    pub rows: Vec<PublishedToView>,
}

pub(crate) fn row_key(intent_id: &str, address: &str) -> String {
    format!("{intent_id}|{address}")
}

pub(crate) async fn ensure_collection<H: AppHost>(host: &H) -> Result<(), String> {
    store::ensure_coll(
        host,
        PUBLISHED_TO,
        &[
            idx("intent_id", IndexType::String),
            idx("kind", IndexType::String),
            idx("withdrawn", IndexType::Boolean),
            idx("done", IndexType::Boolean),
        ],
    )
    .await
}

pub(crate) async fn rows_for_intent<H: AppHost>(
    host: &H,
    intent_id: &str,
) -> Result<Vec<PublishedToRow>, String> {
    ensure_collection(host).await?;
    let filter = json!({ "intent_id": intent_id }).to_string();
    let mut rows: Vec<PublishedToRow> = paging::query_all(host, PUBLISHED_TO, Some(filter)).await?;
    rows.sort_by(|a, b| a.address.cmp(&b.address));
    Ok(rows)
}

pub(crate) async fn check_cap<H: AppHost>(
    host: &H,
    intent_id: &str,
    address: &str,
) -> Result<(), Response> {
    let rows = rows_for_intent(host, intent_id).await.map_err(Response::internal_error)?;
    if !rows.iter().any(|row| row.address == address) && rows.len() >= MAX_PUBLISHED_TO_PER_INTENT {
        return Err(Response::invalid_params(format!(
            "at most {MAX_PUBLISHED_TO_PER_INTENT} exchanges may receive one intent"
        ))
        .with_data(json!({ "code": "published-to-limit" })));
    }
    Ok(())
}

pub(crate) struct PublishedToEntry<'a> {
    pub(crate) intent_id: &'a str,
    pub(crate) address: &'a str,
    pub(crate) kind: IntentKind,
    pub(crate) closes_at_secs: Option<u64>,
    pub(crate) record_id: &'a str,
    pub(crate) status: IntentStatus,
    pub(crate) now: u64,
}

pub(crate) async fn record_publish<H: AppHost>(
    host: &H,
    entry: PublishedToEntry<'_>,
) -> Result<(), String> {
    ensure_collection(host).await?;
    let key = row_key(entry.intent_id, entry.address);
    let existing: Option<PublishedToRow> = store::get_json(host, PUBLISHED_TO, &key).await?;
    let withdrawn = entry.status == IntentStatus::Withdrawn;
    let row = PublishedToRow {
        intent_id: entry.intent_id.to_string(),
        address: entry.address.to_string(),
        kind: entry.kind,
        closes_at_secs: entry.closes_at_secs,
        record_id: entry.record_id.to_string(),
        published_at_secs: entry.now,
        checked_at_secs: existing.as_ref().map_or(0, |row| row.checked_at_secs),
        withdrawn,
        done: false,
        withdrawal: None,
    };
    store::put_json(host, PUBLISHED_TO, &key, &row).await
}

/// Live want rows: kind want, withdrawn false, done false. The caller sorts
/// by `checked_at_secs` oldest first, then `published_at_secs`.
pub(crate) async fn live_want_rows<H: AppHost>(
    host: &H,
) -> Result<Vec<(String, PublishedToRow)>, String> {
    ensure_collection(host).await?;
    let filter = json!({
        "kind": "want",
        "withdrawn": false,
        "done": false,
    })
    .to_string();
    let mut rows =
        paging::query_all_with_ids::<H, PublishedToRow>(host, PUBLISHED_TO, Some(filter)).await?;
    rows.sort_by(|a, b| {
        a.1.checked_at_secs
            .cmp(&b.1.checked_at_secs)
            .then_with(|| a.1.published_at_secs.cmp(&b.1.published_at_secs))
            .then_with(|| a.0.cmp(&b.0))
    });
    Ok(rows)
}

pub(crate) async fn store_row<H: AppHost>(host: &H, row: &PublishedToRow) -> Result<(), String> {
    ensure_collection(host).await?;
    store::put_json(host, PUBLISHED_TO, &row_key(&row.intent_id, &row.address), row).await
}

pub(crate) async fn prune_withdrawn_wants<H: AppHost>(host: &H, now: u64) -> Result<(), String> {
    ensure_collection(host).await?;
    let floor = now.saturating_sub(WITHDRAWN_ROW_KEEP_SECS);
    let filter = json!({
        "$and": [
            { "kind": "want" },
            { "withdrawn": true },
            { "published_at_secs": { "$lte": floor } },
        ]
    })
    .to_string();
    AppDataLayer::delete_many(host, PUBLISHED_TO.to_string(), filter)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

pub(crate) async fn published_to<H: AppHost>(
    host: &H,
    input: PublishedToInput,
) -> Reply<PublishedToOutput> {
    let rows = rows_for_intent(host, &input.intent_id).await.map_err(Response::internal_error)?;
    let rows = rows
        .into_iter()
        .map(|row| PublishedToView {
            address: row.address,
            record_id: row.record_id,
            published_at_secs: row.published_at_secs,
            withdrawn: row.withdrawn,
            withdrawal: row.withdrawal.map(|w| PublishedToWithdrawalView {
                record_id: w.record_id,
                tries: w.tries,
                stopped: w.stopped,
            }),
        })
        .collect();
    Ok(PublishedToOutput { rows })
}
