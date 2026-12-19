//! Admission of published intents under the exchange's publishing policy.

use serde_json::{Value, json};
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    area::Area,
    clock,
    envelope::Response,
    exchange::PUBLISH_READ_WORK_MS,
    intent::{IntentKind, IntentPayload},
    membership::{IntentRef, MembershipVerdict},
    method::exchange::{AuthorityRef, ExchangeSettings, PolicyMode},
};

use super::{issuer_did, status_cache};

fn intent_areas(payload: &IntentPayload) -> Vec<Area> {
    if payload.kind == IntentKind::Want {
        payload.want.as_ref().map(|w| vec![w.area.clone()]).unwrap_or_default()
    } else {
        payload.location.as_ref().map(|l| l.service_area.clone()).unwrap_or_default()
    }
}

/// What every authority's verdict needs besides the authority itself.
struct Admission<'a> {
    settings: &'a ExchangeSettings,
    own_issuer: Option<&'a str>,
    member_did: &'a str,
    offering: IntentRef<'a>,
    now: u64,
    deadline_ms: u64,
}

/// One policy authority as the cache shows it for this publisher.
struct Candidate<'a> {
    index: usize,
    authority: &'a AuthorityRef,
    row: Option<status_cache::CacheRow>,
    stale: bool,
    needs_read: bool,
    /// The drive's last try to read this authority failed.
    known_failure: bool,
}

fn unknown(reason: &str) -> MembershipVerdict {
    MembershipVerdict::Unknown { reason: reason.to_string() }
}

/// The order authorities are read in: the own authority first, then the
/// rest in policy order.
fn read_order(settings: &ExchangeSettings, own_issuer: Option<&str>) -> Vec<usize> {
    let authorities = &settings.policy.authorities;
    let own = authorities.iter().position(|a| own_issuer == Some(a.issuer_did.as_str()));
    own.into_iter().chain((0..authorities.len()).filter(|i| Some(*i) != own)).collect()
}

/// Checks the publishing policy after the rate limit has been spent. A
/// withdrawal never reaches here: a suspended member must still be able to
/// take an offering down.
///
/// A fresh valid cached row admits with no call. Otherwise the authorities
/// that need a read are called with plain calls, one after another, so a
/// slow or dead authority never holds a `call-all` slot the drive needs. A
/// refusal lists the verdicts it reached, in policy order.
pub(in crate::app) async fn admit_publish<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    issuer: &str,
    payload: &IntentPayload,
    now: u64,
) -> Result<(), Response> {
    if settings.policy.mode == PolicyMode::Open {
        return Ok(());
    }
    let areas = intent_areas(payload);
    let own_issuer = issuer_did(host).await;
    let admission = Admission {
        settings,
        own_issuer: own_issuer.as_deref(),
        member_did: issuer,
        offering: IntentRef {
            intent_id: &payload.intent_id,
            categories: Some(&payload.categories),
            areas: Some(&areas),
        },
        now,
        deadline_ms: clock::now_ms() as u64 + PUBLISH_READ_WORK_MS,
    };
    let mut candidates = load_candidates(host, &admission).await?;
    let mut verdicts: Vec<Option<MembershipVerdict>> = vec![None; candidates.len()];
    for candidate in candidates.iter().filter(|c| !c.stale && !c.needs_read) {
        let verdict = cached_verdict(&admission, candidate);
        if matches!(verdict, MembershipVerdict::Valid { .. }) {
            return Ok(());
        }
        verdicts[candidate.index] = Some(verdict);
    }
    for index in read_order(settings, admission.own_issuer) {
        if verdicts[index].is_some() {
            continue;
        }
        let verdict = read_verdict(host, &admission, &mut candidates[index]).await?;
        if matches!(verdict, MembershipVerdict::Valid { .. }) {
            return Ok(());
        }
        verdicts[index] = Some(verdict);
    }
    Err(refusal(&candidates, verdicts))
}

async fn load_candidates<'a, H: AppHost>(
    host: &H,
    admission: &Admission<'a>,
) -> Result<Vec<Candidate<'a>>, Response> {
    let settings = admission.settings;
    let views = status_cache::load_views(host, settings, admission.now)
        .await
        .map_err(Response::internal_error)?;
    let mut candidates = Vec::with_capacity(views.len());
    for (index, authority) in settings.policy.authorities.iter().enumerate() {
        let issuer = authority.issuer_did.as_str();
        let row = status_cache::load_cache_row(host, issuer, admission.member_did)
            .await
            .map_err(Response::internal_error)?;
        let state =
            status_cache::load_state(host, issuer).await.map_err(Response::internal_error)?;
        let needs_read = status_cache::cache_needs_read(
            row.as_ref(),
            state.as_ref(),
            settings.status_cache_secs,
            admission.now,
        );
        candidates.push(Candidate {
            index,
            authority,
            row,
            stale: status_cache::view_is_stale(&views, issuer),
            needs_read,
            known_failure: state.is_some_and(|s| s.last_error.is_some()),
        });
    }
    Ok(candidates)
}

fn cached_verdict(admission: &Admission<'_>, candidate: &Candidate<'_>) -> MembershipVerdict {
    status_cache::policy_authority_verdict(
        candidate.row.as_ref(),
        candidate.authority,
        admission.member_did,
        Some(admission.offering),
        admission.now,
    )
}

/// The verdict of an authority the cache could not answer for. An authority
/// the drive could not read last time is not called again here: its failure
/// is known.
async fn read_verdict<H: AppHost>(
    host: &H,
    admission: &Admission<'_>,
    candidate: &mut Candidate<'_>,
) -> Result<MembershipVerdict, Response> {
    if candidate.stale {
        return Ok(unknown("authority-stale"));
    }
    if candidate.known_failure || !status_cache::has_time_for_call(admission.deadline_ms) {
        return Ok(unknown("authority-unreadable"));
    }
    let authority = candidate.authority;
    let read = status_cache::read_member_status(
        host,
        authority,
        admission.own_issuer,
        admission.member_did,
        admission.now,
    )
    .await;
    if read.is_err() {
        return Ok(unknown("authority-unreadable"));
    }
    candidate.row = status_cache::load_cache_row(host, &authority.issuer_did, admission.member_did)
        .await
        .map_err(Response::internal_error)?;
    Ok(cached_verdict(admission, candidate))
}

fn refusal(candidates: &[Candidate<'_>], verdicts: Vec<Option<MembershipVerdict>>) -> Response {
    let verdicts: Vec<Value> = candidates
        .iter()
        .zip(verdicts)
        .map(|(candidate, verdict)| json!({ "authority": candidate.authority, "verdict": verdict }))
        .collect();
    Response::invalid_params("this SynOrg does not admit this intent")
        .with_data(json!({ "admission": "not-admitted", "verdicts": verdicts }))
}

#[cfg(test)]
mod tests;
