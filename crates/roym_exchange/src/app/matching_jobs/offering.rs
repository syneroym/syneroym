//! An offering job: match one published offering version against the
//! exchange's standing wants.

use std::collections::BTreeSet;

use serde_json::{Value, json};
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    area::Area,
    browse::{self, BrowseItem, Skip},
    intent::IntentKind,
    method::inbox::NotifyRole,
    taxonomy::Taxonomy,
};

use super::{
    CANDIDATE_PAGE, JobContext, MAX_CANDIDATE_ROWS, MAX_WANTS_PER_OFFERING, MatchJob,
    NotificationBudget, forwarded, matched_publication,
};
use crate::app::{
    drive::notify_queue::{self, EnqueueOutcome, QueueRequest},
    friends::sends::{MatchQueue, NewMatch},
    open_to::open_to_admits,
    reach::{JobKind, ReachWant, default_reach},
    search_ops::{self, BrowseIndexRow, CandidateError},
    status_cache::{self, ListedGuard},
};

struct OfferingMatch {
    item: BrowseItem,
    areas: Vec<Area>,
    issuer: String,
    members_of: Option<String>,
    envelope: String,
}

pub(super) async fn run<H: AppHost>(
    ctx: &mut JobContext<'_, '_, H>,
    job: &MatchJob,
) -> Result<(), String> {
    let Some(offering) = load_offering(ctx, job).await? else {
        return Ok(());
    };
    let codes = sieve_codes(ctx.taxonomy, &offering.item.categories);
    if codes.is_empty() {
        return Ok(());
    }
    let filter = want_sieve(ctx.now, &codes);
    let (candidates, truncated) = match search_ops::collect_search_candidates::<H, BrowseIndexRow>(
        ctx.host,
        &filter,
        MAX_WANTS_PER_OFFERING,
        Some(MAX_CANDIDATE_ROWS),
        CANDIDATE_PAGE,
    )
    .await
    {
        Ok(v) => v,
        Err(CandidateError::Refused(message)) => return Err(message),
        Err(CandidateError::Host(e)) => return Err(e),
    };
    if truncated {
        ctx.counts.wants_cut = ctx.counts.wants_cut.saturating_add(1);
    }
    let mut budget = NotificationBudget::new();
    let mut matches_so_far = 0usize;
    let mut seen = BTreeSet::new();
    for row in candidates {
        if !seen.insert(row.intent_id.clone()) {
            continue;
        }
        offer_one(ctx, job, &offering, &row, &mut budget, &mut matches_so_far).await?;
    }
    offer_to_friends(ctx, job, &offering, &codes).await
}

/// Queues this offering for each friend's want that it matches.
async fn offer_to_friends<H: AppHost>(
    ctx: &mut JobContext<'_, '_, H>,
    job: &MatchJob,
    offering: &OfferingMatch,
    codes: &[String],
) -> Result<(), String> {
    let mut queue = MatchQueue::default();
    let (forwarded_wants, truncated) = forwarded::wants_for_offering(ctx, codes).await?;
    if truncated {
        ctx.counts.wants_cut = ctx.counts.wants_cut.saturating_add(1);
    }
    for want in forwarded_wants {
        if want.issuer == offering.issuer
            || !browse::evaluate(
                &want.query,
                ctx.taxonomy,
                &offering.item,
                &offering.areas,
                Skip::Nothing,
                ctx.now,
            )
            .is_match()
            || !open_to_admits(
                ctx.host,
                ctx.settings,
                offering.members_of.as_deref(),
                &want.issuer,
                &mut ctx.cache_rows,
            )
            .await?
        {
            continue;
        }
        let found = NewMatch {
            friend: &want.forwarder,
            intent_id: &want.intent_id,
            record_id: &want.record_id,
            offering_intent_id: &job.intent_id,
            offering_record_id: &job.record_id,
            keep_until_secs: want.closes_at_secs,
        };
        queue.add(ctx.host, found, ctx.now, ctx.counts).await?;
    }
    Ok(())
}

async fn load_offering<H: AppHost>(
    ctx: &mut JobContext<'_, '_, H>,
    job: &MatchJob,
) -> Result<Option<OfferingMatch>, String> {
    let rows = search_ops::rows_for_intent(ctx.host, &job.intent_id).await?;
    let matching_rows: Vec<BrowseIndexRow> =
        rows.into_iter().filter(|row| row.record_id == job.record_id).collect();
    let Some(first) = matching_rows.first().cloned() else {
        return Ok(None);
    };
    if first.status != "active" || first.columns.kind != IntentKind::Offer {
        return Ok(None);
    }
    let keep = status_cache::listed(
        ctx.host,
        ctx.settings,
        ctx.views,
        &first.issuer,
        &first.intent_id,
        guard(&first, ctx.now),
        &mut ctx.cache_rows,
    )
    .await?;
    if !keep {
        return Ok(None);
    }
    let Some(publication) = matched_publication(ctx.host, job).await? else {
        return Ok(None);
    };
    Ok(Some(OfferingMatch {
        item: first.browse.clone(),
        areas: matching_rows.iter().filter_map(|row| row.area.clone()).collect(),
        issuer: first.issuer.clone(),
        members_of: first.members_of.clone(),
        envelope: publication.envelope,
    }))
}

async fn offer_one<H: AppHost>(
    ctx: &mut JobContext<'_, '_, H>,
    job: &MatchJob,
    offering: &OfferingMatch,
    row: &BrowseIndexRow,
    budget: &mut NotificationBudget,
    matches_so_far: &mut usize,
) -> Result<(), String> {
    let Some(want_query) = row.want_query.as_ref() else {
        return Ok(());
    };
    if row.issuer == offering.issuer {
        return Ok(());
    }
    let keep = status_cache::listed(
        ctx.host,
        ctx.settings,
        ctx.views,
        &row.issuer,
        &row.intent_id,
        guard(row, ctx.now),
        &mut ctx.cache_rows,
    )
    .await?;
    if !keep {
        return Ok(());
    }
    if !browse::evaluate(
        want_query,
        ctx.taxonomy,
        &offering.item,
        &offering.areas,
        Skip::Nothing,
        ctx.now,
    )
    .is_match()
    {
        return Ok(());
    }
    let Some(inbox_address) = row.inbox_address.as_deref() else {
        return Ok(());
    };
    let reach = default_reach(
        &ReachWant {
            issuer: &row.issuer,
            inbox_address: Some(inbox_address),
            closes_at_secs: row.closes_at_secs,
            issued_at_secs: row.issued_at_secs,
            now_secs: ctx.now,
        },
        *matches_so_far,
        ctx.settings,
        JobKind::Offering,
    );
    *matches_so_far += 1;
    if !reach.notify_wanter {
        return Ok(());
    }
    if !open_to_admits(
        ctx.host,
        ctx.settings,
        offering.members_of.as_deref(),
        &row.issuer,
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
        role: NotifyRole::Wanter,
        own_intent_id: &row.intent_id,
        own_record_id: &row.record_id,
        own_issuer: &row.issuer,
        inbox_address,
        match_intent_id: &job.intent_id,
        matched_record_id: &job.record_id,
        matched_envelope: &offering.envelope,
        keep_envelope: false,
        want_closes_at_secs: row.closes_at_secs,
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

fn guard(row: &BrowseIndexRow, now: u64) -> ListedGuard<'_> {
    ListedGuard {
        listed_by: row.listed_by.as_deref(),
        from_secs: row.listed_from_secs,
        until_secs: row.listed_until_secs,
        now,
    }
}

fn sieve_codes(taxonomy: &Taxonomy, categories: &[String]) -> Vec<String> {
    let mut codes = Vec::new();
    for category in categories {
        for code in [Some(category.as_str()), taxonomy.group_of(category)].into_iter().flatten() {
            if !codes.iter().any(|existing: &String| existing == code) {
                if codes.len() >= 16 {
                    return codes;
                }
                codes.push(code.to_string());
            }
        }
    }
    codes
}

fn want_sieve(now: u64, codes: &[String]) -> Value {
    let mut clauses = search_ops::listed_clauses(now, IntentKind::Want);
    clauses.push(json!({ "notify": true }));
    let category_clauses: Vec<Value> = codes
        .iter()
        .map(|code| json!({ "categories": { "$regex": format!("|{code}|") } }))
        .collect();
    clauses.push(json!({ "$or": category_clauses }));
    json!({ "$and": clauses })
}
