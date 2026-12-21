//! The `open_to = members` check for a matched pair (question 12).

use syneroym_app_host::AppHost;
use syneroym_roym_core::{clock, method::exchange::ExchangeSettings};

use super::status_cache::{self, CacheRowMap};

/// Whether the wanter passes an offering limited to members of one of this
/// exchange's policy authorities. No cached row passes (the wanter's node
/// checks before a bid), a row passes only while valid now, and any other
/// `open_to` or another authority passes.
pub(in crate::app) async fn open_to_admits<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    members_of: Option<&str>,
    wanter_did: &str,
    cache_rows: &mut CacheRowMap,
) -> Result<bool, String> {
    let Some(member_of) = members_of else {
        return Ok(true);
    };
    if !settings.policy.authorities.iter().any(|authority| authority.issuer_did == member_of) {
        return Ok(true);
    }
    let Some(row) = status_cache::cached_row(host, cache_rows, member_of, wanter_did).await? else {
        return Ok(true);
    };
    Ok(row.membership_valid(clock::now_secs()))
}

#[cfg(test)]
mod tests;
