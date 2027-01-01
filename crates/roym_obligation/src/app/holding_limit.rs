//! `limit.set`, `limit.list` and `limit.check`: private per-issuer holding
//! limits on the holder's node.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    clock,
    eep::log::{PositionSource, positions},
    envelope::Response,
    method::{
        NoParams, Reply,
        obligation::{
            LimitCheckInput, LimitCheckOutput, LimitItem, LimitListOutput, LimitSetInput, WireOk,
        },
    },
    money, paging, person, signing,
    statement::{EepPosition, EepRole, MAX_SAFE_INTEGER},
};

use super::{
    ledger::{self, ParsedVersion},
    refused,
    store::{self, SETTINGS, ensure_held, ensure_settings},
};

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct LimitRow {
    pub(crate) issuer_did: String,
    pub(crate) currency: String,
    pub(crate) max_minor: i64,
    pub(crate) set_at_secs: u64,
}

pub(crate) fn limit_key(issuer_did: &str, currency: &str) -> String {
    format!("limit:{issuer_did}:{currency}")
}

pub(crate) async fn set<H: AppHost>(host: &H, input: LimitSetInput) -> Reply<WireOk> {
    set_at(host, input, clock::now_secs()).await
}

pub(crate) async fn set_at<H: AppHost>(host: &H, input: LimitSetInput, now: u64) -> Reply<WireOk> {
    if !person::is_did_key(&input.issuer_did) || !money::is_currency_shape(&input.currency) {
        return Err(refused("limit-invalid"));
    }
    let owner =
        signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;
    if input.issuer_did == owner {
        return Err(refused("limit-invalid"));
    }
    if let Some(max) = input.max_minor
        && !(0..=MAX_SAFE_INTEGER).contains(&max)
    {
        return Err(refused("limit-invalid"));
    }
    ensure_settings(host).await.map_err(Response::internal_error)?;
    let key = limit_key(&input.issuer_did, &input.currency);
    match input.max_minor {
        Some(max_minor) => {
            let row = LimitRow {
                issuer_did: input.issuer_did,
                currency: input.currency,
                max_minor,
                set_at_secs: now,
            };
            store::put_row(host, SETTINGS, &key, &row).await.map_err(Response::internal_error)?;
        }
        None => {
            store::delete_row(host, SETTINGS, &key).await.map_err(Response::internal_error)?;
        }
    }
    Ok(WireOk {})
}

pub(crate) async fn list<H: AppHost>(host: &H, _: NoParams) -> Reply<LimitListOutput> {
    list_at(host, clock::now_secs()).await
}

pub(crate) async fn list_at<H: AppHost>(host: &H, now: u64) -> Reply<LimitListOutput> {
    ensure_settings(host).await.map_err(Response::internal_error)?;
    ensure_held(host).await.map_err(Response::internal_error)?;
    let owner =
        signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;
    let mut rows: Vec<LimitRow> = paging::filter_map(host, SETTINGS, None, |row| {
        if !row.id.starts_with("limit:") {
            return None;
        }
        serde_json::from_slice::<LimitRow>(&row.payload).ok()
    })
    .await
    .map_err(Response::internal_error)?;

    let holder_rows = ledger::read_holder_rows(host).await?;
    let held_pos =
        live_held_positions(&owner, holder_rows.versions.iter().map(|r| r.envelope.as_str()), now);
    let mut held_by_pair: BTreeMap<(String, String), i64> = BTreeMap::new();
    for pos in held_pos {
        let entry = held_by_pair.entry((pos.issuer_did, pos.currency)).or_insert(0);
        *entry = entry.saturating_add(pos.face_value_minor);
    }

    rows.sort_by(|a, b| a.issuer_did.cmp(&b.issuer_did).then_with(|| a.currency.cmp(&b.currency)));
    let limits = rows
        .into_iter()
        .map(|row| {
            let held_minor = held_by_pair
                .get(&(row.issuer_did.clone(), row.currency.clone()))
                .copied()
                .unwrap_or(0);
            LimitItem {
                issuer_did: row.issuer_did,
                currency: row.currency,
                max_minor: row.max_minor,
                held_minor,
            }
        })
        .collect();
    Ok(LimitListOutput { limits })
}

pub(crate) async fn check<H: AppHost>(host: &H, input: LimitCheckInput) -> Reply<LimitCheckOutput> {
    check_at(host, input, clock::now_secs()).await
}

pub(crate) async fn check_at<H: AppHost>(
    host: &H,
    input: LimitCheckInput,
    now: u64,
) -> Reply<LimitCheckOutput> {
    if input.add_minor < 0 {
        return Err(refused("limit-invalid"));
    }
    ensure_settings(host).await.map_err(Response::internal_error)?;
    ensure_held(host).await.map_err(Response::internal_error)?;
    let owner =
        signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;

    let rows = ledger::held_from(host, &input.issuer_did).await?;
    let all_pos = live_held_positions(&owner, rows.iter().map(|r| r.envelope.as_str()), now);
    let currency_pos: Vec<EepPosition> =
        all_pos.into_iter().filter(|p| p.currency == input.currency).collect();

    let mut held_minor: i64 = 0;
    for pos in &currency_pos {
        held_minor = held_minor.saturating_add(pos.face_value_minor);
    }
    held_minor = held_minor
        .saturating_add(incoming_take_minor(host, &input.issuer_did, &input.currency).await?);

    let mut returned_minor: i64 = 0;
    let mut seen_eeps = BTreeSet::new();
    for item in &input.returning {
        if !seen_eeps.insert(item.eep_id.as_str()) {
            continue;
        }
        if let Some(pos) =
            currency_pos.iter().find(|p| p.eep_id == item.eep_id && p.version == item.version)
        {
            returned_minor = returned_minor.saturating_add(pos.face_value_minor);
        }
    }

    let net_held = held_minor.saturating_sub(returned_minor);
    let projected_checked = net_held.checked_add(input.add_minor);
    let projected_minor = projected_checked.unwrap_or(i64::MAX);
    let limit_minor = store::get_row::<H, LimitRow>(
        host,
        SETTINGS,
        &limit_key(&input.issuer_did, &input.currency),
    )
    .await
    .map_err(Response::internal_error)?
    .map(|r| r.max_minor);
    let over = limit_minor.is_some_and(|l| projected_checked.is_none_or(|p| p > l));

    Ok(LimitCheckOutput { held_minor, projected_minor, limit_minor, over })
}

/// EEPs on their way in: take rows with no answer for this issuer and
/// currency.
async fn incoming_take_minor<H: AppHost>(host: &H, issuer_did: &str, currency: &str) -> Reply<i64> {
    let takes: Vec<store::TakeRow> =
        syneroym_roym_core::paging::filter_map(host, store::HELD, None, |r| {
            if !r.id.starts_with("take:") {
                return None;
            }
            let row: store::TakeRow = serde_json::from_slice(&r.payload).ok()?;
            (row.answer.is_none() && row.issuer_did == issuer_did).then_some(row)
        })
        .await
        .map_err(Response::internal_error)?;
    let mut total = 0i64;
    for take in takes {
        let Some(version) = parse_payload_of(&take.version_envelope) else {
            continue;
        };
        if version.issuer_did != issuer_did || version.currency != currency {
            continue;
        }
        let part = syneroym_roym_core::record::Envelope::from_json(&take.endorsement_envelope)
            .ok()
            .and_then(|env| {
                serde_json::from_value::<syneroym_roym_core::eep::transfer::EepEndorsementPayload>(
                    env.payload,
                )
                .ok()
            })
            .and_then(|p| p.part_minor);
        let face = if let Some(part) = part { part } else { version.face_value_minor };
        total = total.saturating_add(face);
    }
    Ok(total)
}

fn parse_payload_of(text: &str) -> Option<syneroym_roym_core::eep::EepPayload> {
    let env = syneroym_roym_core::record::Envelope::from_json(text).ok()?;
    syneroym_roym_core::eep::parse_payload(&env.payload).ok()
}

/// Holder-side forks are excluded so one promise signed twice is never counted
/// twice toward the holder's exposure.
fn live_held_positions<'a>(
    owner: &str,
    envelopes: impl Iterator<Item = &'a str>,
    now: u64,
) -> Vec<EepPosition> {
    let parsed = ledger::parse_versions(envelopes);
    let sources: Vec<PositionSource<'_>> = parsed.iter().map(ParsedVersion::as_source).collect();
    positions(EepRole::Holder, owner, &sources, &[], now.saturating_add(1), now)
}
