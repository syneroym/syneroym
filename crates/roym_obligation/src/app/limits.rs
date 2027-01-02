//! The per-caller slot, the node-wide junk counter and the send pacing.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    envelope::Response,
    wire_slot::{self, SlotStore},
};

use super::store::{COUNTERS, SALT_ID, SETTINGS};
use crate::app::refused;

/// Calls an hour one slot allows.
pub(crate) const SLOT_LIMIT: u64 = 60;
/// Slots per hour bucket. A caller DID costs nothing, so the limit counts in
/// a fixed table rather than one row per caller.
#[cfg(test)]
pub(crate) const SLOT_COUNT: u64 = wire_slot::SLOT_COUNT;
/// Junk calls an hour, for the whole node whatever the caller.
pub(crate) const JUNK_LIMIT: u64 = 100;
/// Calls the drive sends an hour to one obligation address, below a
/// receiver's slot limit.
pub(crate) const SEND_LIMIT: u64 = 30;

#[cfg(test)]
pub(crate) const BUCKET_SECS: u64 = wire_slot::HOUR_SECS;
#[cfg(test)]
pub(crate) const DAY_BUCKET_SECS: u64 = wire_slot::DAY_SECS;
/// Maximum coded declines signed for one EEP version in a UTC day.
pub(crate) const DECLINE_DAY_LIMIT: u64 = 5;

pub(crate) use wire_slot::Window;

const STORE: SlotStore = SlotStore { settings: SETTINGS, salt_id: SALT_ID, counters: COUNTERS };

/// The node salt: 32 random bytes from the host's only secure source, made
/// once and kept. A restore draws a new one, which only reshuffles the
/// slots. A race loser reads the winner's row.
#[cfg(test)]
pub(crate) async fn salt<H: AppHost>(host: &H) -> Result<Vec<u8>, Response> {
    wire_slot::salt(host, STORE).await
}

/// The first two bytes of HMAC-SHA256(salt, caller DID), modulo the slot
/// count. The salt is secret, so a caller cannot choose another's slot.
#[cfg(test)]
#[must_use]
pub(crate) fn slot(salt: &[u8], caller_did: &str) -> u16 {
    wire_slot::slot(salt, caller_did)
}

/// Counts one call in its slot. Over the limit answers `rate-limited`.
pub(crate) async fn take_slot<H: AppHost>(
    host: &H,
    caller_did: &str,
    now: u64,
) -> Result<(), Response> {
    wire_slot::take_slot(host, STORE, caller_did, SLOT_LIMIT, now).await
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

/// Counts one reissue for one EEP today. Over the limit answers
/// `rate-limited`, which the caller maps to `retry-later`.
pub(crate) async fn take_reissue_day<H: AppHost>(
    host: &H,
    eep_id: &str,
    now: u64,
) -> Result<(), Response> {
    let key = format!("day:reissue:{eep_id}");
    bump(host, &key, now, 5, Window::Day).await
}

/// Counts one version-unknown refusal for one EEP version today.
pub(crate) async fn take_refusal_day<H: AppHost>(
    host: &H,
    eep_id: &str,
    version: u32,
    now: u64,
) -> Result<(), Response> {
    let key = format!("day:refusal:{eep_id}:{version}");
    bump(host, &key, now, 5, Window::Day).await
}

/// Remaining version refusals for one EEP version today.
pub(crate) async fn refusal_day_left<H: AppHost>(
    host: &H,
    eep_id: &str,
    version: u32,
    now: u64,
) -> Result<u64, Response> {
    let key = format!("day:refusal:{eep_id}:{version}");
    day_left(host, &key, 5, now).await
}

/// Remaining coded declines for one EEP version today.
pub(crate) async fn decline_day_left<H: AppHost>(
    host: &H,
    eep_id: &str,
    version: u32,
    now: u64,
) -> Result<u64, Response> {
    let key = format!("day:decline:{eep_id}:{version}");
    day_left(host, &key, DECLINE_DAY_LIMIT, now).await
}

async fn day_left<H: AppHost>(host: &H, key: &str, limit: u64, now: u64) -> Result<u64, Response> {
    let count = wire_slot::current_count(host, STORE, key, now, Window::Day).await?;
    Ok(limit.saturating_sub(count))
}

/// Copies the parent's count of the day to a new part's eep id.
pub(crate) async fn copy_reissue_day<H: AppHost>(
    host: &H,
    from_eep_id: &str,
    to_eep_id: &str,
    now: u64,
) {
    let from_key = format!("day:reissue:{from_eep_id}");
    let to_key = format!("day:reissue:{to_eep_id}");
    if let Ok(n) = wire_slot::current_count(host, STORE, &from_key, now, Window::Day).await {
        let _ = wire_slot::set_count(host, STORE, &to_key, now, Window::Day, n).await;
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
    wire_slot::is_rate_limited(resp)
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
    wire_slot::bump(host, STORE, key, now, limit, window).await
}

/// Deletes every counter row of a bucket older than the current one, in
/// bounded pages, at most `max` rows per run, and answers how many it
/// deleted.
pub(crate) async fn delete_old_counters<H: AppHost>(
    host: &H,
    now: u64,
    max: usize,
) -> Result<u32, Response> {
    wire_slot::delete_old_counters(host, STORE, now, max).await
}

#[cfg(test)]
mod tests;
