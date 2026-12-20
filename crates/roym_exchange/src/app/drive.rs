//! `exchange.drive`: the exchange's periodic work.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    clock,
    envelope::Response,
    method::{NoParams, Reply},
};

use super::{
    issuer_did,
    status_cache::{self, DRIVE_WORK_MS, MAX_DRIVE_ROUNDS},
    synorg,
};

mod rounds;
#[cfg(test)]
mod tests;
pub(in crate::app) mod withdrawals;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct DriveOutput {
    pub rounds: u32,
    pub again: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

pub(crate) async fn drive<H: AppHost>(host: &H, _input: NoParams) -> Reply<DriveOutput> {
    drive_until(host, clock::now_ms() as u64 + DRIVE_WORK_MS).await
}

async fn prune_wire_slot_counters<H: AppHost>(
    host: &H,
    deadline_ms: u64,
    warnings: &mut Vec<String>,
) {
    let now_ms = clock::now_ms() as u64;
    if deadline_ms.saturating_sub(now_ms) < 1_000 {
        return;
    }
    if let Err(resp) = syneroym_roym_core::wire_slot::delete_old_counters(
        host,
        crate::app::WIRE_SLOT_STORE,
        clock::now_secs(),
        200,
    )
    .await
    {
        warnings.push(format!(
            "wire_slots: {}",
            resp.error.map(|error| error.message).unwrap_or_default()
        ));
    }
}

pub(in crate::app) async fn drive_until<H: AppHost>(
    host: &H,
    deadline_ms: u64,
) -> Reply<DriveOutput> {
    let mut warnings = Vec::new();
    prune_wire_slot_counters(host, deadline_ms, &mut warnings).await;
    let mut again = match withdrawals::run(host, deadline_ms).await {
        Ok(more) => more,
        Err(e) => {
            warnings.push(format!("withdrawals: {e}"));
            false
        }
    };
    let settings = match synorg::load_settings(host).await {
        Ok(Some(s)) => s,
        Ok(None) => return Ok(DriveOutput { rounds: 0, again, warnings }),
        Err(e) => return Err(Response::internal_error(e)),
    };
    let mut failed_this_drive: HashSet<String> = HashSet::new();
    rounds::remove_dropped_authorities(host, &settings).await.map_err(Response::internal_error)?;
    let now = clock::now_secs();
    let marked = status_cache::refresh_staleness(host, &settings, now)
        .await
        .map_err(Response::internal_error)?;
    again |= marked;
    let own_issuer = issuer_did(host).await;
    let (own, remote) = rounds::split_authorities(&settings, own_issuer.as_deref());
    let rotation = rounds::load_rotation(host).await.map_err(Response::internal_error)?;
    let remote_rotated = rounds::rotate(remote, rotation);
    let views =
        status_cache::load_views(host, &settings, now).await.map_err(Response::internal_error)?;

    let mut rounds_run = 0u32;
    let mut own_again = false;
    while rounds_run < MAX_DRIVE_ROUNDS && (clock::now_ms() as u64) < deadline_ms {
        let mut did_work = false;
        if let Some(own_authority) = own
            && !failed_this_drive.contains(&own_authority.issuer_did)
            && let Some(outcome) =
                rounds::run_own_round(host, &settings, &views, own_authority, deadline_ms)
                    .await
                    .map_err(Response::internal_error)?
        {
            did_work |= outcome.more && !outcome.failed;
            if outcome.failed {
                failed_this_drive.insert(own_authority.issuer_did.clone());
            }
            own_again = outcome.more && !outcome.failed;
        }
        let works = rounds::plan_remote_works(
            host,
            &settings,
            &remote_rotated,
            own_issuer.as_deref(),
            clock::now_secs(),
            rounds_run,
            &failed_this_drive,
        )
        .await
        .map_err(Response::internal_error)?;
        if let Some(result) = rounds::run_remote_round(host, &settings, &views, works, deadline_ms)
            .await
            .map_err(Response::internal_error)?
        {
            did_work |= result.did_work;
            for (issuer_did, failed) in result.failed {
                if failed {
                    failed_this_drive.insert(issuer_did);
                }
            }
        }
        rounds_run += 1;
        if !did_work {
            break;
        }
    }

    let marked = status_cache::refresh_staleness(host, &settings, clock::now_secs())
        .await
        .map_err(Response::internal_error)?;
    again |= marked;
    let fresh_views = status_cache::load_views(host, &settings, clock::now_secs())
        .await
        .map_err(Response::internal_error)?;
    again |= status_cache::finish_policy_rewrite(host, &settings, &fresh_views, deadline_ms)
        .await
        .map_err(Response::internal_error)?;
    let still_due = rounds::any_remote_still_due(
        host,
        &settings,
        &remote_rotated,
        &failed_this_drive,
        clock::now_secs(),
    )
    .await
    .map_err(Response::internal_error)?;
    again |= still_due;
    again |= own_again;
    rounds::advance_rotation(host, rotation).await.map_err(Response::internal_error)?;
    Ok(DriveOutput { rounds: rounds_run, again, warnings })
}
