//! The notification queue: enqueue, next-day waits, stops, sending and
//! polling.

use serde::{Deserialize, Serialize};
use serde_json::json;
use syneroym_app_host::{
    AppDataLayer, AppHost, AppQueued,
    types::{
        data_layer::{DataLayerError, IndexType, QueryOptions},
        queued::{CallStatus, QueueOptions, QueuedState},
    },
};
use syneroym_roym_core::{
    clock,
    image::sha256_hex,
    method::{
        NoParams, SiblingError, call_sibling,
        exchange::{ExchangeSettings, MatchingCounts},
        inbox::{
            AddressOutput, MAX_NOTIFY_FRAME_BYTES, NOTIFY_DAY_LIMIT, NotifyInput, NotifyKey,
            NotifyRole, OkOutput, notify_digest,
        },
    },
    paging, services,
    wire_slot::{self, SlotStore, Window},
};

use super::{
    super::{
        NOTIFY_QUEUE, NOTIFY_STOPS, PUBLICATIONS, WIRE_SLOTS, counts, ensure_coll, get_json, idx,
        publication_ops::PublicationRow,
        put_json, search_ops, status_cache,
        status_cache::{AuthorityView, CacheRowMap, ListedGuard},
    },
    queued,
};

mod caps;
#[cfg(test)]
mod tests;

pub(in crate::app) use caps::{QueueCaps, prune_old};

pub(in crate::app) const PENDING_CAP: usize = 5_000;
pub(in crate::app) const FINISHED_CAP: usize = 50_000;
pub(in crate::app) const MAX_SENDS_PER_DRIVE: usize = 20;
pub(in crate::app) const NOTIFY_WINDOW_MS: u64 = 1_500;
pub(in crate::app) const MAX_POLLS_PER_DRIVE: usize = 50;
pub(in crate::app) const RETRY_MAX_SECS: u64 = 7 * 86_400;
pub(in crate::app) const KEEP_MEMORY_SECS: u64 = 30 * 86_400;
pub(in crate::app) const STOP_SECS: u64 = 86_400;
pub(in crate::app) const DAY_SECS: u64 = 86_400;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(in crate::app) enum QueueState {
    Queued,
    Sent,
    Done,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::app) struct QueueRow {
    pub key: String,
    pub role: NotifyRole,
    pub own_intent_id: String,
    pub own_record_id: String,
    pub own_issuer: String,
    pub match_intent_id: String,
    pub matched_record_id: String,
    pub inbox_address: String,
    pub source_exchange: String,
    pub retry_until_secs: u64,
    pub keep_until_secs: u64,
    pub state: QueueState,
    #[serde(default)]
    pub stopped: bool,
    #[serde(default)]
    pub tries: u32,
    pub queued_at_secs: u64,
    #[serde(default)]
    pub not_before_secs: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub daily_limited_day: Option<u64>,
    #[serde(default)]
    pub last_polled_secs: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(in crate::app) struct StopRow {
    pub own_record_id: String,
    pub stopped_at_secs: u64,
}

pub(in crate::app) async fn ensure_queue<H: AppHost>(host: &H) -> Result<(), String> {
    ensure_coll(
        host,
        NOTIFY_QUEUE,
        &[
            idx("state", IndexType::String),
            idx("not_before_secs", IndexType::Numeric),
            idx("own_intent_id", IndexType::String),
            idx("match_intent_id", IndexType::String),
            idx("queued_at_secs", IndexType::Numeric),
            idx("last_polled_secs", IndexType::Numeric),
            idx("keep_until_secs", IndexType::Numeric),
            idx("retry_until_secs", IndexType::Numeric),
        ],
    )
    .await
}

pub(in crate::app) async fn ensure_stops<H: AppHost>(host: &H) -> Result<(), String> {
    ensure_coll(host, NOTIFY_STOPS, &[idx("stopped_at_secs", IndexType::Numeric)]).await
}

/// A stop's collection key: receiver inbox address and own intent id.
pub(in crate::app) fn stop_key(inbox_address: &str, own_intent_id: &str) -> String {
    sha256_hex(format!("{inbox_address}|{own_intent_id}").as_bytes())
}

pub(in crate::app) async fn stop_is_active<H: AppHost>(
    host: &H,
    inbox_address: &str,
    own_intent_id: &str,
    own_record_id: &str,
    now: u64,
) -> Result<bool, String> {
    let id = stop_key(inbox_address, own_intent_id);
    let row: Option<StopRow> = match AppDataLayer::get(host, NOTIFY_STOPS.to_string(), id).await {
        Ok(Some(row)) => {
            serde_json::from_slice(&row.payload).map(Some).map_err(|e| e.to_string())?
        }
        Ok(None) | Err(DataLayerError::CollectionNotFound) => None,
        Err(e) => return Err(e.to_string()),
    };
    Ok(row.is_some_and(|row| {
        row.own_record_id == own_record_id && now < row.stopped_at_secs.saturating_add(STOP_SECS)
    }))
}

pub(in crate::app) async fn write_stop<H: AppHost>(
    host: &H,
    inbox_address: &str,
    own_intent_id: &str,
    own_record_id: &str,
    now: u64,
) -> Result<(), String> {
    ensure_stops(host).await?;
    let id = stop_key(inbox_address, own_intent_id);
    let row = StopRow { own_record_id: own_record_id.to_string(), stopped_at_secs: now };
    put_json(host, NOTIFY_STOPS, &id, &row).await
}

pub(in crate::app) fn queue_id(role: NotifyRole, key: &NotifyKey) -> String {
    format!("nt:{}", notify_digest(key, role))
}

/// One second SlotStore view over the shared wire-slot counters; the key
/// carries its own `day:notify:` prefix.
pub(in crate::app) const NOTIFY_STORE: SlotStore =
    SlotStore { settings: WIRE_SLOTS, salt_id: "salt", counters: WIRE_SLOTS };

pub(in crate::app) struct QueueRequest<'a> {
    pub role: NotifyRole,
    pub own_intent_id: &'a str,
    pub own_record_id: &'a str,
    pub own_issuer: &'a str,
    pub inbox_address: &'a str,
    pub match_intent_id: &'a str,
    pub matched_record_id: &'a str,
    pub matched_envelope: &'a str,
    pub want_closes_at_secs: u64,
    pub source_exchange: &'a str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum EnqueueOutcome {
    Queued,
    Skipped,
    Cut,
    Oversize,
}

fn notify_key_for(request: &QueueRequest<'_>) -> NotifyKey {
    match request.role {
        NotifyRole::Wanter => NotifyKey {
            want_id: request.own_intent_id.to_string(),
            offering_id: request.match_intent_id.to_string(),
            offering_record_id: request.matched_record_id.to_string(),
        },
        NotifyRole::Offerer => NotifyKey {
            want_id: request.match_intent_id.to_string(),
            offering_id: request.own_intent_id.to_string(),
            offering_record_id: request.own_record_id.to_string(),
        },
    }
}

fn notify_input(request: &QueueRequest<'_>, key: NotifyKey, retry_until_secs: u64) -> NotifyInput {
    NotifyInput {
        key,
        role: request.role,
        own_intent_id: request.own_intent_id.to_string(),
        own_issuer: request.own_issuer.to_string(),
        matched: request.matched_envelope.to_string(),
        source_exchange: request.source_exchange.to_string(),
        valid_until_secs: retry_until_secs,
    }
}

pub(in crate::app) fn notify_params(input: &NotifyInput) -> String {
    let frame = json!({ "method": "inbox.notify", "params": input }).to_string();
    json!([frame]).to_string()
}

/// Queues one notification unless a bound or the queue state skips it.
#[cfg(test)]
pub(in crate::app) async fn enqueue<H: AppHost>(
    host: &H,
    request: &QueueRequest<'_>,
    counts: &mut MatchingCounts,
    now: u64,
) -> Result<EnqueueOutcome, String> {
    enqueue_with_caps(host, request, counts, now, PENDING_CAP, FINISHED_CAP).await
}

/// As [`enqueue`], with explicit row caps so tests can prove the bounds
/// without writing thousands of rows.
#[cfg(test)]
pub(in crate::app) async fn enqueue_with_caps<H: AppHost>(
    host: &H,
    request: &QueueRequest<'_>,
    counts: &mut MatchingCounts,
    now: u64,
    pending_cap: usize,
    finished_cap: usize,
) -> Result<EnqueueOutcome, String> {
    let mut caps = QueueCaps::load(host, pending_cap, finished_cap).await?;
    enqueue_with_state(host, request, counts, now, &mut caps).await
}

/// As [`enqueue`], sharing row counts already loaded for a whole job run.
pub(in crate::app) async fn enqueue_with_state<H: AppHost>(
    host: &H,
    request: &QueueRequest<'_>,
    counts: &mut MatchingCounts,
    now: u64,
    caps: &mut QueueCaps,
) -> Result<EnqueueOutcome, String> {
    ensure_queue(host).await?;
    let key = notify_key_for(request);
    let id = queue_id(request.role, &key);
    if stop_is_active(
        host,
        request.inbox_address,
        request.own_intent_id,
        request.own_record_id,
        now,
    )
    .await?
    {
        return Ok(EnqueueOutcome::Skipped);
    }
    if get_json::<H, QueueRow>(host, NOTIFY_QUEUE, &id).await?.is_some() {
        return Ok(EnqueueOutcome::Skipped);
    }
    let retry_until_secs = request.want_closes_at_secs.min(now.saturating_add(RETRY_MAX_SECS));
    let keep_until_secs = request.want_closes_at_secs.min(now.saturating_add(KEEP_MEMORY_SECS));
    let input = notify_input(request, key, retry_until_secs);
    let params = notify_params(&input);
    if params.len() > MAX_NOTIFY_FRAME_BYTES {
        counts.notifications_oversize = counts.notifications_oversize.saturating_add(1);
        return Ok(EnqueueOutcome::Oversize);
    }
    if !caps.reserve(host, counts).await? {
        counts.notifications_cut = counts.notifications_cut.saturating_add(1);
        return Ok(EnqueueOutcome::Cut);
    }
    let row = QueueRow {
        key: id.clone(),
        role: request.role,
        own_intent_id: request.own_intent_id.to_string(),
        own_record_id: request.own_record_id.to_string(),
        own_issuer: request.own_issuer.to_string(),
        match_intent_id: request.match_intent_id.to_string(),
        matched_record_id: request.matched_record_id.to_string(),
        inbox_address: request.inbox_address.to_string(),
        source_exchange: request.source_exchange.to_string(),
        retry_until_secs,
        keep_until_secs,
        state: QueueState::Queued,
        stopped: false,
        tries: 0,
        queued_at_secs: now,
        not_before_secs: 0,
        daily_limited_day: None,
        last_polled_secs: 0,
    };
    put_json(host, NOTIFY_QUEUE, &id, &row).await?;
    caps.record_queued();
    Ok(EnqueueOutcome::Queued)
}

pub(in crate::app) async fn has_work<H: AppHost>(host: &H, now: u64) -> Result<bool, String> {
    let filter = json!({
        "$and": [
            { "state": "queued" },
            { "not_before_secs": { "$lte": now } },
        ]
    })
    .to_string();
    let page = match AppDataLayer::query(
        host,
        NOTIFY_QUEUE.to_string(),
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SendOutcome {
    Attempted,
    Failed,
    DailyLimited,
    Dropped,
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
    ensure_queue(host).await?;
    let mut caps = QueueCaps::load(host, PENDING_CAP, FINISHED_CAP).await?;
    run_with_caps(host, settings, views, now, deadline_ms, warnings, Some(&mut caps)).await
}

pub(in crate::app) async fn run_with_caps<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    views: &[AuthorityView<'_>],
    now: u64,
    deadline_ms: u64,
    warnings: &mut Vec<String>,
    mut caps: Option<&mut QueueCaps>,
) -> Result<bool, String> {
    ensure_queue(host).await?;
    ensure_stops(host).await?;
    let mut counts = counts::load(host).await?;
    let result = async {
        if let Some(caps) = caps.as_mut() {
            caps.enforce_finished(host, &mut counts).await?;
        }
        {
            let mut state = SendRun {
                host,
                settings,
                views,
                now,
                own_inbox: None,
                counts: &mut counts,
                cache_rows: CacheRowMap::new(),
                warnings,
            };
            state.send_due(deadline_ms).await?;
        }
        poll_sent(host, now, deadline_ms, &mut counts, warnings).await
    }
    .await;
    counts::save(host, &counts).await?;
    result?;
    has_work(host, now).await
}

struct SendRun<'a, 'v, H: AppHost> {
    host: &'a H,
    settings: &'a ExchangeSettings,
    views: &'a [AuthorityView<'v>],
    now: u64,
    own_inbox: Option<String>,
    counts: &'a mut MatchingCounts,
    cache_rows: CacheRowMap,
    warnings: &'a mut Vec<String>,
}

impl<H: AppHost> SendRun<'_, '_, H> {
    async fn send_due(&mut self, deadline_ms: u64) -> Result<(), String> {
        let filter = json!({
            "$and": [
                { "state": "queued" },
                { "not_before_secs": { "$lte": self.now } },
            ]
        })
        .to_string();
        let mut rows: Vec<QueueRow> =
            paging::query_all(self.host, NOTIFY_QUEUE, Some(filter)).await?;
        rows.sort_by(|a, b| {
            a.queued_at_secs.cmp(&b.queued_at_secs).then_with(|| a.key.cmp(&b.key))
        });
        let start_ms = clock::now_ms().max(0) as u64;
        let mut sends = 0usize;
        for mut row in rows {
            if sends >= MAX_SENDS_PER_DRIVE {
                break;
            }
            let now_ms = clock::now_ms().max(0) as u64;
            if now_ms >= deadline_ms || now_ms.saturating_sub(start_ms) >= NOTIFY_WINDOW_MS {
                break;
            }
            match self.send_one(&mut row).await {
                Ok(SendOutcome::Attempted | SendOutcome::Failed) => sends += 1,
                Ok(SendOutcome::DailyLimited | SendOutcome::Dropped) => {}
                Err(e) => {
                    self.warnings.push(format!("notify {}: {e}", row.key));
                    row.tries = row.tries.saturating_add(1);
                    row.not_before_secs = self.now.saturating_add(retry_delay_secs(row.tries));
                    if let Err(put_err) = put_json(self.host, NOTIFY_QUEUE, &row.key, &row).await {
                        self.warnings.push(format!("notify {}: {put_err}", row.key));
                    }
                }
            }
        }
        Ok(())
    }

    async fn send_one(&mut self, row: &mut QueueRow) -> Result<SendOutcome, String> {
        let Some(publication) =
            recheck_row(self.host, self.settings, self.views, row, self.now, &mut self.cache_rows)
                .await?
        else {
            delete_row(self.host, &row.key).await?;
            self.counts.dropped_stale = self.counts.dropped_stale.saturating_add(1);
            return Ok(SendOutcome::Dropped);
        };
        let input = NotifyInput {
            key: key_for_row(row),
            role: row.role,
            own_intent_id: row.own_intent_id.clone(),
            own_issuer: row.own_issuer.clone(),
            matched: publication.envelope,
            source_exchange: row.source_exchange.clone(),
            valid_until_secs: row.retry_until_secs,
        };
        let params = notify_params(&input);
        if params.len() > MAX_NOTIFY_FRAME_BYTES {
            delete_row(self.host, &row.key).await?;
            self.counts.notifications_oversize =
                self.counts.notifications_oversize.saturating_add(1);
            return Ok(SendOutcome::Dropped);
        }
        let day_key = format!("day:notify:{}|{}", row.inbox_address, row.own_issuer);
        if let Err(resp) = wire_slot::bump(
            self.host,
            NOTIFY_STORE,
            &day_key,
            self.now,
            NOTIFY_DAY_LIMIT,
            Window::Day,
        )
        .await
        {
            if wire_slot::is_rate_limited(&resp) {
                let bucket = self.now / DAY_SECS;
                row.not_before_secs = bucket.saturating_add(1).saturating_mul(DAY_SECS);
                if row.daily_limited_day != Some(bucket) {
                    self.counts.daily_limited = self.counts.daily_limited.saturating_add(1);
                    row.daily_limited_day = Some(bucket);
                }
                put_json(self.host, NOTIFY_QUEUE, &row.key, row).await?;
                return Ok(SendOutcome::DailyLimited);
            }
            return Err("the notify day counter could not be read".to_string());
        }
        if self.own_address().await.as_deref() == Some(row.inbox_address.as_str()) {
            return self.send_same_node(&input, row, &day_key).await;
        }
        self.send_remote(&input, row, &day_key).await
    }

    async fn own_address(&mut self) -> Option<String> {
        if self.own_inbox.is_some() {
            return self.own_inbox.clone();
        }
        if let Ok(output) = call_sibling::<_, NoParams, AddressOutput>(
            self.host,
            services::INBOX,
            "inbox.address",
            &NoParams {},
        )
        .await
        {
            self.own_inbox = Some(output.address);
        }
        self.own_inbox.clone()
    }

    async fn send_same_node(
        &mut self,
        input: &NotifyInput,
        row: &mut QueueRow,
        day_key: &str,
    ) -> Result<SendOutcome, String> {
        match call_sibling::<_, NotifyInput, OkOutput>(
            self.host,
            services::INBOX,
            "inbox.notify",
            input,
        )
        .await
        {
            Ok(_) => {
                row.state = QueueState::Done;
                row.stopped = false;
                row.tries = row.tries.saturating_add(1);
                put_json(self.host, NOTIFY_QUEUE, &row.key, row).await?;
                Ok(SendOutcome::Attempted)
            }
            Err(SiblingError::Refused(rpc))
                if matches!(rpc.message.as_str(), "rate-limited" | "retry-later") =>
            {
                self.give_day_back(day_key).await?;
                row.not_before_secs = next_day_start(self.now);
                put_json(self.host, NOTIFY_QUEUE, &row.key, row).await?;
                Ok(SendOutcome::DailyLimited)
            }
            Err(SiblingError::Refused(_)) => {
                write_stop(
                    self.host,
                    &row.inbox_address,
                    &row.own_intent_id,
                    &row.own_record_id,
                    self.now,
                )
                .await?;
                row.state = QueueState::Sent;
                row.stopped = true;
                row.tries = row.tries.saturating_add(1);
                put_json(self.host, NOTIFY_QUEUE, &row.key, row).await?;
                self.counts.notifications_stopped =
                    self.counts.notifications_stopped.saturating_add(1);
                Ok(SendOutcome::Attempted)
            }
            Err(e) => self.fail_row(row, day_key, format!("{e}")).await,
        }
    }

    async fn send_remote(
        &mut self,
        input: &NotifyInput,
        row: &mut QueueRow,
        day_key: &str,
    ) -> Result<SendOutcome, String> {
        let frame = json!({ "method": "inbox.notify", "params": input }).to_string();
        let queue =
            QueueOptions { deposit_first: true, retry_until_secs: Some(row.retry_until_secs) };
        if let Err(e) = queued::enqueue(
            self.host,
            row.inbox_address.clone(),
            services::INBOX.interface.to_string(),
            frame,
            row.key.clone(),
            queue,
        )
        .await
        {
            return self.fail_row(row, day_key, format!("inbox.notify enqueue: {e}")).await;
        }
        row.state = QueueState::Sent;
        row.stopped = false;
        row.tries = row.tries.saturating_add(1);
        put_json(self.host, NOTIFY_QUEUE, &row.key, row).await?;
        Ok(SendOutcome::Attempted)
    }

    async fn fail_row(
        &mut self,
        row: &mut QueueRow,
        day_key: &str,
        message: String,
    ) -> Result<SendOutcome, String> {
        self.give_day_back(day_key).await?;
        row.tries = row.tries.saturating_add(1);
        row.not_before_secs = self.now.saturating_add(retry_delay_secs(row.tries));
        put_json(self.host, NOTIFY_QUEUE, &row.key, row).await?;
        self.warnings.push(format!("notify {}: {message}", row.key));
        Ok(SendOutcome::Failed)
    }

    async fn give_day_back(&mut self, day_key: &str) -> Result<(), String> {
        wire_slot::decrement(self.host, NOTIFY_STORE, day_key, self.now, Window::Day)
            .await
            .map_err(|_| "the notify day counter could not be written".to_string())
    }
}

fn next_day_start(now: u64) -> u64 {
    (now / DAY_SECS).saturating_add(1).saturating_mul(DAY_SECS)
}

pub(in crate::app) fn retry_delay_secs(tries: u32) -> u64 {
    let shift = tries.saturating_sub(1).min(6);
    60u64.saturating_mul(1u64 << shift).min(3_600)
}

fn key_for_row(row: &QueueRow) -> NotifyKey {
    match row.role {
        NotifyRole::Wanter => NotifyKey {
            want_id: row.own_intent_id.clone(),
            offering_id: row.match_intent_id.clone(),
            offering_record_id: row.matched_record_id.clone(),
        },
        NotifyRole::Offerer => NotifyKey {
            want_id: row.match_intent_id.clone(),
            offering_id: row.own_intent_id.clone(),
            offering_record_id: row.own_record_id.clone(),
        },
    }
}

async fn recheck_row<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    views: &[AuthorityView<'_>],
    row: &QueueRow,
    now: u64,
    cache_rows: &mut CacheRowMap,
) -> Result<Option<PublicationRow>, String> {
    let Some(publication) =
        get_json::<H, PublicationRow>(host, PUBLICATIONS, &row.matched_record_id).await?
    else {
        return Ok(None);
    };
    if publication.record_id != row.matched_record_id
        || publication.intent_id != row.match_intent_id
    {
        return Ok(None);
    }
    let own_rows = search_ops::rows_for_intent(host, &row.own_intent_id).await?;
    let Some(own_row) = own_rows.iter().find(|r| r.record_id == row.own_record_id) else {
        return Ok(None);
    };
    if own_row.inbox_address.as_deref() != Some(row.inbox_address.as_str()) || !own_row.notify {
        return Ok(None);
    }
    if !listed_row(host, settings, views, own_row, now, cache_rows).await? {
        return Ok(None);
    }
    let matched_rows = search_ops::rows_for_intent(host, &row.match_intent_id).await?;
    let Some(matched_row) = matched_rows.iter().find(|r| r.record_id == row.matched_record_id)
    else {
        return Ok(None);
    };
    if !listed_row(host, settings, views, matched_row, now, cache_rows).await? {
        return Ok(None);
    }
    Ok(Some(publication))
}

async fn listed_row<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    views: &[AuthorityView<'_>],
    row: &search_ops::BrowseIndexRow,
    now: u64,
    cache_rows: &mut CacheRowMap,
) -> Result<bool, String> {
    status_cache::listed(
        host,
        settings,
        views,
        &row.issuer,
        &row.intent_id,
        ListedGuard {
            listed_by: row.listed_by.as_deref(),
            from_secs: row.listed_from_secs,
            until_secs: row.listed_until_secs,
            now,
        },
        cache_rows,
    )
    .await
}

async fn delete_row<H: AppHost>(host: &H, key: &str) -> Result<(), String> {
    AppDataLayer::delete(host, NOTIFY_QUEUE.to_string(), key.to_string())
        .await
        .map_err(|e| e.to_string())
}

async fn poll_sent<H: AppHost>(
    host: &H,
    now: u64,
    deadline_ms: u64,
    counts: &mut MatchingCounts,
    warnings: &mut Vec<String>,
) -> Result<(), String> {
    let filter = json!({
        "$and": [
            { "state": "sent" },
            { "stopped": false },
        ]
    })
    .to_string();
    let mut rows: Vec<QueueRow> = paging::query_all(host, NOTIFY_QUEUE, Some(filter)).await?;
    rows.sort_by(|a, b| {
        a.last_polled_secs.cmp(&b.last_polled_secs).then_with(|| a.key.cmp(&b.key))
    });
    for mut row in rows.into_iter().take(MAX_POLLS_PER_DRIVE) {
        if clock::now_ms().max(0) as u64 >= deadline_ms {
            break;
        }
        let status = match AppQueued::queued_status(host, row.key.clone()).await {
            Ok(status) => status,
            Err(e) => {
                warnings.push(format!("queue status {}: {e}", row.key));
                row.last_polled_secs = now;
                if let Err(put_err) = put_json(host, NOTIFY_QUEUE, &row.key, &row).await {
                    warnings.push(format!("queue status row {}: {put_err}", row.key));
                }
                continue;
            }
        };
        if let Err(e) = poll_one(host, &mut row, status, now, counts).await {
            warnings.push(format!("poll {}: {e}", row.key));
        }
    }
    Ok(())
}

async fn poll_one<H: AppHost>(
    host: &H,
    row: &mut QueueRow,
    status: Option<CallStatus>,
    now: u64,
    counts: &mut MatchingCounts,
) -> Result<(), String> {
    let Some(status) = status else {
        row.state = QueueState::Done;
        row.last_polled_secs = now;
        put_json(host, NOTIFY_QUEUE, &row.key, row).await?;
        return Ok(());
    };
    match status.state {
        QueuedState::Delivered => {
            row.state = QueueState::Done;
            row.last_polled_secs = now;
            put_json(host, NOTIFY_QUEUE, &row.key, row).await?;
        }
        QueuedState::Rejected { .. } => {
            write_stop(host, &row.inbox_address, &row.own_intent_id, &row.own_record_id, now)
                .await?;
            row.stopped = true;
            row.last_polled_secs = now;
            put_json(host, NOTIFY_QUEUE, &row.key, row).await?;
            counts.notifications_stopped = counts.notifications_stopped.saturating_add(1);
        }
        QueuedState::GivenUp => {
            delete_row(host, &row.key).await?;
        }
        QueuedState::Pending | QueuedState::Deposited => {
            row.last_polled_secs = now;
            put_json(host, NOTIFY_QUEUE, &row.key, row).await?;
        }
    }
    Ok(())
}
