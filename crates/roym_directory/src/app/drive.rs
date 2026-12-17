//! `directory.drive`: the exchange's periodic work.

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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct DriveOutput {
    pub rounds: u32,
    pub again: bool,
}

pub(crate) async fn drive<H: AppHost>(host: &H, _input: NoParams) -> Reply<DriveOutput> {
    drive_until(host, clock::now_ms() as u64 + DRIVE_WORK_MS).await
}

pub(in crate::app) async fn drive_until<H: AppHost>(
    host: &H,
    deadline_ms: u64,
) -> Reply<DriveOutput> {
    let settings = match synorg::load_settings(host).await {
        Ok(Some(s)) => s,
        Ok(None) => return Ok(DriveOutput { rounds: 0, again: false }),
        Err(e) => return Err(Response::internal_error(e)),
    };
    let mut again = status_cache::finish_policy_rewrite(host, &settings, deadline_ms)
        .await
        .map_err(Response::internal_error)?;
    let own_issuer = issuer_did(host).await;
    let authority = status_cache::own_authority(&settings, own_issuer.as_deref()).cloned();
    let Some(authority) = authority else {
        return Ok(DriveOutput { rounds: 0, again });
    };
    let mut rounds = 0u32;
    while rounds < MAX_DRIVE_ROUNDS && (clock::now_ms() as u64) < deadline_ms {
        let more = status_cache::read_feed_round(host, &settings, &authority, deadline_ms)
            .await
            .map_err(Response::internal_error)?;
        rounds += 1;
        if !more {
            break;
        }
        if (clock::now_ms() as u64) >= deadline_ms {
            again = true;
            break;
        }
    }
    if rounds == MAX_DRIVE_ROUNDS && (clock::now_ms() as u64) < deadline_ms {
        again = true;
    }
    Ok(DriveOutput { rounds, again })
}
