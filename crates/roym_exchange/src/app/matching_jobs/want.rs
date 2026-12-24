//! A want job: match one published want version against this exchange's
//! opted-in offerings.

use std::collections::BTreeSet;

use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    area::Area,
    browse::{self, BrowseQuery, Skip},
    envelope::Response,
    intent::IntentKind,
    matching::query_for_want,
    method::inbox::NotifyRole,
    record::Envelope,
};

use super::{
    CANDIDATE_PAGE, JobContext, MAX_OFFERINGS_PER_WANT, MatchJob, NotificationBudget,
    matched_publication,
};
use crate::app::{
    browse_ops::{self, BrowseContext},
    drive::notify_queue::{self, EnqueueOutcome, QueueRequest},
    friends::sends::{self, Ending, OpenWant, SendWhat},
    open_to::open_to_admits,
    reach::{JobKind, ReachWant, default_reach},
    search_ops::{self, BrowseIndexRow},
    status_cache::{self, ListedGuard},
};

struct WantMatch {
    row: BrowseIndexRow,
    query: BrowseQuery,
    envelope: String,
}

pub(super) async fn run<H: AppHost>(
    ctx: &mut JobContext<'_, '_, H>,
    job: &MatchJob,
) -> Result<(), String> {
    let Some(row) = current_row(ctx, job).await? else {
        return Ok(());
    };
    // Before the listed check: the friends stop also when the want is not
    // listed here now.
    if row.inbox_address.is_none() {
        pause_at_friends(ctx, job, &row).await?;
    }
    let Some(want) = load_want(ctx, job, row).await? else {
        return Ok(());
    };
    forward_to_friends(ctx, job, &want.row).await?;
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
        &[json!({ "notify": true })],
        &mut ctx.cache_rows,
    )
    .await
    .map_err(response_message)?;
    if truncated {
        ctx.counts.offerings_cut = ctx.counts.offerings_cut.saturating_add(1);
    }
    let mut budget = NotificationBudget::new();
    let mut matches_so_far = 0usize;
    let mut seen = BTreeSet::new();
    for (row, _area_match) in listed {
        if !seen.insert(row.intent_id.clone()) {
            continue;
        }
        notify_offer(ctx, job, &want, &row, &mut budget, &mut matches_so_far).await?;
    }
    Ok(())
}

/// The index row of the job's version, while it is an open want.
async fn current_row<H: AppHost>(
    ctx: &JobContext<'_, '_, H>,
    job: &MatchJob,
) -> Result<Option<BrowseIndexRow>, String> {
    let rows = search_ops::rows_for_intent(ctx.host, &job.intent_id).await?;
    let Some(row) = rows.into_iter().find(|row| row.record_id == job.record_id) else {
        return Ok(None);
    };
    let open = row.status == "active"
        && row.columns.kind == IntentKind::Want
        && row.closes_at_secs > ctx.now;
    Ok(open.then_some(row))
}

async fn load_want<H: AppHost>(
    ctx: &mut JobContext<'_, '_, H>,
    job: &MatchJob,
    row: BrowseIndexRow,
) -> Result<Option<WantMatch>, String> {
    let keep = status_cache::listed(
        ctx.host,
        ctx.settings,
        ctx.views,
        &row.issuer,
        &row.intent_id,
        ListedGuard {
            listed_by: row.listed_by.as_deref(),
            from_secs: row.listed_from_secs,
            until_secs: row.listed_until_secs,
            now: ctx.now,
        },
        &mut ctx.cache_rows,
    )
    .await?;
    if !keep {
        return Ok(None);
    }
    let Some(publication) = matched_publication(ctx.host, job).await? else {
        return Ok(None);
    };
    let Some(query) = query_of(&row, &publication.envelope) else {
        return Ok(None);
    };
    Ok(Some(WantMatch { row, query, envelope: publication.envelope }))
}

async fn pause_at_friends<H: AppHost>(
    ctx: &JobContext<'_, '_, H>,
    job: &MatchJob,
    row: &BrowseIndexRow,
) -> Result<(), String> {
    let ending = Ending {
        intent_id: &job.intent_id,
        record_id: &job.record_id,
        what: SendWhat::Paused,
        envelope: None,
        closes_at_secs: Some(row.closes_at_secs),
    };
    sends::end_want(ctx.host, ending, ctx.now).await
}

async fn forward_to_friends<H: AppHost>(
    ctx: &mut JobContext<'_, '_, H>,
    job: &MatchJob,
    row: &BrowseIndexRow,
) -> Result<(), String> {
    let reach = default_reach(&reach_of(row, ctx.now), 0, ctx.settings, JobKind::Want);
    if row.inbox_address.is_none() || !reach.forward_to_friends {
        return Ok(());
    }
    let want = OpenWant {
        intent_id: &job.intent_id,
        record_id: &job.record_id,
        closes_at_secs: row.closes_at_secs,
    };
    sends::queue_want(ctx.host, &ctx.settings.friends, want, ctx.now, ctx.counts).await
}

fn reach_of(row: &BrowseIndexRow, now_secs: u64) -> ReachWant<'_> {
    ReachWant {
        issuer: &row.issuer,
        inbox_address: row.inbox_address.as_deref(),
        closes_at_secs: row.closes_at_secs,
        issued_at_secs: row.issued_at_secs,
        now_secs,
    }
}

async fn notify_offer<H: AppHost>(
    ctx: &mut JobContext<'_, '_, H>,
    job: &MatchJob,
    want: &WantMatch,
    row: &BrowseIndexRow,
    budget: &mut NotificationBudget,
    matches_so_far: &mut usize,
) -> Result<(), String> {
    let areas: Vec<Area> = row.area.clone().into_iter().collect();
    if !browse::evaluate(&want.query, ctx.taxonomy, &row.browse, &areas, Skip::Nothing, ctx.now)
        .is_match()
    {
        return Ok(());
    }
    if row.issuer == want.row.issuer {
        return Ok(());
    }
    let Some(inbox_address) = row.inbox_address.as_deref() else {
        return Ok(());
    };
    let reach =
        default_reach(&reach_of(&want.row, ctx.now), *matches_so_far, ctx.settings, JobKind::Want);
    *matches_so_far += 1;
    if !reach.notify_offerer {
        return Ok(());
    }
    if !open_to_admits(
        ctx.host,
        ctx.settings,
        row.members_of.as_deref(),
        &want.row.issuer,
        &mut ctx.cache_rows,
    )
    .await?
    {
        return Ok(());
    }
    if budget.is_full() {
        budget.note_cut(ctx.counts);
        return Ok(());
    }
    let request = QueueRequest {
        role: NotifyRole::Offerer,
        own_intent_id: &row.intent_id,
        own_record_id: &row.record_id,
        own_issuer: &row.issuer,
        inbox_address,
        match_intent_id: &job.intent_id,
        matched_record_id: &job.record_id,
        matched_envelope: &want.envelope,
        want_closes_at_secs: want.row.closes_at_secs,
        source_exchange: ctx.source_exchange,
    };
    let outcome =
        notify_queue::enqueue_with_state(ctx.host, &request, ctx.counts, ctx.now, ctx.queue_caps)
            .await?;
    if outcome == EnqueueOutcome::Queued {
        budget.record_queued();
    }
    Ok(())
}

fn query_of(row: &BrowseIndexRow, envelope: &str) -> Option<BrowseQuery> {
    if let Some(query) = row.want_query.clone() {
        return Some(query);
    }
    let env = Envelope::from_json(envelope).ok()?;
    let payload = serde_json::from_value(env.payload).ok()?;
    Some(query_for_want(&payload))
}

fn response_message(response: Response) -> String {
    response
        .error
        .map(|error| error.message)
        .unwrap_or_else(|| "the offering read failed".to_string())
}
