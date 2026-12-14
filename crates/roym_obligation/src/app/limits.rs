//! The per-caller slot, the node-wide junk counter and the send pacing.

use hmac::{Hmac, Mac};
use sha2::Sha256;
use syneroym_app_host::{AppDataLayer, AppHost, AppSigning};
use syneroym_roym_core::{backup, envelope::Response, paging};

use super::store::{
    self, COUNTERS, CounterRow, SALT_ID, SaltRow, counter_key, ensure_counters, ensure_settings,
};
use crate::app::refused;

/// Calls an hour one slot allows.
pub(crate) const SLOT_LIMIT: u64 = 60;
/// Slots per hour bucket. A caller DID costs nothing, so the limit counts in
/// a fixed table rather than one row per caller.
pub(crate) const SLOT_COUNT: u64 = 4_096;
/// Junk calls an hour, for the whole node whatever the caller.
pub(crate) const JUNK_LIMIT: u64 = 100;
/// Calls the drive sends an hour to one obligation address, below a
/// receiver's slot limit.
pub(crate) const SEND_LIMIT: u64 = 30;

pub(crate) const BUCKET_SECS: u64 = 3_600;
pub(crate) const DAY_BUCKET_SECS: u64 = 86_400;
/// Maximum coded declines signed for one EEP version in a UTC day.
pub(crate) const DECLINE_DAY_LIMIT: u64 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Window {
    Hour,
    Day,
}

impl Window {
    fn secs(self) -> u64 {
        match self {
            Self::Hour => BUCKET_SECS,
            Self::Day => DAY_BUCKET_SECS,
        }
    }
}

/// The node salt: 32 random bytes from the host's only secure source, made
/// once and kept. A restore draws a new one, which only reshuffles the
/// slots. A race loser reads the winner's row.
pub(crate) async fn salt<H: AppHost>(host: &H) -> Result<Vec<u8>, Response> {
    ensure_settings(host).await.map_err(Response::internal_error)?;
    if let Some(row) = store::get_row::<H, SaltRow>(host, store::SETTINGS, SALT_ID)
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
    let payload = store::row_bytes(&row).map_err(Response::internal_error)?;
    let clash = store::create_rows(host, store::SETTINGS, vec![(SALT_ID.to_string(), payload)])
        .await
        .map_err(Response::internal_error)?;
    if clash.is_none() {
        return Ok(bytes);
    }
    let row = store::get_row::<H, SaltRow>(host, store::SETTINGS, SALT_ID)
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
pub(crate) fn slot(salt: &[u8], caller_did: &str) -> u16 {
    // HMAC accepts a key of any length, so this cannot fail; a zero-byte
    // salt still gives a stable slot.
    let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(salt) else { return 0 };
    mac.update(caller_did.as_bytes());
    let bytes = mac.finalize().into_bytes();
    let value = u16::from_be_bytes([bytes[0], bytes[1]]);
    (u64::from(value) % SLOT_COUNT) as u16
}

/// Counts one call in its slot. Over the limit answers `rate-limited`.
pub(crate) async fn take_slot<H: AppHost>(
    host: &H,
    caller_did: &str,
    now: u64,
) -> Result<(), Response> {
    let salt = salt(host).await?;
    let key = format!("slot:{}", slot(&salt, caller_did));
    bump(host, &key, now, SLOT_LIMIT, Window::Hour).await
}

/// Counts one junk call. Over the limit answers `rate-limited`.
pub(crate) async fn take_junk<H: AppHost>(host: &H, now: u64) -> Result<(), Response> {
    bump(host, "junk", now, JUNK_LIMIT, Window::Hour).await
}

/// Counts one `obligation.holdings` answer per holder DID per hour. Over the
/// limit answers `rate-limited`.
pub(crate) async fn take_holdings_hour<H: AppHost>(
    host: &H,
    holder_did: &str,
    now: u64,
) -> Result<(), Response> {
    bump(host, &format!("holdings:{holder_did}"), now, 1, Window::Hour).await
}

/// Counts one coded decline for one EEP version today. Over the limit
/// answers `decline-cap`.
pub(crate) async fn take_decline_day<H: AppHost>(
    host: &H,
    eep_id: &str,
    version: u32,
    now: u64,
) -> Result<(), Response> {
    let key = format!("day:decline:{eep_id}:{version}");
    match bump(host, &key, now, DECLINE_DAY_LIMIT, Window::Day).await {
        Err(resp) if is_rate_limited(&resp) => Err(refused("decline-cap")),
        other => other,
    }
}

/// Counts one send to one target address. `Ok(false)` means the hourly
/// pace is full, so the drive leaves the row for a later pass.
pub(crate) async fn take_send<H: AppHost>(
    host: &H,
    target: &str,
    now: u64,
) -> Result<bool, Response> {
    let key = format!("send:{target}");
    match bump(host, &key, now, SEND_LIMIT, Window::Hour).await {
        Ok(()) => Ok(true),
        Err(resp) if is_rate_limited(&resp) => Ok(false),
        Err(resp) => Err(resp),
    }
}

fn is_rate_limited(resp: &Response) -> bool {
    resp.error.as_ref().is_some_and(|e| e.message == "rate-limited")
}

/// Reads the counter, then writes `n + 1`. Two racing calls can both pass at
/// the edge; the limits bound work, not exact rates, so no fence is needed.
pub(crate) async fn bump<H: AppHost>(
    host: &H,
    key: &str,
    now: u64,
    limit: u64,
    window: Window,
) -> Result<(), Response> {
    ensure_counters(host).await.map_err(Response::internal_error)?;
    let bucket = now / window.secs();
    let row_id = counter_key(key, bucket);
    let current = store::get_row::<H, CounterRow>(host, COUNTERS, &row_id)
        .await
        .map_err(Response::internal_error)?
        .map_or(0, |row| row.n);
    if current >= limit {
        return Err(refused("rate-limited"));
    }
    let row = CounterRow { n: current.saturating_add(1) };
    store::put_row(host, COUNTERS, &row_id, &row).await.map_err(Response::internal_error)
}

/// Deletes every counter row of a bucket older than the current one, at most
/// `max` rows per run, and answers how many it deleted.
pub(crate) async fn delete_old_counters<H: AppHost>(
    host: &H,
    now: u64,
    max: usize,
) -> Result<u32, Response> {
    ensure_counters(host).await.map_err(Response::internal_error)?;
    let ids: Vec<String> = paging::filter_map(host, COUNTERS, None, |row| Some(row.id))
        .await
        .map_err(Response::internal_error)?;
    let mut deleted = 0u32;
    for id in ids {
        if deleted as usize >= max {
            break;
        }
        let Some(old_bucket) = id.rsplit(':').next().and_then(|b| b.parse::<u64>().ok()) else {
            continue;
        };
        let window = if id.starts_with("count:day:") { Window::Day } else { Window::Hour };
        if old_bucket >= now / window.secs() {
            continue;
        }
        AppDataLayer::delete(host, COUNTERS.to_string(), id)
            .await
            .map_err(|e| Response::internal_error(e.to_string()))?;
        deleted += 1;
    }
    Ok(deleted)
}

#[cfg(test)]
mod tests;
