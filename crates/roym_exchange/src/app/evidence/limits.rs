//! How many records an exchange takes: a full store, the writes of one day,
//! and the rule that only members may publish.

use serde_json::json;
use syneroym_app_host::{AppDataLayer, AppHost, types::data_layer::SqlValue};
use syneroym_roym_core::{
    envelope::Response,
    method::exchange::ExchangeSettings,
    wire_slot::{self, Window},
};

use super::{
    super::{
        WIRE_SLOT_STORE,
        status_cache::{self, CacheRowMap},
    },
    receipts, refused,
};

pub(super) const MAX_EVIDENCE_RECORDS: u64 = 50_000;
pub(super) const DAILY_PER_SIGNER: u64 = 20;
pub(super) const DAILY_ALL: u64 = 2_000;

/// Refuses a new record when the store of its kind is full. A full store never
/// removes an old record to make room.
pub(super) async fn require_room<H: AppHost>(host: &H, collection: &str) -> Result<(), Response> {
    let pipeline = json!({
        "$match": { "removed": 0 },
        "$group": { "_id": null, "n": { "$sum": 1 } },
    });
    let held = AppDataLayer::aggregate(host, collection.to_string(), pipeline.to_string())
        .await
        .map_err(|e| Response::internal_error(e.to_string()))?;
    let held = match held.rows.first().and_then(|row| row.first()) {
        Some(SqlValue::Integer(n)) => u64::try_from(*n).unwrap_or(0),
        _ => 0,
    };
    if held >= MAX_EVIDENCE_RECORDS {
        return Err(refused("store-full"));
    }
    Ok(())
}

/// Counts one accepted write of `signer` against the day. An exchange that
/// cannot sign refuses before it counts, so a sender who tries again keeps its
/// day. The keys carry the DID itself: a shared slot would let one writer use
/// up another's day.
pub(super) async fn take_daily<H: AppHost>(
    host: &H,
    signer: &str,
    now: u64,
) -> Result<(), Response> {
    receipts::require_signing(host, now).await?;
    let own = format!("day:evidence:{signer}");
    for (key, limit) in [(own.as_str(), DAILY_PER_SIGNER), ("day:evidence-all", DAILY_ALL)] {
        wire_slot::bump(host, WIRE_SLOT_STORE, key, now, limit, Window::Day).await.map_err(
            |e| {
                if wire_slot::is_rate_limited(&e) { refused("rate-limited") } else { e }
            },
        )?;
    }
    Ok(())
}

/// Reads the cached membership rows only: a write asks no authority over the
/// network.
pub(super) async fn require_member<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    publisher: &str,
    now: u64,
) -> Result<(), Response> {
    let views =
        status_cache::load_views(host, settings, now).await.map_err(Response::internal_error)?;
    let mut cache = CacheRowMap::default();
    let pairs =
        status_cache::valid_pairs_for(host, &settings.policy, &views, publisher, now, &mut cache)
            .await
            .map_err(Response::internal_error)?;
    if pairs.is_empty() {
        return Err(refused("members-only"));
    }
    Ok(())
}
