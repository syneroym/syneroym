//! How each listed authority reads: the public summary in `exchange.info`
//! and the owner's full state in `exchange.authority-states`.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    clock,
    envelope::Response,
    method::{
        NoParams, Reply,
        exchange::{
            AuthorityRef, AuthorityStateView, AuthorityStatesOutput, AuthorityStatusView,
            ExchangeSettings,
        },
    },
};

use super::load_settings;
use crate::app::status_cache::{self, AuthorityState};

/// One policy authority with its stored state and whether it is stale now.
pub(super) struct AuthorityRow {
    authority: AuthorityRef,
    state: Option<AuthorityState>,
    stale: bool,
}

/// Loads each policy authority's state once. Staleness is worked out at
/// `now`, not read from the stored flag, which only changes in a drive.
pub(super) async fn load<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    now: u64,
) -> Result<Vec<AuthorityRow>, String> {
    let mut rows = Vec::with_capacity(settings.policy.authorities.len());
    for authority in &settings.policy.authorities {
        let state = status_cache::load_state(host, &authority.issuer_did).await?;
        let stale = status_cache::is_stale(state.as_ref(), now, settings.status_cache_secs);
        rows.push(AuthorityRow { authority: authority.clone(), state, stale });
    }
    Ok(rows)
}

/// The summary a stranger may see. It never carries `last_error`.
pub(super) fn status_views(rows: &[AuthorityRow]) -> Vec<AuthorityStatusView> {
    rows.iter()
        .map(|row| AuthorityStatusView {
            issuer_did: row.authority.issuer_did.clone(),
            label: row.authority.label.clone(),
            last_ok_secs: row.state.as_ref().and_then(|s| s.last_ok_secs),
            stale: row.stale,
        })
        .collect()
}

fn state_view(row: &AuthorityRow) -> AuthorityStateView {
    let state = row.state.as_ref();
    AuthorityStateView {
        issuer_did: row.authority.issuer_did.clone(),
        address: row.authority.address.clone(),
        label: row.authority.label.clone(),
        last_ok_secs: state.and_then(|s| s.last_ok_secs),
        last_full_secs: state.and_then(|s| s.last_full_secs),
        first_seen_secs: state.and_then(|s| s.first_seen_secs),
        last_error: state.and_then(|s| s.last_error.clone()),
        stale: row.stale,
        reading: state.is_some_and(|s| {
            s.pass_started_at.is_some()
                || s.after_member.is_some()
                || s.full_read_started_secs.is_some()
        }),
    }
}

/// `exchange.authority-states`: the owner's view of every listed authority.
pub(crate) async fn authority_states<H: AppHost>(
    host: &H,
    _input: NoParams,
) -> Reply<AuthorityStatesOutput> {
    let Some(settings) = load_settings(host).await.map_err(Response::internal_error)? else {
        return Ok(AuthorityStatesOutput { authorities: Vec::new() });
    };
    let rows = load(host, &settings, clock::now_secs()).await.map_err(Response::internal_error)?;
    Ok(AuthorityStatesOutput { authorities: rows.iter().map(state_view).collect() })
}
