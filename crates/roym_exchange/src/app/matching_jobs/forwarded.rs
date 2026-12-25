//! Matches between the wants friend exchanges passed on and the offerings
//! listed here. A match is queued to the friend that sent the want; no one
//! here is told of it.

use std::collections::BTreeSet;

use serde_json::json;
use syneroym_app_host::{AppDataLayer, AppHost, types::data_layer::QueryOptions};
use syneroym_roym_core::{
    area::Area,
    browse::{self, Skip},
};

use super::{CANDIDATE_PAGE, JobContext, MAX_OFFERINGS_PER_WANT, MatchJob, response_message};
use crate::app::{
    FORWARDED_WANTS,
    browse_ops::{self, BrowseContext},
    friends::{
        forwarded_key,
        sends::{MatchQueue, NewMatch},
        wants::{self, ForwardedWant, WantStatus},
    },
    get_json,
    open_to::open_to_admits,
    search_ops::BrowseIndexRow,
};

/// The most matches one new want version queues to its friend.
pub(in crate::app) const MAX_MATCHES_PER_WANT_JOB: usize = 50;
/// The most friends' wants one new offering is checked against.
const MAX_FORWARDED_WANTS_PER_OFFERING: u32 = 500;

/// An offering as the match rows name it.
#[derive(Debug, Clone, Copy)]
pub(super) struct OfferedVersion<'a> {
    pub intent_id: &'a str,
    pub record_id: &'a str,
}

enum StoredWant {
    Open(Box<ForwardedWant>),
    Closed,
    Missing,
}

/// A job for one friend's want: match it against every listed offering.
pub(super) async fn run<H: AppHost>(
    ctx: &mut JobContext<'_, '_, H>,
    job: &MatchJob,
) -> Result<(), String> {
    let want = match open_want(ctx, job).await? {
        StoredWant::Open(want) => *want,
        StoredWant::Closed => return Ok(()),
        StoredWant::Missing => return Err("forwarded want is not stored yet".to_string()),
    };
    let reads = browse::reads(&want.query, ctx.taxonomy);
    let browse_ctx = BrowseContext {
        query: &want.query,
        taxonomy: ctx.taxonomy,
        settings: ctx.settings,
        views: ctx.views,
        now: ctx.now,
    };
    let (listed, truncated) = browse_ops::read_listed(
        ctx.host,
        &reads.results,
        &browse_ctx,
        MAX_OFFERINGS_PER_WANT,
        CANDIDATE_PAGE,
        &[],
        &mut ctx.cache_rows,
    )
    .await
    .map_err(response_message)?;
    if truncated {
        ctx.counts.offerings_cut = ctx.counts.offerings_cut.saturating_add(1);
    }
    let mut queue = MatchQueue::default();
    let mut queued = 0;
    let mut cut_counted = false;
    let mut seen = BTreeSet::new();
    for (row, _area_match) in listed {
        if !seen.insert(row.intent_id.clone()) || !matches_offering(ctx, &want, &row).await? {
            continue;
        }
        if queued >= MAX_MATCHES_PER_WANT_JOB {
            if !cut_counted {
                ctx.counts.notifications_cut = ctx.counts.notifications_cut.saturating_add(1);
                cut_counted = true;
            }
            continue;
        }
        let offered = OfferedVersion { intent_id: &row.intent_id, record_id: &row.record_id };
        if queue_match(ctx, &mut queue, &want, offered).await? {
            queued += 1;
        }
    }
    Ok(())
}

async fn open_want<H: AppHost>(
    ctx: &JobContext<'_, '_, H>,
    job: &MatchJob,
) -> Result<StoredWant, String> {
    let Some(forwarder) = job.forwarder.as_deref() else {
        return Ok(StoredWant::Closed);
    };
    let key = forwarded_key(forwarder, &job.intent_id);
    let Some(want) = get_json::<H, ForwardedWant>(ctx.host, FORWARDED_WANTS, &key).await? else {
        return Ok(StoredWant::Missing);
    };
    if want.record_id != job.record_id {
        return Ok(StoredWant::Missing);
    }
    let open = want.status == WantStatus::Active && want.closes_at_secs > ctx.now;
    Ok(if open { StoredWant::Open(Box::new(want)) } else { StoredWant::Closed })
}

async fn matches_offering<H: AppHost>(
    ctx: &mut JobContext<'_, '_, H>,
    want: &ForwardedWant,
    row: &BrowseIndexRow,
) -> Result<bool, String> {
    let areas: Vec<Area> = row.area.clone().into_iter().collect();
    if row.issuer == want.issuer
        || !browse::evaluate(&want.query, ctx.taxonomy, &row.browse, &areas, Skip::Nothing, ctx.now)
            .is_match()
    {
        return Ok(false);
    }
    open_to_admits(
        ctx.host,
        ctx.settings,
        row.members_of.as_deref(),
        &want.issuer,
        &mut ctx.cache_rows,
    )
    .await
}

async fn queue_match<H: AppHost>(
    ctx: &mut JobContext<'_, '_, H>,
    queue: &mut MatchQueue,
    want: &ForwardedWant,
    offered: OfferedVersion<'_>,
) -> Result<bool, String> {
    let found = NewMatch {
        friend: &want.forwarder,
        intent_id: &want.intent_id,
        record_id: &want.record_id,
        offering_intent_id: offered.intent_id,
        offering_record_id: offered.record_id,
        keep_until_secs: want.closes_at_secs,
    };
    queue.add(ctx.host, found, ctx.now, ctx.counts).await
}

/// The friends' wants that may match a new offering, by its categories. Each
/// friend gets a share of the total bound, so one friend cannot take it all.
/// Returns the wants and whether any friend had more than its share.
pub(super) async fn wants_for_offering<H: AppHost>(
    ctx: &JobContext<'_, '_, H>,
    codes: &[String],
) -> Result<(Vec<ForwardedWant>, bool), String> {
    wants::ensure_wants(ctx.host).await?;
    let categories: Vec<_> = codes
        .iter()
        .map(|code| json!({ "categories": { "$regex": format!("|{code}|") } }))
        .collect();
    let total = MAX_FORWARDED_WANTS_PER_OFFERING as usize;
    let count = ctx.settings.friends.len().max(1);
    let base = total / count;
    let extra = total % count;
    let mut wants = Vec::new();
    let mut truncated = false;
    for (index, friend) in ctx.settings.friends.iter().enumerate() {
        let share = u32::try_from(base + usize::from(index < extra)).unwrap_or(1);
        let filter = json!({ "$and": [
            { "forwarder": friend.address },
            { "status": "active" },
            { "closes_at_secs": { "$gt": ctx.now } },
            { "$or": categories },
        ] })
        .to_string();
        let opts = QueryOptions { filter: Some(filter), limit: Some(share), cursor: None };
        let page = AppDataLayer::query(ctx.host, FORWARDED_WANTS.to_string(), opts)
            .await
            .map_err(|e| e.to_string())?;
        truncated |= page.next_cursor.is_some();
        for record in &page.records {
            wants.push(serde_json::from_slice(&record.payload).map_err(|e| e.to_string())?);
        }
    }
    Ok((wants, truncated))
}
