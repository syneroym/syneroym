//! The feed and policy-rewrite part of `exchange.drive`. Every failure here
//! becomes a drive warning so the allow-list push, match jobs and the
//! notification queue still run.

use std::{collections::HashSet, fmt};

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    clock,
    method::exchange::{AuthorityRef, ExchangeSettings},
};

use super::{
    super::{
        issuer_did,
        status_cache::{self, MAX_DRIVE_ROUNDS},
    },
    rounds,
};

pub(in crate::app) struct FeedOutcome {
    pub rounds: u32,
    pub again: bool,
    pub warnings: Vec<String>,
}

pub(in crate::app) async fn run<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    deadline_ms: u64,
) -> FeedOutcome {
    let mut warnings = Vec::new();
    let mut again = false;
    if let Err(e) = rounds::remove_dropped_authorities(host, settings).await {
        warnings.push(format!("dropped-authorities: {e}"));
    }
    let now = clock::now_secs();
    match status_cache::refresh_staleness(host, settings, now).await {
        Ok(marked) => again |= marked,
        Err(e) => warnings.push(format!("staleness: {e}")),
    }
    let own_issuer = issuer_did(host).await;
    let (own, remote) = rounds::split_authorities(settings, own_issuer.as_deref());
    let rotation = match rounds::load_rotation(host).await {
        Ok(r) => r,
        Err(e) => {
            warnings.push(format!("feed-rotation: {e}"));
            return FeedOutcome { rounds: 0, again, warnings };
        }
    };
    let remote_rotated = rounds::rotate(remote, rotation);
    let views = match status_cache::load_views(host, settings, now).await {
        Ok(views) => views,
        Err(e) => {
            warnings.push(format!("status-views: {e}"));
            return FeedOutcome { rounds: 0, again, warnings };
        }
    };
    let mut failed_this_drive: HashSet<String> = HashSet::new();
    let feed_round = FeedRound {
        host,
        settings,
        views: &views,
        own,
        remote_rotated: &remote_rotated,
        own_issuer: own_issuer.as_deref(),
        deadline_ms,
    };
    let (rounds_run, own_again, feed_again) =
        run_rounds(&feed_round, &mut failed_this_drive, &mut warnings).await;
    again |= feed_again | own_again;
    match status_cache::refresh_staleness(host, settings, clock::now_secs()).await {
        Ok(marked) => again |= marked,
        Err(e) => warnings.push(format!("staleness: {e}")),
    }
    let fresh_views = match status_cache::load_views(host, settings, clock::now_secs()).await {
        Ok(views) => views,
        Err(e) => {
            warnings.push(format!("status-views: {e}"));
            return FeedOutcome { rounds: rounds_run, again, warnings };
        }
    };
    match status_cache::finish_policy_rewrite(host, settings, &fresh_views, deadline_ms).await {
        Ok(more) => again |= more,
        Err(e) => warnings.push(format!("policy-rewrite: {e}")),
    }
    match rounds::any_remote_still_due(
        host,
        settings,
        &remote_rotated,
        &failed_this_drive,
        clock::now_secs(),
    )
    .await
    {
        Ok(due) => again |= due,
        Err(e) => warnings.push(format!("feed-due: {e}")),
    }
    if let Err(e) = rounds::advance_rotation(host, rotation).await {
        warnings.push(format!("feed-rotation: {e}"));
    }
    FeedOutcome { rounds: rounds_run, again, warnings }
}

struct FeedRound<'a, 'v, H: AppHost> {
    host: &'a H,
    settings: &'a ExchangeSettings,
    views: &'a [status_cache::AuthorityView<'v>],
    own: Option<&'a AuthorityRef>,
    remote_rotated: &'a [&'a AuthorityRef],
    own_issuer: Option<&'a str>,
    deadline_ms: u64,
}

async fn run_rounds<H: AppHost>(
    feed: &FeedRound<'_, '_, H>,
    failed_this_drive: &mut HashSet<String>,
    warnings: &mut Vec<String>,
) -> (u32, bool, bool) {
    let mut rounds_run = 0u32;
    let mut own_again = false;
    let mut again = false;
    while rounds_run < MAX_DRIVE_ROUNDS && (clock::now_ms().max(0) as u64) < feed.deadline_ms {
        let mut did_work = false;
        if let Some(own_authority) = feed.own
            && !failed_this_drive.contains(&own_authority.issuer_did)
            && let Some(Some(outcome)) = rounds::run_own_round(
                feed.host,
                feed.settings,
                feed.views,
                own_authority,
                feed.deadline_ms,
            )
            .await
            .map_err_as_warning(warnings, "own-feed")
        {
            did_work |= outcome.more && !outcome.failed;
            if outcome.failed {
                failed_this_drive.insert(own_authority.issuer_did.clone());
            }
            own_again = outcome.more && !outcome.failed;
        }
        let works = rounds::plan_remote_works(
            feed.host,
            feed.settings,
            feed.remote_rotated,
            feed.own_issuer,
            clock::now_secs(),
            rounds_run,
            failed_this_drive,
        )
        .await
        .map_err_as_warning(warnings, "remote-feed-plan");
        if let Some(works) = works
            && let Some(Some(result)) = rounds::run_remote_round(
                feed.host,
                feed.settings,
                feed.views,
                works,
                feed.deadline_ms,
            )
            .await
            .map_err_as_warning(warnings, "remote-feed")
        {
            did_work |= result.did_work;
            for (issuer_did, failed) in result.failed {
                if failed {
                    failed_this_drive.insert(issuer_did);
                }
            }
        }
        rounds_run += 1;
        if !did_work {
            break;
        }
    }
    if own_again {
        again = true;
    }
    (rounds_run, own_again, again)
}

trait WarnResult<T> {
    fn map_err_as_warning(self, warnings: &mut Vec<String>, label: &str) -> Option<T>;
}

impl<T, E: fmt::Display> WarnResult<T> for Result<T, E> {
    fn map_err_as_warning(self, warnings: &mut Vec<String>, label: &str) -> Option<T> {
        match self {
            Ok(value) => Some(value),
            Err(e) => {
                warnings.push(format!("{label}: {e}"));
                None
            }
        }
    }
}
