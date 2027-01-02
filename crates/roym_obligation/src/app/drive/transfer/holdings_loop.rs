//! After a restore, A asks each issuer about the versions it stored before
//! the backup: one open request per issuer, at most one an hour, 64 versions
//! at a time.

use std::collections::BTreeMap;

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    eep::requests::{EepHoldingsRequestPayload, HoldingsVersionRef},
    envelope::Response,
    method::Reply,
    paging,
    record::Envelope,
    signing,
};

use super::{
    super::super::{
        holdings, ledger,
        store::{
            self, HELD, HolderHoldingsRow, RESTORE_LATEST_ID, RestoreRow, SETTINGS, asked_key,
        },
    },
    MAX_STEP_ROWS, StepOutcome,
};

type IssuerVersions = BTreeMap<String, (String, Vec<(String, u32, Option<u64>)>)>;

const WAIT_AFTER_REACHED_SECS: u64 = 7 * 24 * 60 * 60;
const HOUR_SECS: u64 = 3_600;

pub(crate) async fn process_holdings<H: AppHost>(host: &H, now: u64) -> Reply<StepOutcome> {
    let Some(restore) = store::get_row::<H, RestoreRow>(host, SETTINGS, RESTORE_LATEST_ID)
        .await
        .map_err(Response::internal_error)?
    else {
        return Ok(StepOutcome::default());
    };
    let owner =
        signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;
    let holder_rows = ledger::read_holder_rows(host).await?;
    let mut by_issuer: IssuerVersions = BTreeMap::new();
    for row in &holder_rows.versions {
        if !row.is_mine(&owner) || row.status != "live" || now >= row.expires_at_secs {
            continue;
        }
        let issued_at = Envelope::from_json(&row.envelope).map_or(0, |e| e.issued_at_secs);
        if issued_at > restore.backup_at_secs {
            continue;
        }
        let asked =
            store::get_row::<H, store::AskedRow>(host, HELD, &asked_key(&row.eep_id, row.version))
                .await
                .map_err(Response::internal_error)?
                .map(|a| a.at_secs);
        if asked.is_some_and(|at| at > restore.restored_at_secs) {
            continue;
        }
        by_issuer
            .entry(row.issuer_did.clone())
            .or_insert_with(|| (row.issuer_address.clone(), Vec::new()))
            .1
            .push((row.eep_id.clone(), row.version, asked));
    }
    let more = by_issuer.len() > MAX_STEP_ROWS;
    let mut errors = 0u32;
    for (issuer_did, (issuer_address, mut versions)) in by_issuer.into_iter().take(MAX_STEP_ROWS) {
        let previous = latest_holdings(host, &issuer_did).await?;
        if let Some((envelope_issued, send, requested)) = previous {
            if now < envelope_issued.saturating_add(HOUR_SECS) {
                continue;
            }
            if !super::super::is_final(&send.state) {
                continue;
            }
            let mut all_answered = !requested.is_empty();
            for v in &requested {
                let Some(asked) = store::get_row::<H, store::AskedRow>(
                    host,
                    HELD,
                    &asked_key(&v.eep_id, v.version),
                )
                .await
                .map_err(Response::internal_error)?
                else {
                    all_answered = false;
                    break;
                };
                if asked.at_secs < envelope_issued {
                    all_answered = false;
                    break;
                }
            }
            if !all_answered {
                let wait_ready = match send.state.as_str() {
                    "given-up" | "status-lost" => true,
                    _ => {
                        let from = send.final_at_secs.unwrap_or(send.last_read_at_secs);
                        now >= from.saturating_add(WAIT_AFTER_REACHED_SECS)
                    }
                };
                if !wait_ready {
                    continue;
                }
            }
        }
        versions.sort_by(|a, b| {
            let ka = (a.2.is_some(), a.2.unwrap_or(0), &a.0, a.1);
            let kb = (b.2.is_some(), b.2.unwrap_or(0), &b.0, b.1);
            ka.cmp(&kb)
        });
        versions.truncate(64);
        let refs: Vec<HoldingsVersionRef> = versions
            .into_iter()
            .map(|(eep_id, version, _)| HoldingsVersionRef { eep_id, version })
            .collect();
        if refs.is_empty() || issuer_address.is_empty() {
            continue;
        }
        if holdings::request_for_versions(host, issuer_did, issuer_address, refs, now)
            .await
            .is_err()
        {
            errors += 1;
        }
    }
    Ok(StepOutcome { more, errors })
}

/// The most recent holdings request this node sent to `issuer_did`, with its
/// issue time, send state and requested versions.
async fn latest_holdings<H: AppHost>(
    host: &H,
    issuer_did: &str,
) -> Reply<Option<(u64, store::SendState, Vec<HoldingsVersionRef>)>> {
    let rows: Vec<HolderHoldingsRow> = paging::filter_map(host, HELD, None, |r| {
        if !r.id.starts_with("holdings:") {
            return None;
        }
        let row: HolderHoldingsRow = serde_json::from_slice(&r.payload).ok()?;
        (row.issuer_did == issuer_did).then_some(row)
    })
    .await
    .map_err(Response::internal_error)?;
    let mut latest: Option<(u64, store::SendState, Vec<HoldingsVersionRef>)> = None;
    for row in rows {
        let Some(env) = Envelope::from_json(&row.envelope).ok() else { continue };
        let issued = env.issued_at_secs;
        let requested = serde_json::from_value::<EepHoldingsRequestPayload>(env.payload)
            .map(|p| p.versions)
            .unwrap_or_default();
        if latest.as_ref().is_none_or(|(cur, _, _)| issued >= *cur) {
            latest = Some((issued, row.send, requested));
        }
    }
    Ok(latest)
}
