//! Shared single-pass readers over `eeps` and `held`.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    eep::{
        self, EepPayload,
        log::{ForkPositionSource, PositionSource},
    },
    envelope::Response,
    method::Reply,
    paging,
    record::Envelope,
};

use super::store::{
    ClaimPurpose, ClaimRow, DeclineRow, EEPS, ForkRow, HELD, HeldRow, HolderDemandRow,
    IssuerDemandRow, LockAnswerRow, LockUse, ReceivedAckRow, RefSigRow, TakeRow, VersionRow,
};

/// The rows of `eeps` that the views, the log, the total and the statement
/// part read, collected in one pass over the collection.
#[derive(Default)]
pub(crate) struct IssuerRows {
    pub(crate) versions: Vec<VersionRow>,
    pub(crate) forks: Vec<ForkRow>,
    pub(crate) received_acks: Vec<ReceivedAckRow>,
    pub(crate) open_rounds: BTreeSet<(String, u32)>,
    pub(crate) transfer_rounds: BTreeSet<(String, u32)>,
    pub(crate) demands: Vec<(String, IssuerDemandRow)>,
    pub(crate) declines: Vec<(String, DeclineRow)>,
    pub(crate) ref_sigs: Vec<RefSigRow>,
}

/// The rows of `held` that the views, the log, the limits and the statement
/// part read, collected in one pass over the collection.
#[derive(Default)]
pub(crate) struct HolderRows {
    pub(crate) versions: Vec<HeldRow>,
    pub(crate) forks: Vec<ForkRow>,
    pub(crate) demands: Vec<(String, HolderDemandRow)>,
    pub(crate) takes: Vec<TakeRow>,
    pub(crate) lock_uses: Vec<(String, LockUse)>,
    pub(crate) lock_answers: Vec<LockAnswerRow>,
}

/// A parsed EEP version envelope, ready to lend a [`PositionSource`].
pub(crate) struct ParsedVersion {
    pub(crate) record_id: String,
    pub(crate) issued_at_secs: u64,
    pub(crate) payload: EepPayload,
}

impl ParsedVersion {
    pub(crate) fn as_source(&self) -> PositionSource<'_> {
        PositionSource {
            record_id: &self.record_id,
            issued_at_secs: self.issued_at_secs,
            payload: &self.payload,
        }
    }
}

pub(crate) fn parse_version_envelope(envelope: &str) -> Option<ParsedVersion> {
    let env = Envelope::from_json(envelope).ok()?;
    let record_id = env.record_id().ok()?;
    let payload = eep::parse_payload(&env.payload).ok()?;
    Some(ParsedVersion { record_id, issued_at_secs: env.issued_at_secs, payload })
}

pub(crate) fn parse_versions<'a>(envelopes: impl Iterator<Item = &'a str>) -> Vec<ParsedVersion> {
    envelopes.filter_map(parse_version_envelope).collect()
}

pub(crate) fn parse_fork_versions(forks: &[ForkRow]) -> Vec<(ParsedVersion, u32)> {
    forks
        .iter()
        .filter_map(|fork| Some((parse_version_envelope(&fork.envelope)?, fork.existing_version)))
        .collect()
}

pub(crate) fn fork_sources(parsed: &[(ParsedVersion, u32)]) -> Vec<ForkPositionSource<'_>> {
    parsed
        .iter()
        .map(|(ver, existing_version)| ForkPositionSource {
            source: ver.as_source(),
            existing_version: *existing_version,
        })
        .collect()
}

/// Parses `<eep_id>:<version>:<round>` from a `claim:` or `free:` row suffix.
pub(crate) fn parse_claim_suffix(suffix: &str) -> Option<(&str, u32, u32)> {
    let (rest, round_str) = suffix.rsplit_once(':')?;
    let (eep_id, version_str) = rest.rsplit_once(':')?;
    let version = version_str.parse::<u32>().ok()?;
    let round = round_str.parse::<u32>().ok()?;
    Some((eep_id, version, round))
}

pub(crate) async fn read_issuer_rows<H: AppHost>(host: &H) -> Reply<IssuerRows> {
    let raw = paging::filter_map(host, EEPS, None, |row| Some((row.id, row.payload)))
        .await
        .map_err(Response::internal_error)?;
    let mut out = IssuerRows::default();
    let mut claims: BTreeMap<(String, u32, u32), ClaimPurpose> = BTreeMap::new();
    let mut freed = BTreeSet::new();

    for (id, payload) in raw {
        if id.starts_with("ver:") {
            if let Ok(row) = serde_json::from_slice::<VersionRow>(&payload) {
                out.versions.push(row);
            }
        } else if id.starts_with("fork:") {
            if let Ok(row) = serde_json::from_slice::<ForkRow>(&payload) {
                out.forks.push(row);
            }
        } else if id.starts_with("ackin:") {
            if let Ok(row) = serde_json::from_slice::<ReceivedAckRow>(&payload) {
                out.received_acks.push(row);
            }
        } else if let Some(suffix) = id.strip_prefix("claim:") {
            if let Some((eep_id, ver, round)) = parse_claim_suffix(suffix) {
                let purpose = serde_json::from_slice::<ClaimRow>(&payload)
                    .map(|row| row.purpose)
                    .unwrap_or_default();
                claims.insert((eep_id.to_string(), ver, round), purpose);
            }
        } else if let Some(suffix) = id.strip_prefix("free:") {
            if let Some((eep_id, ver, round)) = parse_claim_suffix(suffix) {
                freed.insert((eep_id.to_string(), ver, round));
            }
        } else if id.starts_with("dmd:") {
            if let Ok(row) = serde_json::from_slice::<IssuerDemandRow>(&payload) {
                out.demands.push((id, row));
            }
        } else if id.starts_with("decline:")
            && let Ok(row) = serde_json::from_slice::<DeclineRow>(&payload)
        {
            out.declines.push((id, row));
        } else if id.starts_with("refsig:")
            && let Ok(row) = serde_json::from_slice::<RefSigRow>(&payload)
        {
            out.ref_sigs.push(row);
        }
    }

    for ((eep_id, version, round), purpose) in claims {
        if !freed.contains(&(eep_id.clone(), version, round)) {
            out.open_rounds.insert((eep_id.clone(), version));
            if purpose == ClaimPurpose::Transfer {
                out.transfer_rounds.insert((eep_id, version));
            }
        }
    }
    Ok(out)
}

pub(crate) async fn read_holder_rows<H: AppHost>(host: &H) -> Reply<HolderRows> {
    let raw = paging::filter_map(host, HELD, None, |row| Some((row.id, row.payload)))
        .await
        .map_err(Response::internal_error)?;
    let mut out = HolderRows::default();
    for (id, payload) in raw {
        if id.starts_with("held:") {
            if let Ok(row) = serde_json::from_slice::<HeldRow>(&payload) {
                out.versions.push(row);
            }
        } else if id.starts_with("fork:") {
            if let Ok(row) = serde_json::from_slice::<ForkRow>(&payload) {
                out.forks.push(row);
            }
        } else if id.starts_with("demand:")
            && let Ok(row) = serde_json::from_slice::<HolderDemandRow>(&payload)
        {
            out.demands.push((id, row));
        } else if id.starts_with("take:")
            && let Ok(row) = serde_json::from_slice::<TakeRow>(&payload)
        {
            out.takes.push(row);
        } else if id.starts_with("lockuse:")
            && let Ok(row) = serde_json::from_slice::<LockUse>(&payload)
        {
            out.lock_uses.push((id, row));
        } else if id.starts_with("lockanswer:")
            && let Ok(row) = serde_json::from_slice::<LockAnswerRow>(&payload)
        {
            out.lock_answers.push(row);
        }
    }
    Ok(out)
}

/// The `held:` rows of one issuer, read through the `issuer_did` index on
/// `held`. Rows of other kinds that share the index (`demand:`, `split:`,
/// `holdings:`) are filtered out.
pub(crate) async fn held_from<H: AppHost>(host: &H, issuer_did: &str) -> Reply<Vec<HeldRow>> {
    let filter = Some(json!({ "issuer_did": issuer_did }).to_string());
    paging::filter_map(host, HELD, filter, |row| {
        if !row.id.starts_with("held:") {
            return None;
        }
        serde_json::from_slice::<HeldRow>(&row.payload).ok()
    })
    .await
    .map_err(Response::internal_error)
}
