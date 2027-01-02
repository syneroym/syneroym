//! Per-caller wire slots shared by services that meter verified wire calls.
//! A caller DID maps to one of a fixed number of slots per time bucket by
//! HMAC with a secret node salt.

use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sha2::Sha256;
use syneroym_app_host::{
    AppDataLayer, AppHost, AppSigning,
    types::data_layer::{CollectionSchema, RecordWriteValue},
};

use crate::{backup, envelope::Response, paging};

/// Slots per hour bucket. A caller DID costs nothing, so the limit counts in
/// a fixed table rather than one row per caller.
pub const SLOT_COUNT: u64 = 4_096;
pub const MINUTE_SECS: u64 = 60;
pub const HOUR_SECS: u64 = 3_600;
pub const DAY_SECS: u64 = 86_400;
const PRUNE_AFTER_ID: &str = "prune_after";

/// One limit counter, for one key and one time bucket.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CounterRow {
    pub n: u64,
}

/// The node salt the per-caller slot is keyed with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaltRow {
    pub salt_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct PruneAfterRow {
    after_id: String,
}

/// The collection names one service keeps its salt and counters in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotStore {
    pub settings: &'static str,
    pub salt_id: &'static str,
    pub counters: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Window {
    Minute,
    Hour,
    Day,
}

impl Window {
    fn secs(self) -> u64 {
        match self {
            Self::Minute => MINUTE_SECS,
            Self::Hour => HOUR_SECS,
            Self::Day => DAY_SECS,
        }
    }
}

/// The window a counter row is counted in, read from its id. A key that starts
/// with `day:` or `min:` says so; every other key counts by the hour.
fn window_of(row_id: &str) -> Window {
    if row_id.starts_with("count:day:") {
        Window::Day
    } else if row_id.starts_with("count:min:") {
        Window::Minute
    } else {
        Window::Hour
    }
}

async fn ensure<H: AppHost>(host: &H, collection: &str) -> Result<(), String> {
    AppDataLayer::create_collection(
        host,
        CollectionSchema {
            name: collection.to_string(),
            indexes: Vec::new(),
            text_fields: Vec::new(),
        },
    )
    .await
    .map_err(|e| e.to_string())
}

/// One row as its typed value, or `None` when it does not exist.
pub async fn get_row<H: AppHost, T: DeserializeOwned>(
    host: &H,
    collection: &str,
    id: &str,
) -> Result<Option<T>, String> {
    let row = AppDataLayer::get(host, collection.to_string(), id.to_string())
        .await
        .map_err(|e| e.to_string())?;
    let Some(row) = row else { return Ok(None) };
    serde_json::from_slice(&row.payload).map(Some).map_err(|e| e.to_string())
}

/// Writes rows all-or-nothing. `Ok(Some(id))` is the id of the row that
/// already exists, so the caller lost a race and stores nothing.
pub async fn create_rows<H: AppHost>(
    host: &H,
    collection: &str,
    rows: Vec<(String, Vec<u8>)>,
) -> Result<Option<String>, String> {
    let values = rows.into_iter().map(|(id, payload)| RecordWriteValue { id, payload }).collect();
    AppDataLayer::create(host, collection.to_string(), values).await.map_err(|e| e.to_string())
}

#[must_use]
pub fn counter_key(key: &str, bucket: u64) -> String {
    format!("count:{key}:{bucket}")
}

/// Overwrites one row.
pub async fn put_row<H: AppHost, T: Serialize>(
    host: &H,
    collection: &str,
    id: &str,
    row: &T,
) -> Result<(), String> {
    let payload = serde_json::to_vec(row).map_err(|e| e.to_string())?;
    AppDataLayer::put(
        host,
        collection.to_string(),
        RecordWriteValue { id: id.to_string(), payload },
    )
    .await
    .map_err(|e| e.to_string())
}

/// Serialises one row for [`create_rows`].
pub fn row_bytes<T: Serialize>(row: &T) -> Result<Vec<u8>, String> {
    serde_json::to_vec(row).map_err(|e| e.to_string())
}

/// The node salt: 32 random bytes from the host's only secure source, made
/// once and kept. A restore draws a new one, which only reshuffles the
/// slots. A race loser reads the winner's row.
pub async fn salt<H: AppHost>(host: &H, store: SlotStore) -> Result<Vec<u8>, Response> {
    ensure(host, store.settings).await.map_err(Response::internal_error)?;
    if let Some(row) = get_row::<H, SaltRow>(host, store.settings, store.salt_id)
        .await
        .map_err(Response::internal_error)?
    {
        return decode_salt(&row)
            .ok_or_else(|| Response::internal_error("the salt row is corrupt"));
    }
    let bytes = AppSigning::fresh_salts(host, 2)
        .await
        .map_err(|e| Response::internal_error(e.to_string()))?
        .into_iter()
        .flatten()
        .collect::<Vec<u8>>();
    let row = SaltRow { salt_hex: backup::bytes_to_hex(&bytes) };
    let payload = row_bytes(&row).map_err(Response::internal_error)?;
    let clash = create_rows(host, store.settings, vec![(store.salt_id.to_string(), payload)])
        .await
        .map_err(Response::internal_error)?;
    resolve_salt_create(host, store, bytes, clash).await
}

async fn resolve_salt_create<H: AppHost>(
    host: &H,
    store: SlotStore,
    bytes: Vec<u8>,
    clash: Option<String>,
) -> Result<Vec<u8>, Response> {
    if clash.is_none() {
        return Ok(bytes);
    }
    let row = get_row::<H, SaltRow>(host, store.settings, store.salt_id)
        .await
        .map_err(Response::internal_error)?
        .ok_or_else(|| Response::internal_error("the winning salt row disappeared"))?;
    decode_salt(&row).ok_or_else(|| Response::internal_error("the salt row is corrupt"))
}

fn decode_salt(row: &SaltRow) -> Option<Vec<u8>> {
    backup::bytes_from_hex(&row.salt_hex)
}

/// The first two bytes of HMAC-SHA256(salt, caller DID), modulo the slot
/// count. The salt is secret, so a caller cannot choose another's slot.
#[must_use]
pub fn slot(salt: &[u8], caller_did: &str) -> u16 {
    // HMAC accepts a key of any length, so this cannot fail; a zero-byte
    // salt still gives a stable slot.
    let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(salt) else { return 0 };
    mac.update(caller_did.as_bytes());
    let bytes = mac.finalize().into_bytes();
    let value = u16::from_be_bytes([bytes[0], bytes[1]]);
    (u64::from(value) % SLOT_COUNT) as u16
}

/// Counts one call in its slot. Over the limit answers `rate-limited`.
pub async fn take_slot<H: AppHost>(
    host: &H,
    store: SlotStore,
    caller_did: &str,
    limit: u64,
    now: u64,
) -> Result<(), Response> {
    let salt = salt(host, store).await?;
    let key = format!("slot:{}", slot(&salt, caller_did));
    bump(host, store, &key, now, limit, Window::Hour).await
}

/// Reads the counter, then writes `n + 1`. Two racing calls can both pass at
/// the edge; the limits bound work, not exact rates, so no fence is needed.
pub async fn bump<H: AppHost>(
    host: &H,
    store: SlotStore,
    key: &str,
    now: u64,
    limit: u64,
    window: Window,
) -> Result<(), Response> {
    ensure(host, store.counters).await.map_err(Response::internal_error)?;
    let bucket = now / window.secs();
    let row_id = counter_key(key, bucket);
    let current = get_row::<H, CounterRow>(host, store.counters, &row_id)
        .await
        .map_err(Response::internal_error)?
        .map_or(0, |row| row.n);
    if current >= limit {
        return Err(Response::invalid_params("rate-limited"));
    }
    let row = CounterRow { n: current.saturating_add(1) };
    put_row(host, store.counters, &row_id, &row).await.map_err(Response::internal_error)
}

/// Gives one back a counter [`bump`] took when a send failed before delivery.
/// Keeps the count at zero when the row is already gone.
pub async fn decrement<H: AppHost>(
    host: &H,
    store: SlotStore,
    key: &str,
    now: u64,
    window: Window,
) -> Result<(), Response> {
    let bucket = now / window.secs();
    let row_id = counter_key(key, bucket);
    let Some(current) = get_row::<H, CounterRow>(host, store.counters, &row_id)
        .await
        .map_err(Response::internal_error)?
    else {
        return Ok(());
    };
    if current.n == 0 {
        return Ok(());
    }
    let row = CounterRow { n: current.n.saturating_sub(1) };
    put_row(host, store.counters, &row_id, &row).await.map_err(Response::internal_error)
}

/// Reads the current window's count for a key, zero when no row exists.
pub async fn current_count<H: AppHost>(
    host: &H,
    store: SlotStore,
    key: &str,
    now: u64,
    window: Window,
) -> Result<u64, Response> {
    ensure(host, store.counters).await.map_err(Response::internal_error)?;
    let bucket = now / window.secs();
    let row_id = counter_key(key, bucket);
    Ok(get_row::<H, CounterRow>(host, store.counters, &row_id)
        .await
        .map_err(Response::internal_error)?
        .map_or(0, |row| row.n))
}

/// Writes a count into the current window for a key.
pub async fn set_count<H: AppHost>(
    host: &H,
    store: SlotStore,
    key: &str,
    now: u64,
    window: Window,
    n: u64,
) -> Result<(), Response> {
    ensure(host, store.counters).await.map_err(Response::internal_error)?;
    let bucket = now / window.secs();
    let row_id = counter_key(key, bucket);
    put_row(host, store.counters, &row_id, &CounterRow { n })
        .await
        .map_err(Response::internal_error)
}

/// Whether a response is the shared `rate-limited` refusal.
pub fn is_rate_limited(resp: &Response) -> bool {
    resp.error.as_ref().is_some_and(|e| e.message == "rate-limited")
}

/// Deletes counter rows of buckets older than the current one, in bounded
/// pages, at most `max` rows examined and deleted per run. A run that stops
/// at the cap saves its last examined id in the node-local counters
/// collection, so the next run continues from there instead of rescanning
/// current rows. Answers how many it deleted.
pub async fn delete_old_counters<H: AppHost>(
    host: &H,
    store: SlotStore,
    now: u64,
    max: usize,
) -> Result<u32, Response> {
    ensure(host, store.counters).await.map_err(Response::internal_error)?;
    if max == 0 {
        return Ok(0);
    }
    let start = get_row::<H, PruneAfterRow>(host, store.counters, PRUNE_AFTER_ID)
        .await
        .map_err(Response::internal_error)?
        .map(|row| row.after_id);
    let has_resume = start.is_some();
    let page_size = u32::try_from(max.min(paging::PAGE_SIZE as usize)).unwrap_or(1).max(1);
    let mut pages = paging::Pages::new(host, store.counters, None)
        .with_page_size(page_size)
        .with_start_cursor(start);
    let mut examined = 0usize;
    let mut deleted = 0u32;
    let mut last_seen = None;
    let mut more = false;
    while let Some(rows) = pages.next_page().await.map_err(Response::internal_error)? {
        let remaining = max - examined;
        if rows.len() > remaining {
            more = true;
        }
        for row in rows.into_iter().take(remaining) {
            examined += 1;
            last_seen = Some(row.id.clone());
            let Some(old_bucket) =
                row.id.rsplit(':').next().and_then(|bucket| bucket.parse::<u64>().ok())
            else {
                continue;
            };
            if old_bucket >= now / window_of(&row.id).secs() {
                continue;
            }
            AppDataLayer::delete(host, store.counters.to_string(), row.id)
                .await
                .map_err(|e| Response::internal_error(e.to_string()))?;
            deleted += 1;
        }
        if more || examined >= max {
            if !more && !pages.is_done() {
                more = true;
            }
            break;
        }
    }
    if more {
        if let Some(last) = last_seen {
            put_row(host, store.counters, PRUNE_AFTER_ID, &PruneAfterRow { after_id: last })
                .await
                .map_err(Response::internal_error)?;
        }
    } else if has_resume {
        AppDataLayer::delete(host, store.counters.to_string(), PRUNE_AFTER_ID.to_string())
            .await
            .map_err(|e| Response::internal_error(e.to_string()))?;
    }
    Ok(deleted)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests;
