//! Notification queue caps and pruning.

use std::collections::BinaryHeap;

use serde_json::{Value, json};
use syneroym_app_host::{
    AppDataLayer, AppHost,
    types::data_layer::{DataLayerError, QueryOptions},
};
use syneroym_roym_core::{method::exchange::MatchingCounts, paging};

use super::{
    DAY_SECS, NOTIFY_QUEUE, NOTIFY_STOPS, QueueRow, STOP_SECS, ensure_queue, ensure_stops,
};

/// Rows deleted per prune query in one drive.
const PRUNE_BATCH: u32 = 200;
/// Rows read per page while evicting finished rows.
const EVICT_PAGE: u32 = 200;
/// Oldest finished rows evicted together when their cap is reached.
const EVICT_BATCH: usize = 100;

fn pending_filter() -> String {
    json!({ "$or": [
        { "state": "queued" },
        { "$and": [{ "state": "sent" }, { "stopped": { "$ne": true } }] },
    ] })
    .to_string()
}

fn finished_filter() -> String {
    json!({ "$or": [
        { "state": "done" },
        { "$and": [{ "state": "sent" }, { "stopped": true }] },
    ] })
    .to_string()
}

/// Pending and finished row counts read once per job or drive.
#[derive(Debug, Clone, Copy)]
pub(in crate::app) struct QueueCaps {
    pending_cap: usize,
    finished_cap: usize,
    pending: usize,
    finished: usize,
}

impl QueueCaps {
    pub(in crate::app) async fn load<H: AppHost>(
        host: &H,
        pending_cap: usize,
        finished_cap: usize,
    ) -> Result<Self, String> {
        let pending = paging::count(host, NOTIFY_QUEUE, Some(pending_filter())).await?;
        let finished = paging::count(host, NOTIFY_QUEUE, Some(finished_filter())).await?;
        Ok(Self { pending_cap, finished_cap, pending, finished })
    }

    /// Reserves room for one new queued row, evicting finished rows first
    /// when their own cap is full.
    pub(in crate::app) async fn reserve<H: AppHost>(
        &mut self,
        host: &H,
        counts: &mut MatchingCounts,
    ) -> Result<bool, String> {
        if self.pending >= self.pending_cap {
            return Ok(false);
        }
        if self.finished >= self.finished_cap {
            let needed = self.finished + 1 - self.finished_cap;
            let batch = if self.finished_cap >= EVICT_BATCH { EVICT_BATCH } else { 1 };
            let excess = needed.max(batch.min(self.finished));
            evict_finished(host, excess, counts).await?;
            self.finished = self.finished.saturating_sub(excess);
        }
        Ok(true)
    }

    pub(in crate::app) fn record_queued(&mut self) {
        self.pending = self.pending.saturating_add(1);
    }

    pub(in crate::app) async fn enforce_finished<H: AppHost>(
        &mut self,
        host: &H,
        counts: &mut MatchingCounts,
    ) -> Result<(), String> {
        if self.finished > self.finished_cap {
            let excess = self.finished - self.finished_cap;
            evict_finished(host, excess, counts).await?;
            self.finished = self.finished_cap;
        }
        Ok(())
    }
}

async fn evict_finished<H: AppHost>(
    host: &H,
    excess: usize,
    counts: &mut MatchingCounts,
) -> Result<(), String> {
    if excess == 0 {
        return Ok(());
    }
    let mut oldest: BinaryHeap<(u64, u64, String)> = BinaryHeap::with_capacity(excess + 1);
    let mut pages =
        paging::Pages::new(host, NOTIFY_QUEUE, Some(finished_filter())).with_page_size(EVICT_PAGE);
    while let Some(rows) = pages.next_page().await? {
        for record in rows {
            let Ok(row) = serde_json::from_slice::<QueueRow>(&record.payload) else {
                continue;
            };
            oldest.push((row.keep_until_secs, row.queued_at_secs, record.id));
            if oldest.len() > excess {
                oldest.pop();
            }
        }
    }
    for (_, _, id) in oldest.into_sorted_vec() {
        AppDataLayer::delete(host, NOTIFY_QUEUE.to_string(), id)
            .await
            .map_err(|e| e.to_string())?;
        counts.notifications_evicted = counts.notifications_evicted.saturating_add(1);
    }
    Ok(())
}

/// Deletes stops past 24 hours and queue rows past their own time bounds,
/// reading only expired rows in bounded batches.
pub(in crate::app) async fn prune_old<H: AppHost>(host: &H, now: u64) -> Result<(), String> {
    ensure_stops(host).await?;
    let stop_floor = now.saturating_sub(STOP_SECS);
    delete_batch(
        host,
        NOTIFY_STOPS,
        json!({ "stopped_at_secs": { "$lte": stop_floor } }),
        PRUNE_BATCH,
    )
    .await?;
    ensure_queue(host).await?;
    delete_batch(
        host,
        NOTIFY_QUEUE,
        json!({
            "$and": [
                { "state": "queued" },
                { "retry_until_secs": { "$lte": now } },
            ]
        }),
        PRUNE_BATCH,
    )
    .await?;
    let sent_floor = now.saturating_sub(DAY_SECS);
    delete_batch(
        host,
        NOTIFY_QUEUE,
        json!({
            "$and": [
                { "state": "sent" },
                { "stopped": false },
                { "retry_until_secs": { "$lte": sent_floor } },
            ]
        }),
        PRUNE_BATCH,
    )
    .await?;
    delete_batch(
        host,
        NOTIFY_QUEUE,
        json!({
            "$and": [
                { "$or": [
                    { "state": "done" },
                    { "$and": [{ "state": "sent" }, { "stopped": true }] },
                ] },
                { "keep_until_secs": { "$lte": now } },
            ]
        }),
        PRUNE_BATCH,
    )
    .await
}

async fn delete_batch<H: AppHost>(
    host: &H,
    collection: &str,
    filter: Value,
    limit: u32,
) -> Result<(), String> {
    let page = match AppDataLayer::query(
        host,
        collection.to_string(),
        QueryOptions { filter: Some(filter.to_string()), limit: Some(limit), cursor: None },
    )
    .await
    {
        Ok(page) => page,
        Err(DataLayerError::CollectionNotFound) => return Ok(()),
        Err(e) => return Err(e.to_string()),
    };
    for row in page.records {
        AppDataLayer::delete(host, collection.to_string(), row.id)
            .await
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
