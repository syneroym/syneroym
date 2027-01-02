//! The drive's transfer work.

mod holdings_loop;
mod refusals;
mod reissue;
mod sends;

use std::collections::{HashMap, HashSet};

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    eep::{self, transfer::EepEndorsementPayload},
    envelope::Response,
    method::Reply,
    paging,
};

use crate::app::{
    refused,
    store::{
        self, HELD, LockAnswerRow, LockFreeRow, LockUse, lockfree_key, lockuse_key, row_bytes,
    },
};

pub(super) const MAX_STEP_ROWS: usize = 50;

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct StepOutcome {
    pub(super) more: bool,
    pub(super) errors: u32,
}

impl StepOutcome {
    pub(super) fn add(&mut self, other: StepOutcome) {
        self.more |= other.more;
        self.errors += other.errors;
    }
}

pub(crate) async fn process<H: AppHost>(host: &H, now: u64) -> Reply<(bool, u32)> {
    let mut total = StepOutcome::default();
    total.add(refusals::process_late(host, now).await?);
    total.add(reissue::process_pending(host, now).await?);
    total.add(refusals::process_refusals(host, now).await?);
    total.add(refusals::process_waits(host, now).await?);
    total.add(process_locks(host, now).await?);
    total.add(sends::process_sends(host, now).await?);
    total.add(holdings_loop::process_holdings(host, now).await?);
    total.add(cleanup_returning(host, now).await?);
    Ok((total.more, total.errors))
}
type RoundKey = (String, u32, u32);

fn round_of(suffix: &str) -> Option<RoundKey> {
    let mut parts = suffix.rsplitn(3, ':');
    let round = parts.next()?.parse::<u32>().ok()?;
    let version = parts.next()?.parse::<u32>().ok()?;
    let eep_id = parts.next()?.to_string();
    Some((eep_id, version, round))
}

enum LockWork {
    ExpireQuote,
    Free(String),
}

async fn process_locks<H: AppHost>(host: &H, now: u64) -> Reply<StepOutcome> {
    let raw = paging::filter_map(host, HELD, None, |r| Some((r.id, r.payload)))
        .await
        .map_err(Response::internal_error)?;
    let mut uses: HashMap<RoundKey, LockUse> = HashMap::new();
    let mut frees: HashSet<RoundKey> = HashSet::new();
    let mut answers: HashMap<RoundKey, LockAnswerRow> = HashMap::new();
    for (id, payload) in &raw {
        let Some((prefix, rest)) = id.split_once(':') else { continue };
        let Some(key) = round_of(rest) else { continue };
        match prefix {
            "lockuse" => {
                if let Ok(row) = serde_json::from_slice::<LockUse>(payload) {
                    uses.insert(key, row);
                }
            }
            "lockfree" => {
                frees.insert(key);
            }
            "lockanswer" => {
                if let Ok(row) = serde_json::from_slice::<LockAnswerRow>(payload) {
                    answers.insert(key, row);
                }
            }
            _ => {}
        }
    }
    let mut work = Vec::new();
    for (id, payload) in &raw {
        if !id.starts_with("lock:") {
            continue;
        }
        let Some(key) = round_of(id.trim_start_matches("lock:")) else { continue };
        let Ok(row) = serde_json::from_slice::<store::LockRow>(payload) else { continue };
        match uses.get(&key) {
            None => {
                if now >= row.quote_expires_at_secs.saturating_add(30 * 86_400) {
                    work.push((key, LockWork::ExpireQuote));
                }
            }
            Some(LockUse::Freed { .. }) => {}
            Some(LockUse::Endorsed { valid_until_secs, .. }) => {
                if frees.contains(&key) {
                    continue;
                }
                let refused = answers.get(&key).is_some_and(|a| a.kind == "refusal");
                if refused
                    || now >= valid_until_secs.saturating_add(eep::transfer::ENDORSEMENT_GRACE_SECS)
                {
                    let why = if refused { "refusal" } else { "endorsement-ended" };
                    work.push((key, LockWork::Free(why.to_string())));
                }
            }
        }
    }
    let more = work.len() > MAX_STEP_ROWS;
    for ((eep_id, version, round), action) in work.into_iter().take(MAX_STEP_ROWS) {
        let (key, bytes) = match action {
            LockWork::ExpireQuote => (
                lockuse_key(&eep_id, version, round),
                row_bytes(&LockUse::Freed { why: "quote-expired".to_string() })
                    .map_err(Response::internal_error)?,
            ),
            LockWork::Free(why) => (
                lockfree_key(&eep_id, version, round),
                row_bytes(&LockFreeRow { why, at_secs: now }).map_err(Response::internal_error)?,
            ),
        };
        store::create_rows(host, HELD, vec![(key, bytes)])
            .await
            .map_err(Response::internal_error)?;
    }
    Ok(StepOutcome { more, errors: 0 })
}

async fn cleanup_returning<H: AppHost>(host: &H, now: u64) -> Reply<StepOutcome> {
    let rows = paging::filter_map(host, HELD, None, |r| {
        if !r.id.starts_with("returning:") {
            return None;
        }
        let row: store::ReturningRow = serde_json::from_slice(&r.payload).ok()?;
        (now >= row.quote_expires_at_secs.saturating_add(30 * 86_400)).then_some(r.id.clone())
    })
    .await
    .map_err(Response::internal_error)?;
    let more = rows.len() > MAX_STEP_ROWS;
    for id in rows.into_iter().take(MAX_STEP_ROWS) {
        store::delete_row(host, HELD, &id).await.map_err(Response::internal_error)?;
    }
    Ok(StepOutcome { more, errors: 0 })
}

pub(crate) struct EndorsementInfo {
    pub(crate) from_did: String,
    pub(crate) to_did: String,
    pub(crate) issuer_did: String,
    pub(crate) valid_until_secs: u64,
}

pub(crate) fn parse_endorsement(text: &str) -> Reply<EndorsementInfo> {
    let verified = super::super::transfer::verify_signed(text)?;
    let p: EepEndorsementPayload =
        serde_json::from_value(verified.payload).map_err(|_| refused("eep-invalid"))?;
    Ok(EndorsementInfo {
        from_did: p.from_did,
        to_did: p.to_did,
        issuer_did: p.issuer_did,
        valid_until_secs: p.valid_until_secs,
    })
}
