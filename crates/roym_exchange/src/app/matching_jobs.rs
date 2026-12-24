//! Match jobs: written by `exchange.publish` for a new active version and
//! worked by `exchange.drive`, one job at a time.

use std::mem;

use serde::{Deserialize, Serialize};
use serde_json::json;
use syneroym_app_host::{
    AppDataLayer, AppHost,
    types::data_layer::{DataLayerError, IndexType, QueryOptions},
};
use syneroym_roym_core::{
    admit, clock,
    envelope::Response,
    intent::IntentKind,
    method::exchange::{ExchangeSettings, MatchingCounts},
    paging,
    taxonomy::{self, Taxonomy},
};

use super::{
    MATCH_JOBS, NOTIFY_QUEUE, PUBLICATIONS, counts,
    drive::notify_queue::{self, QueueCaps, QueueRow, QueueState, retry_delay_secs},
    ensure_coll,
    friends::{self, wants::ForwardedWant},
    get_json, idx,
    publication_ops::PublicationRow,
    put_json,
    status_cache::{AuthorityView, CacheRowMap},
};

mod forwarded;
mod offering;
#[cfg(test)]
pub(in crate::app) mod tests;
mod want;

pub(in crate::app) const MAX_JOBS_PER_DRIVE: usize = 2;
pub(in crate::app) const JOB_MAX_AGE_SECS: u64 = 7 * 86_400;
pub(in crate::app) const NOTIFY_FLOOR_MS: u64 = 800;
pub(in crate::app) const MAX_WANTS_PER_OFFERING: usize = 500;
pub(in crate::app) const MAX_OFFERINGS_PER_WANT: usize = 500;
pub(in crate::app) const MAX_CANDIDATE_ROWS: usize = 800;
pub(in crate::app) const CANDIDATE_PAGE: u32 = 100;
pub(in crate::app) const MAX_NOTIFICATIONS_PER_JOB: usize = 50;
pub(in crate::app) const MATCH_JOBS_CAP: usize = 5_000;
pub(in crate::app) const MAX_JOB_TRIES: u32 = 5;

/// The verified fields of the version whose publish wrote a match job.
pub(in crate::app) struct PublishedVersion {
    pub intent_id: String,
    pub record_id: String,
    pub kind: IntentKind,
    pub inbox_address: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(in crate::app) struct MatchJob {
    pub intent_id: String,
    pub record_id: String,
    pub kind: IntentKind,
    pub queued_at_secs: u64,
    #[serde(default)]
    pub tries: u32,
    #[serde(default)]
    pub not_before_secs: u64,
    /// The friend exchange whose want this is. `None` for a publication here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forwarder: Option<String>,
}

pub(in crate::app) struct JobContext<'a, 'v, H: AppHost> {
    pub host: &'a H,
    pub settings: &'a ExchangeSettings,
    pub views: &'a [AuthorityView<'v>],
    pub now: u64,
    pub taxonomy: &'a Taxonomy,
    pub source_exchange: &'a str,
    pub counts: &'a mut MatchingCounts,
    pub cache_rows: CacheRowMap,
    pub queue_caps: &'a mut QueueCaps,
}

/// Tracks the 50-notification bound of one job and counts its cut once.
pub(in crate::app) struct NotificationBudget {
    used: usize,
    cut_counted: bool,
}

impl NotificationBudget {
    pub(in crate::app) fn new() -> Self {
        Self { used: 0, cut_counted: false }
    }

    pub(in crate::app) fn is_full(&self) -> bool {
        self.used >= MAX_NOTIFICATIONS_PER_JOB
    }

    pub(in crate::app) fn note_cut(&mut self, counts: &mut MatchingCounts) {
        if !self.cut_counted {
            counts.notifications_cut = counts.notifications_cut.saturating_add(1);
            self.cut_counted = true;
        }
    }

    pub(in crate::app) fn record_queued(&mut self) {
        self.used = self.used.saturating_add(1);
    }
}

pub(in crate::app) async fn ensure_jobs<H: AppHost>(host: &H) -> Result<(), String> {
    ensure_coll(host, MATCH_JOBS, &[idx("queued_at_secs", IndexType::Numeric)]).await
}

pub(in crate::app) async fn has_work<H: AppHost>(host: &H, now: u64) -> Result<bool, String> {
    let filter = json!({ "not_before_secs": { "$lte": now } }).to_string();
    let page = match AppDataLayer::query(
        host,
        MATCH_JOBS.to_string(),
        QueryOptions { filter: Some(filter), limit: Some(1), cursor: None },
    )
    .await
    {
        Ok(page) => page,
        Err(DataLayerError::CollectionNotFound) => return Ok(false),
        Err(e) => return Err(e.to_string()),
    };
    Ok(!page.records.is_empty())
}

pub(in crate::app) async fn after_publish<H: AppHost>(
    host: &H,
    version: &PublishedVersion,
    same_version: bool,
    now: u64,
) -> Result<(), String> {
    if same_version {
        return Ok(());
    }
    ensure_jobs(host).await?;
    notify_queue::ensure_queue(host).await?;
    let mut counts = counts::load(host).await?;
    delete_stale_queue_rows(host, version).await?;
    write_job(host, version, now, &mut counts).await?;
    counts::save(host, &counts).await?;
    let _ = host
        .record_event(
            "exchange.job".to_string(),
            version.intent_id.clone(),
            Some(version.record_id.clone()),
        )
        .await;
    Ok(())
}

async fn delete_stale_queue_rows<H: AppHost>(
    host: &H,
    version: &PublishedVersion,
) -> Result<(), String> {
    let filter = json!({
        "$or": [
            { "own_intent_id": version.intent_id },
            { "match_intent_id": version.intent_id },
        ]
    })
    .to_string();
    let rows: Vec<(String, QueueRow)> =
        paging::query_all_with_ids(host, NOTIFY_QUEUE, Some(filter)).await?;
    for (id, row) in rows {
        let queued = row.state == QueueState::Queued;
        let own = row.own_intent_id == version.intent_id;
        let address_changed =
            own && Some(row.inbox_address.as_str()) != version.inbox_address.as_deref();
        if queued || address_changed {
            AppDataLayer::delete(host, NOTIFY_QUEUE.to_string(), id)
                .await
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

async fn write_job<H: AppHost>(
    host: &H,
    version: &PublishedVersion,
    now: u64,
    counts: &mut MatchingCounts,
) -> Result<(), String> {
    let exists = get_json::<H, MatchJob>(host, MATCH_JOBS, &version.intent_id).await?.is_some();
    if !exists && paging::count(host, MATCH_JOBS, None).await? >= MATCH_JOBS_CAP {
        let mut rows: Vec<(String, MatchJob)> =
            paging::query_all_with_ids(host, MATCH_JOBS, None).await?;
        // Friends' jobs have their own bound, one for each want they keep here.
        rows.retain(|(_, job)| job.forwarder.is_none());
        rows.sort_by(|a, b| {
            a.1.queued_at_secs.cmp(&b.1.queued_at_secs).then_with(|| a.0.cmp(&b.0))
        });
        let excess = (rows.len() + 1).saturating_sub(MATCH_JOBS_CAP);
        for (id, _) in rows.into_iter().take(excess) {
            AppDataLayer::delete(host, MATCH_JOBS.to_string(), id)
                .await
                .map_err(|e| e.to_string())?;
            counts.jobs_dropped = counts.jobs_dropped.saturating_add(1);
        }
    }
    let job = MatchJob {
        intent_id: version.intent_id.clone(),
        record_id: version.record_id.clone(),
        kind: version.kind,
        queued_at_secs: now,
        tries: 0,
        not_before_secs: 0,
        forwarder: None,
    };
    put_json(host, MATCH_JOBS, &version.intent_id, &job).await
}

/// Intent ids start with `int_`, so this key is never an own job's.
fn forwarded_job_key(forwarder: &str, intent_id: &str) -> String {
    format!("fwd|{}", friends::forwarded_key(forwarder, intent_id))
}

pub(in crate::app) async fn queue_forwarded<H: AppHost>(
    host: &H,
    want: &ForwardedWant,
) -> Result<(), String> {
    ensure_jobs(host).await?;
    let job = MatchJob {
        intent_id: want.intent_id.clone(),
        record_id: want.record_id.clone(),
        kind: IntentKind::Want,
        queued_at_secs: want.received_at_secs,
        tries: 0,
        not_before_secs: 0,
        forwarder: Some(want.forwarder.clone()),
    };
    let key = forwarded_job_key(&want.forwarder, &want.intent_id);
    put_json(host, MATCH_JOBS, &key, &job).await
}

pub(in crate::app) async fn forget_forwarded<H: AppHost>(
    host: &H,
    forwarder: &str,
    intent_id: &str,
) -> Result<(), String> {
    ensure_jobs(host).await?;
    AppDataLayer::delete(host, MATCH_JOBS.to_string(), forwarded_job_key(forwarder, intent_id))
        .await
        .map_err(|e| e.to_string())
}

pub(in crate::app) async fn forget_friend<H: AppHost>(
    host: &H,
    forwarder: &str,
) -> Result<(), String> {
    ensure_jobs(host).await?;
    let filter = json!({ "forwarder": forwarder }).to_string();
    AppDataLayer::delete_many(host, MATCH_JOBS.to_string(), filter)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

pub(in crate::app) async fn forget<H: AppHost>(host: &H, intent_id: &str) -> Result<(), String> {
    ensure_jobs(host).await?;
    notify_queue::ensure_queue(host).await?;
    AppDataLayer::delete(host, MATCH_JOBS.to_string(), intent_id.to_string())
        .await
        .map_err(|e| e.to_string())?;
    let filter = json!({
        "$or": [
            { "own_intent_id": intent_id },
            { "match_intent_id": intent_id },
        ]
    })
    .to_string();
    AppDataLayer::delete_many(host, NOTIFY_QUEUE.to_string(), filter)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(test)]
pub(in crate::app) async fn run<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    views: &[AuthorityView<'_>],
    now: u64,
    deadline_ms: u64,
    warnings: &mut Vec<String>,
) -> Result<bool, String> {
    notify_queue::ensure_queue(host).await?;
    let mut queue_caps =
        QueueCaps::load(host, notify_queue::PENDING_CAP, notify_queue::FINISHED_CAP).await?;
    run_with_caps(host, settings, views, now, deadline_ms, warnings, &mut queue_caps).await
}

pub(in crate::app) async fn run_with_caps<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    views: &[AuthorityView<'_>],
    now: u64,
    deadline_ms: u64,
    warnings: &mut Vec<String>,
    queue_caps: &mut QueueCaps,
) -> Result<bool, String> {
    ensure_jobs(host).await?;
    notify_queue::ensure_queue(host).await?;
    let Some(taxonomy) = taxonomy::base() else {
        return Err("the base taxonomy did not load".to_string());
    };
    let mut counts = counts::load(host).await?;
    let source_exchange = admit::service_id(host).await;
    let result = JobRun {
        host,
        settings,
        views,
        now,
        deadline_ms,
        taxonomy,
        source_exchange: &source_exchange,
        counts: &mut counts,
        queue_caps,
    }
    .run(warnings)
    .await;
    counts::save(host, &counts).await?;
    result?;
    has_work(host, now).await
}

struct JobRun<'a, 'v, H: AppHost> {
    host: &'a H,
    settings: &'a ExchangeSettings,
    views: &'a [AuthorityView<'v>],
    now: u64,
    deadline_ms: u64,
    taxonomy: &'a Taxonomy,
    source_exchange: &'a str,
    counts: &'a mut MatchingCounts,
    queue_caps: &'a mut QueueCaps,
}

impl<H: AppHost> JobRun<'_, '_, H> {
    async fn run(self, warnings: &mut Vec<String>) -> Result<(), String> {
        let filter = json!({ "not_before_secs": { "$lte": self.now } }).to_string();
        let mut jobs: Vec<(String, MatchJob)> =
            paging::query_all_with_ids(self.host, MATCH_JOBS, Some(filter)).await?;
        // This exchange's own people come before a friend's.
        jobs.sort_by(|a, b| {
            a.1.forwarder
                .is_some()
                .cmp(&b.1.forwarder.is_some())
                .then_with(|| a.1.tries.cmp(&b.1.tries))
                .then_with(|| a.1.queued_at_secs.cmp(&b.1.queued_at_secs))
                .then_with(|| a.0.cmp(&b.0))
        });
        let mut cache_rows = CacheRowMap::new();
        for (worked, (key, mut job)) in jobs.into_iter().enumerate() {
            if worked >= MAX_JOBS_PER_DRIVE {
                break;
            }
            let now_ms = clock::now_ms().max(0) as u64;
            if now_ms >= self.deadline_ms
                || self.deadline_ms.saturating_sub(now_ms) < NOTIFY_FLOOR_MS
            {
                break;
            }
            if self.now.saturating_sub(job.queued_at_secs) > JOB_MAX_AGE_SECS {
                AppDataLayer::delete(self.host, MATCH_JOBS.to_string(), key)
                    .await
                    .map_err(|e| e.to_string())?;
                continue;
            }
            let result = {
                let cache = mem::take(&mut cache_rows);
                let mut ctx = JobContext {
                    host: self.host,
                    settings: self.settings,
                    views: self.views,
                    now: self.now,
                    taxonomy: self.taxonomy,
                    source_exchange: self.source_exchange,
                    counts: &mut *self.counts,
                    cache_rows: cache,
                    queue_caps: &mut *self.queue_caps,
                };
                let outcome = match (&job.forwarder, job.kind) {
                    (Some(_), _) => forwarded::run(&mut ctx, &job).await,
                    (None, IntentKind::Offer) => offering::run(&mut ctx, &job).await,
                    (None, IntentKind::Want) => want::run(&mut ctx, &job).await,
                };
                cache_rows = ctx.cache_rows;
                outcome
            };
            match result {
                Ok(()) => {
                    AppDataLayer::delete(self.host, MATCH_JOBS.to_string(), key)
                        .await
                        .map_err(|e| e.to_string())?;
                }
                Err(e) => {
                    warnings.push(format!("match job {}: {e}", job.intent_id));
                    job.tries = job.tries.saturating_add(1);
                    if job.tries >= MAX_JOB_TRIES {
                        AppDataLayer::delete(self.host, MATCH_JOBS.to_string(), key)
                            .await
                            .map_err(|e| e.to_string())?;
                        self.counts.jobs_dropped = self.counts.jobs_dropped.saturating_add(1);
                    } else {
                        job.not_before_secs = self.now.saturating_add(retry_delay_secs(job.tries));
                        put_json(self.host, MATCH_JOBS, &key, &job).await?;
                    }
                }
            }
        }
        Ok(())
    }
}

pub(in crate::app) async fn matched_publication<H: AppHost>(
    host: &H,
    job: &MatchJob,
) -> Result<Option<PublicationRow>, String> {
    let Some(publication) =
        get_json::<H, PublicationRow>(host, PUBLICATIONS, &job.record_id).await?
    else {
        return Ok(None);
    };
    if publication.record_id != job.record_id || publication.intent_id != job.intent_id {
        return Ok(None);
    }
    Ok(Some(publication))
}

fn response_message(response: Response) -> String {
    response
        .error
        .map(|error| error.message)
        .unwrap_or_else(|| "the offering read failed".to_string())
}
