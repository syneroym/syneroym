//! The drive's transfer work.

mod holdings_loop;
mod refusals;
mod reissue;
mod sends;

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    eep::{self, transfer::EepEndorsementPayload},
    envelope::Response,
    method::Reply,
    paging,
};

use crate::app::{
    refused,
    store::{self, HELD, LockFreeRow, LockUse, lockfree_key, lockuse_key, row_bytes},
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
async fn process_locks<H: AppHost>(host: &H, now: u64) -> Reply<StepOutcome> {
    let rows = paging::filter_map(host, HELD, None, |r| {
        if !r.id.starts_with("lock:") {
            return None;
        }
        let rest = r.id.strip_prefix("lock:")?;
        let mut parts = rest.rsplitn(3, ':');
        let round = parts.next()?.parse::<u32>().ok()?;
        let version = parts.next()?.parse::<u32>().ok()?;
        let eep_id = parts.next()?.to_string();
        let row: store::LockRow = serde_json::from_slice(&r.payload).ok()?;
        Some((eep_id, version, round, row))
    })
    .await
    .map_err(Response::internal_error)?;
    let more = rows.len() > MAX_STEP_ROWS;
    for (eep_id, version, round, row) in rows.into_iter().take(MAX_STEP_ROWS) {
        let use_row =
            store::get_row::<H, LockUse>(host, HELD, &lockuse_key(&eep_id, version, round))
                .await
                .map_err(Response::internal_error)?;
        match use_row {
            None => {
                if now >= row.quote_expires_at_secs.saturating_add(30 * 86_400) {
                    let freed = LockUse::Freed { why: "quote-expired".to_string() };
                    store::create_rows(
                        host,
                        HELD,
                        vec![(
                            lockuse_key(&eep_id, version, round),
                            row_bytes(&freed).map_err(Response::internal_error)?,
                        )],
                    )
                    .await
                    .map_err(Response::internal_error)?;
                }
            }
            Some(LockUse::Freed { .. }) => {}
            Some(LockUse::Endorsed { valid_until_secs, .. }) => {
                let free_key = lockfree_key(&eep_id, version, round);
                if store::get_row::<H, LockFreeRow>(host, HELD, &free_key)
                    .await
                    .map_err(Response::internal_error)?
                    .is_some()
                {
                    continue;
                }
                let refused = store::get_row::<H, store::LockAnswerRow>(
                    host,
                    HELD,
                    &store::lockanswer_key(&eep_id, version, round),
                )
                .await
                .map_err(Response::internal_error)?
                .is_some_and(|a| a.kind == "refusal");
                if refused
                    || now >= valid_until_secs.saturating_add(eep::transfer::ENDORSEMENT_GRACE_SECS)
                {
                    let why = if refused { "refusal" } else { "endorsement-ended" };
                    store::create_rows(
                        host,
                        HELD,
                        vec![(
                            free_key,
                            row_bytes(&LockFreeRow { why: why.to_string(), at_secs: now })
                                .map_err(Response::internal_error)?,
                        )],
                    )
                    .await
                    .map_err(Response::internal_error)?;
                }
            }
        }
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
