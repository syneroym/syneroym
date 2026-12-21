//! Matching counters, kept in one node-local `node_state` row.

use syneroym_app_host::{AppDataLayer, AppHost, types::data_layer::DataLayerError};
use syneroym_roym_core::method::exchange::MatchingCounts;

use super::{NODE_STATE, ensure_coll, put_json};

const COUNTS_KEY: &str = "matching_counts";

pub(in crate::app) async fn load<H: AppHost>(host: &H) -> Result<MatchingCounts, String> {
    match AppDataLayer::get(host, NODE_STATE.to_string(), COUNTS_KEY.to_string()).await {
        Ok(Some(row)) => {
            let row =
                serde_json::from_slice::<CountsRow>(&row.payload).map_err(|e| e.to_string())?;
            Ok(row.counts)
        }
        Ok(None) | Err(DataLayerError::CollectionNotFound) => Ok(MatchingCounts::default()),
        Err(e) => Err(e.to_string()),
    }
}

pub(in crate::app) async fn save<H: AppHost>(
    host: &H,
    counts: &MatchingCounts,
) -> Result<(), String> {
    ensure_coll(host, NODE_STATE, &[]).await?;
    put_json(host, NODE_STATE, COUNTS_KEY, &CountsRow { counts: *counts }).await
}

#[derive(serde::Serialize, serde::Deserialize)]
struct CountsRow {
    #[serde(flatten)]
    counts: MatchingCounts,
}
