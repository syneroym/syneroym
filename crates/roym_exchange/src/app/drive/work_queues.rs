//! After the feed rounds: the allow-list push (every node) and the matching
//! and notification steps (an exchange node).

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    clock, exchange::DEFAULT_SOURCE_TIMEOUT_MS, method::exchange::ExchangeSettings,
};

use super::{
    super::{counts, matching_jobs, status_cache, warning_log},
    allow_list, notify_queue,
};

pub(in crate::app) const MATCH_RESERVE_MS: u64 = 1_700;

pub(in crate::app) async fn run<H: AppHost>(
    host: &H,
    deadline_ms: u64,
    settings: Option<&ExchangeSettings>,
) -> (bool, Vec<String>) {
    let mut warnings = warning_log::take(host).await;
    let now = clock::now_secs();
    if let Err(e) = allow_list::push(host, None, now).await {
        warnings.push(format!("allow-list: {e}"));
    }
    let Some(settings) = settings else {
        return (false, warnings);
    };
    let views = match status_cache::load_views(host, settings, now).await {
        Ok(views) => views,
        Err(e) => {
            warnings.push(format!("status-views: {e}"));
            return (false, warnings);
        }
    };
    let before = counts::load(host).await.unwrap_or_default();
    let mut again = false;
    let job_due = match matching_jobs::has_work(host, now).await {
        Ok(due) => due,
        Err(e) => {
            warnings.push(format!("matching-jobs: {e}"));
            false
        }
    };
    let mut caps = if job_due {
        match notify_queue::QueueCaps::load(
            host,
            notify_queue::PENDING_CAP,
            notify_queue::FINISHED_CAP,
        )
        .await
        {
            Ok(caps) => Some(caps),
            Err(e) => {
                warnings.push(format!("notify-queue: {e}"));
                return (false, warnings);
            }
        }
    } else {
        None
    };
    if job_due && let Some(caps) = caps.as_mut() {
        match matching_jobs::run_with_caps(
            host,
            settings,
            &views,
            now,
            deadline_ms,
            &mut warnings,
            caps,
        )
        .await
        {
            Ok(more) => again |= more,
            Err(e) => warnings.push(format!("matching-jobs: {e}")),
        }
    }
    match notify_queue::run_with_caps(
        host,
        settings,
        &views,
        now,
        deadline_ms,
        &mut warnings,
        caps.as_mut(),
    )
    .await
    {
        Ok(more) => again |= more,
        Err(e) => warnings.push(format!("notify-queue: {e}")),
    }
    if let Ok(after) = counts::load(host).await
        && after.notifications_evicted > before.notifications_evicted
    {
        warnings.push("notifications: finished rows evicted at the cap".to_string());
    }
    (again, warnings)
}

/// The feed gets the whole drive time except a reserve when new work waits.
/// On a short drive the reserve never cuts below one feed call timeout; else
/// a queued job would make the feed skip every drive until the job is gone.
pub(in crate::app) async fn feed_deadline<H: AppHost>(
    host: &H,
    deadline_ms: u64,
    now: u64,
    warnings: &mut Vec<String>,
) -> u64 {
    let jobs = match matching_jobs::has_work(host, now).await {
        Ok(work) => work,
        Err(e) => {
            warnings.push(format!("matching-jobs: {e}"));
            false
        }
    };
    let queue = match notify_queue::has_work(host, now).await {
        Ok(work) => work,
        Err(e) => {
            warnings.push(format!("notify-queue: {e}"));
            false
        }
    };
    if !(jobs || queue) {
        return deadline_ms;
    }
    let reserved = deadline_ms.saturating_sub(MATCH_RESERVE_MS);
    // The feed does some work before its first call, so leave a small margin
    // above one call timeout.
    let one_call = clock::now_ms().max(0) as u64 + u64::from(DEFAULT_SOURCE_TIMEOUT_MS) + 250;
    reserved.max(one_call).min(deadline_ms)
}
