//! Staleness of membership authorities and the per-call authority views.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    exchange::STATUS_STALE_SECS,
    method::exchange::{AuthorityRef, ExchangeSettings},
};

use super::{AuthorityState, load_state, mark_policy_rewrite, save_state};

/// One policy authority with its stale flag for the current guest call.
pub(in crate::app) struct AuthorityView<'a> {
    pub(in crate::app) authority: &'a AuthorityRef,
    pub(in crate::app) stale: bool,
}

/// An authority is stale when it has a state row and its feed has not
/// answered for longer than the stale limit.
pub(in crate::app) fn is_stale(
    state: Option<&AuthorityState>,
    now: u64,
    status_cache_secs: u64,
) -> bool {
    let Some(state) = state else {
        return false;
    };
    let limit = STATUS_STALE_SECS.max(status_cache_secs.saturating_mul(2));
    let answered_at = state.last_ok_secs.or(state.first_seen_secs).unwrap_or(now);
    now.saturating_sub(answered_at) > limit
}

/// Loads each policy authority's view once for one guest call.
pub(in crate::app) async fn load_views<'a, H: AppHost>(
    host: &H,
    settings: &'a ExchangeSettings,
    now: u64,
) -> Result<Vec<AuthorityView<'a>>, String> {
    let mut views = Vec::with_capacity(settings.policy.authorities.len());
    for authority in &settings.policy.authorities {
        let state = load_state(host, &authority.issuer_did).await?;
        let stale = is_stale(state.as_ref(), now, settings.status_cache_secs);
        views.push(AuthorityView { authority, stale });
    }
    Ok(views)
}

/// Refreshes each authority's stored stale flag. A flip starts the window
/// rewrite for the whole index; returns true when any flag flipped.
pub(in crate::app) async fn refresh_staleness<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    now: u64,
) -> Result<bool, String> {
    let mut flipped = false;
    for authority in &settings.policy.authorities {
        let Some(mut state) = load_state(host, &authority.issuer_did).await? else {
            continue;
        };
        let mut changed = false;
        if state.last_ok_secs.is_none() && state.first_seen_secs.is_none() {
            state.first_seen_secs = Some(now);
            changed = true;
        }
        let stale = is_stale(Some(&state), now, settings.status_cache_secs);
        if state.stale != stale {
            state.stale = stale;
            changed = true;
            flipped = true;
        }
        if changed {
            save_state(host, &authority.issuer_did, &state).await?;
        }
    }
    if flipped {
        mark_policy_rewrite(host).await?;
    }
    Ok(flipped)
}

/// True when the policy authority named by `issuer_did` is stale in the
/// loaded views.
pub(in crate::app) fn view_is_stale(views: &[AuthorityView<'_>], issuer_did: &str) -> bool {
    views.iter().find(|view| view.authority.issuer_did == issuer_did).is_some_and(|view| view.stale)
}
