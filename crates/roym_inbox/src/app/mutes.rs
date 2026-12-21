//! `inbox.mute`, `inbox.unmute` and `inbox.mutes`.

use serde::{Deserialize, Serialize};
use syneroym_app_host::{AppDataLayer, AppHost, types::data_layer::DataLayerError};
use syneroym_roym_core::{
    clock,
    envelope::Response,
    method::{
        NoParams, Reply,
        inbox::{MuteInput, MutesOutput, OkOutput},
    },
    paging, store,
};

use super::{MUTES, ensure_mutes};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct MuteRow {
    intent_id: String,
    muted_at_secs: u64,
}

pub(crate) async fn is_muted<H: AppHost>(host: &H, intent_id: &str) -> Result<bool, String> {
    match AppDataLayer::get(host, MUTES.to_string(), intent_id.to_string()).await {
        Ok(row) => Ok(row.is_some()),
        Err(DataLayerError::CollectionNotFound) => Ok(false),
        Err(e) => Err(e.to_string()),
    }
}

pub(crate) async fn mute<H: AppHost>(host: &H, input: MuteInput) -> Reply<OkOutput> {
    ensure_mutes(host).await.map_err(Response::internal_error)?;
    let row = MuteRow { intent_id: input.intent_id.clone(), muted_at_secs: clock::now_secs() };
    store::put_json(host, MUTES, &input.intent_id, &row).await.map_err(Response::internal_error)?;
    Ok(OkOutput {})
}

pub(crate) async fn unmute<H: AppHost>(host: &H, input: MuteInput) -> Reply<OkOutput> {
    ensure_mutes(host).await.map_err(Response::internal_error)?;
    AppDataLayer::delete(host, MUTES.to_string(), input.intent_id)
        .await
        .map_err(|e| Response::internal_error(e.to_string()))?;
    Ok(OkOutput {})
}

pub(crate) async fn mutes<H: AppHost>(host: &H, _: NoParams) -> Reply<MutesOutput> {
    ensure_mutes(host).await.map_err(Response::internal_error)?;
    let rows: Vec<MuteRow> =
        paging::query_all(host, MUTES, None).await.map_err(Response::internal_error)?;
    let mut mutes: Vec<String> = rows.into_iter().map(|row| row.intent_id).collect();
    mutes.sort();
    Ok(MutesOutput { mutes })
}

#[cfg(test)]
mod tests;
