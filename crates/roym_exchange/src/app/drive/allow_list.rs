//! Pushes this node's allow-list to its `inbox`: the sources the person
//! searches plus every exchange a live publication went to.

use serde::{Deserialize, Serialize};
use serde_json::json;
use syneroym_app_host::{AppDataLayer, AppHost, types::data_layer::DataLayerError};
use syneroym_roym_core::{
    image::sha256_hex,
    method::{
        SiblingError, call_sibling,
        inbox::{MAX_ALLOWED_EXCHANGES, OkOutput, SetAllowedInput},
    },
    paging, services,
};

use super::super::{
    NODE_STATE, PUBLISHED_TO, SOURCES, ensure_coll, published_to, published_to::PublishedToRow,
    put_json,
};

const ALLOW_STATE_KEY: &str = "inbox_allow_list";
const PUSH_INTERVAL_SECS: u64 = 3_600;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct AllowState {
    digest: String,
    pushed_at_secs: u64,
}

/// Builds the list: source DIDs sorted, then the distinct exchange addresses
/// of live `published_to` rows sorted; `extra` is added among the published
/// addresses before the cap, so a new publish target is never cut off.
pub(in crate::app) async fn build_list<H: AppHost>(
    host: &H,
    extra: Option<&str>,
) -> Result<Vec<String>, String> {
    ensure_coll(host, SOURCES, &[]).await?;
    published_to::ensure_collection(host).await?;
    let source_rows: Vec<(String, serde_json::Value)> =
        paging::query_all_with_ids(host, SOURCES, None).await?;
    let mut sources: Vec<String> = source_rows.into_iter().map(|(id, _)| id).collect();
    sources.sort();
    sources.dedup();
    let filter = json!({ "withdrawn": false }).to_string();
    let rows: Vec<PublishedToRow> = paging::query_all(host, PUBLISHED_TO, Some(filter)).await?;
    let mut published: Vec<String> = rows.into_iter().map(|row| row.address).collect();
    if let Some(extra) = extra {
        published.push(extra.to_string());
    }
    published.sort();
    published.dedup();
    let mut list = Vec::new();
    for address in sources.into_iter().chain(published) {
        if list.len() >= MAX_ALLOWED_EXCHANGES {
            break;
        }
        if !list.contains(&address) {
            list.push(address);
        }
    }
    Ok(list)
}

/// Pushes the list when its digest changed or an hour passed since the last
/// successful push. A sibling failure is returned for the caller to record
/// as a warning; the marker is not advanced, so the next attempt retries.
pub(in crate::app) async fn push<H: AppHost>(
    host: &H,
    extra: Option<&str>,
    now: u64,
) -> Result<(), String> {
    let list = build_list(host, extra).await?;
    ensure_coll(host, NODE_STATE, &[]).await?;
    let state = load_state(host).await?;
    if list.is_empty() && state.is_none() {
        return Ok(());
    }
    let bytes = serde_json::to_vec(&list).map_err(|e| e.to_string())?;
    let digest = sha256_hex(&bytes);
    if let Some(state) = &state
        && state.digest == digest
        && now.saturating_sub(state.pushed_at_secs) < PUSH_INTERVAL_SECS
    {
        return Ok(());
    }
    let input = SetAllowedInput { exchanges: list };
    match call_sibling::<_, SetAllowedInput, OkOutput>(
        host,
        services::INBOX,
        "inbox.set-allowed",
        &input,
    )
    .await
    {
        Ok(_) => {
            put_json(
                host,
                NODE_STATE,
                ALLOW_STATE_KEY,
                &AllowState { digest, pushed_at_secs: now },
            )
            .await?;
            Ok(())
        }
        Err(SiblingError::Refused(e)) => Err(format!("inbox.set-allowed: {}", e.message)),
        Err(e) => Err(format!("inbox.set-allowed: {e}")),
    }
}

async fn load_state<H: AppHost>(host: &H) -> Result<Option<AllowState>, String> {
    match AppDataLayer::get(host, NODE_STATE.to_string(), ALLOW_STATE_KEY.to_string()).await {
        Ok(Some(row)) => {
            serde_json::from_slice::<AllowState>(&row.payload).map(Some).map_err(|e| e.to_string())
        }
        Ok(None) | Err(DataLayerError::CollectionNotFound) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(test)]
mod tests;
