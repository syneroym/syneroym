//! Admission of published intents under the exchange's publishing policy.

use serde_json::{Value, json};
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    area::Area,
    envelope::Response,
    intent::{IntentKind, IntentPayload},
    membership::{IntentRef, MembershipVerdict},
    method::exchange::{ExchangeSettings, PolicyMode},
};

use super::status_cache;

fn intent_areas(payload: &IntentPayload) -> Vec<Area> {
    if payload.kind == IntentKind::Want {
        payload.want.as_ref().map(|w| vec![w.area.clone()]).unwrap_or_default()
    } else {
        payload.location.as_ref().map(|l| l.service_area.clone()).unwrap_or_default()
    }
}

/// Checks the publishing policy after the rate limit has been spent. A
/// withdrawal never reaches here: a suspended member must still be able to
/// take an offering down.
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
    let offering = IntentRef {
        intent_id: &payload.intent_id,
        categories: Some(&payload.categories),
        areas: Some(&areas),
    };
    let views =
        status_cache::load_views(host, settings, now).await.map_err(Response::internal_error)?;
    let mut verdicts: Vec<Value> = Vec::new();
    for (authority, view) in settings.policy.authorities.iter().zip(views.iter()) {
        if view.stale {
            let verdict = MembershipVerdict::Unknown { reason: "authority-stale".to_string() };
            verdicts.push(json!({ "authority": authority, "verdict": verdict }));
            continue;
        }
        let mut row = status_cache::load_cache_row(host, &authority.issuer_did, issuer)
            .await
            .map_err(Response::internal_error)?;
        let state = status_cache::load_state(host, &authority.issuer_did)
            .await
            .map_err(Response::internal_error)?;
        if status_cache::cache_needs_read(
            row.as_ref(),
            state.as_ref(),
            settings.status_cache_secs,
            now,
        ) {
            let _ = status_cache::read_member_status(host, authority, issuer, now).await;
            row = status_cache::load_cache_row(host, &authority.issuer_did, issuer)
                .await
                .map_err(Response::internal_error)?;
        }
        let verdict = status_cache::policy_authority_verdict(
            row.as_ref(),
            authority,
            issuer,
            Some(offering),
            now,
        );
        verdicts.push(json!({ "authority": authority, "verdict": verdict }));
        if matches!(verdict, MembershipVerdict::Valid { .. }) {
            return Ok(());
        }
    }
    Err(Response::invalid_params("this SynOrg does not admit this intent")
        .with_data(json!({ "admission": "not-admitted", "verdicts": verdicts })))
}
