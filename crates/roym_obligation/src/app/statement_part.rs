//! `obligation.outstanding` and `obligation.statement-part`.

use std::collections::BTreeMap;

use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    clock,
    eep::log::{EepLogEntry, PositionSource, positions, statement_events},
    envelope::Response,
    method::{
        NoParams, Reply,
        obligation::{OutstandingOutput, OutstandingTotal, StatementPartInput},
    },
    paging, signing,
    statement::{EepPosition, EepRole, MAX_SAFE_INTEGER, StatementPart},
};

use super::{
    eeplog,
    ledger::{self, HolderRows, IssuerRows, ParsedVersion},
    refused,
    store::{EEP_LOG, ensure_eeps},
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

pub(crate) async fn statement_part<H: AppHost>(
    host: &H,
    input: StatementPartInput,
) -> Reply<StatementPart> {
    statement_part_at(host, input, clock::now_secs()).await
}

pub(crate) async fn statement_part_at<H: AppHost>(
    host: &H,
    input: StatementPartInput,
    now: u64,
) -> Reply<StatementPart> {
    if input.from_secs >= input.to_secs {
        return Err(refused("bad-period"));
    }
    #[cfg(not(target_arch = "wasm32"))]
    Box::pin(eeplog::derive_all(host, now)).await?;
    #[cfg(target_arch = "wasm32")]
    eeplog::derive_all(host, now).await?;
    let owner =
        signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;
    let issuer_rows = ledger::read_issuer_rows(host).await?;
    let holder_rows = ledger::read_holder_rows(host).await?;

    let outstanding_at_start = positions_at(&owner, &issuer_rows, &holder_rows, input.from_secs);
    let outstanding_at_end = positions_at(&owner, &issuer_rows, &holder_rows, input.to_secs);

    let filter = json!({
        "occurred_at_secs": { "$gte": input.from_secs, "$lt": input.to_secs }
    })
    .to_string();
    let entries: Vec<EepLogEntry> =
        paging::query_all(host, EEP_LOG, Some(filter)).await.map_err(Response::internal_error)?;
    let events = statement_events(&entries, input.from_secs, input.to_secs);

    Ok(StatementPart { outstanding_at_start, outstanding_at_end, events })
}

fn positions_at(
    owner: &str,
    issuer_rows: &IssuerRows,
    holder_rows: &HolderRows,
    at_secs: u64,
) -> Vec<EepPosition> {
    let i_vers = ledger::parse_versions(issuer_rows.versions.iter().map(|r| r.envelope.as_str()));
    let i_forks = ledger::parse_fork_versions(&issuer_rows.forks);
    let i_ver_src: Vec<PositionSource<'_>> = i_vers.iter().map(ParsedVersion::as_source).collect();
    let i_fork_src = ledger::fork_sources(&i_forks);

    let h_vers = ledger::parse_versions(holder_rows.versions.iter().map(|r| r.envelope.as_str()));
    let h_forks = ledger::parse_fork_versions(&holder_rows.forks);
    let h_ver_src: Vec<PositionSource<'_>> = h_vers.iter().map(ParsedVersion::as_source).collect();
    let h_fork_src = ledger::fork_sources(&h_forks);

    let mut all = positions(EepRole::Issuer, owner, &i_ver_src, &i_fork_src, at_secs, at_secs);
    all.extend(positions(EepRole::Holder, owner, &h_ver_src, &h_fork_src, at_secs, at_secs));
    all.sort_by(|a, b| {
        a.role
            .cmp(&b.role)
            .then_with(|| a.eep_id.cmp(&b.eep_id))
            .then_with(|| a.version.cmp(&b.version))
            .then_with(|| a.record_id.cmp(&b.record_id))
    });
    all
}
