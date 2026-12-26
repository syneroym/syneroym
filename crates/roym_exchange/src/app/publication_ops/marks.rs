//! Withdrawal marks: an exchange remembers a version it took down so an
//! older active version cannot be replayed after the publication row is gone.

use serde::{Deserialize, Serialize};
use syneroym_app_host::AppHost;
use syneroym_roym_core::envelope::Response;

use crate::app::{WITHDRAWALS, ensure_coll, get_json, put_json};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct WithdrawalMark {
    pub(crate) intent_id: String,
    pub(crate) record_id: String,
    pub(crate) issued_at_secs: u64,
    pub(crate) received_at_secs: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) closes_at_secs: Option<u64>,
}

pub(in crate::app) async fn load<H: AppHost>(
    host: &H,
    intent_id: &str,
) -> Result<Option<WithdrawalMark>, String> {
    ensure_coll(host, WITHDRAWALS, &[]).await?;
    get_json(host, WITHDRAWALS, intent_id).await
}

pub(in crate::app) async fn write<H: AppHost>(
    host: &H,
    mark: &WithdrawalMark,
) -> Result<(), String> {
    ensure_coll(host, WITHDRAWALS, &[]).await?;
    put_json(host, WITHDRAWALS, &mark.intent_id, mark).await
}

/// The version of one intent that a store holds now.
#[derive(Debug, Clone, Copy)]
pub(in crate::app) struct StoredVersion<'a> {
    pub(in crate::app) record_id: &'a str,
    pub(in crate::app) issued_at_secs: u64,
}

/// Refuses an envelope that is neither strictly newer than, nor a declared
/// edit of, whatever this exchange holds or held for the intent. Without
/// this, replaying an old signed envelope -- of any status, withdrawal
/// included -- silently rewrites or deletes a live listing. Strict
/// `issued_at_secs` alone is not enough: the signing clock has one-second
/// resolution, so a legitimate edit issued in the same second as the one it
/// replaces ties on timestamp; `supersedes` naming the stored `record_id`
/// is what tells the two cases apart. A withdrawal mark reads like a stored
/// publication for this check.
pub(in crate::app) fn check_not_stale(
    existing: Option<StoredVersion<'_>>,
    mark: Option<&WithdrawalMark>,
    record_id: &str,
    issued_at_secs: u64,
    supersedes: Option<&str>,
    now: u64,
    retention_secs: u64,
) -> Result<(), Response> {
    if let Some(existing) = existing
        && existing.record_id != record_id
        && issued_at_secs <= existing.issued_at_secs
        && supersedes != Some(existing.record_id)
    {
        return Err(Response::invalid_params(
            "a newer or equal version of this offering is already published here",
        ));
    }
    let floor = now.saturating_sub(retention_secs);
    if let Some(mark) = mark
        && mark.received_at_secs > floor
        && mark.record_id != record_id
        && issued_at_secs <= mark.issued_at_secs
        && supersedes != Some(mark.record_id.as_str())
    {
        return Err(Response::invalid_params(
            "a newer or equal version of this offering is already published here",
        ));
    }
    Ok(())
}
