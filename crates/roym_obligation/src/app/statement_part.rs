//! `obligation.outstanding` and `obligation.statement-part`.

use std::collections::BTreeMap;

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    clock,
    eep::log::{PositionSource, positions},
    envelope::Response,
    method::{
        NoParams, Reply,
        obligation::{OutstandingOutput, OutstandingTotal},
    },
    signing,
    statement::{EepRole, MAX_SAFE_INTEGER},
};

use super::{
    ledger::{self, ParsedVersion},
    refused,
    store::ensure_eeps,
};

#[cfg(test)]
mod tests;

pub(crate) async fn outstanding<H: AppHost>(host: &H, _: NoParams) -> Reply<OutstandingOutput> {
    outstanding_at(host, clock::now_secs()).await
}

pub(crate) async fn outstanding_at<H: AppHost>(host: &H, now: u64) -> Reply<OutstandingOutput> {
    ensure_eeps(host).await.map_err(Response::internal_error)?;
    let owner =
        signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;
    let rows = ledger::read_issuer_rows(host).await?;
    let parsed_vers = ledger::parse_versions(rows.versions.iter().map(|r| r.envelope.as_str()));
    let parsed_forks = ledger::parse_fork_versions(&rows.forks);
    let ver_sources: Vec<PositionSource<'_>> =
        parsed_vers.iter().map(ParsedVersion::as_source).collect();
    let fork_sources = ledger::fork_sources(&parsed_forks);
    let pos =
        positions(EepRole::Issuer, &owner, &ver_sources, &fork_sources, now.saturating_add(1), now);

    let mut groups: BTreeMap<String, (u32, i64)> = BTreeMap::new();
    for item in pos {
        let entry = groups.entry(item.currency).or_insert((0, 0));
        entry.0 = entry.0.saturating_add(1);
        let next = entry
            .1
            .checked_add(item.face_value_minor)
            .ok_or_else(|| refused("statement-total-overflow"))?;
        if next > MAX_SAFE_INTEGER {
            return Err(refused("statement-total-overflow"));
        }
        entry.1 = next;
    }

    let totals = groups
        .into_iter()
        .map(|(currency, (count, total_minor))| OutstandingTotal { currency, count, total_minor })
        .collect();
    Ok(OutstandingOutput { totals })
}
