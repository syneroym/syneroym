//! The ranked results read of `exchange.search`: rows come from
//! `query-ranked` in text-score order, then grouping, evaluation, listed
//! checks and the 200-offering cut happen in that order.

use std::collections::HashMap;

use serde_json::Value;
use syneroym_app_host::{
    AppDataLayer, AppHost,
    types::data_layer::{DataLayerError, RankedOptions},
};
use syneroym_roym_core::{
    area::Area,
    browse::{self, EXCHANGE_READ_LIMIT, EXCHANGE_ROW_LIMIT, Matched, Skip},
    envelope::Response,
};

use super::{
    BrowseContext, SourceMap, exchange_filter, finalize_matched,
    search_ops::{self, BrowseIndexRow, ScoredRow},
    status_cache,
};
use crate::app::SEARCH_INDEX;

pub(super) async fn scan_ranked_matches<H: AppHost>(
    host: &H,
    query_part: &Value,
    ctx: &BrowseContext<'_>,
    cache_rows: &mut status_cache::CacheRowMap,
) -> Result<(Vec<Matched>, SourceMap, bool), Response> {
    let filter = exchange_filter(query_part, ctx.query, ctx.now, &[]).to_string();
    let options = RankedOptions { filter, limit: Some(EXCHANGE_ROW_LIMIT as u32) };
    let ranked = match AppDataLayer::query_ranked(host, SEARCH_INDEX.to_string(), options).await {
        Ok(records) => records,
        Err(DataLayerError::SchemaViolation(message)) => {
            return Err(Response::invalid_params(message));
        }
        Err(e) => return Err(Response::internal_error(e.to_string())),
    };
    let read_cut = ranked.len() >= EXCHANGE_ROW_LIMIT;
    let candidates: Vec<ScoredRow<BrowseIndexRow>> = ranked
        .into_iter()
        .filter_map(|ranked| {
            let row = serde_json::from_slice::<BrowseIndexRow>(&ranked.record.payload).ok()?;
            Some(ScoredRow { row, score: Some(ranked.score) })
        })
        .collect();
    let mut refined = search_ops::refine_by_offering(candidates, ctx.query);
    refined.sort_by(|a, b| {
        b.2.unwrap_or(f64::NEG_INFINITY)
            .total_cmp(&a.2.unwrap_or(f64::NEG_INFINITY))
            .then_with(|| a.0.intent_id.cmp(&b.0.intent_id))
    });

    let mut raw = Vec::new();
    let mut sources = HashMap::new();
    let mut matched_before_listed = 0usize;
    let mut more_after_listed = false;
    for (row, area_match, score) in refined {
        let areas: Vec<Area> = row.area.into_iter().collect();
        let verdict =
            browse::evaluate(ctx.query, ctx.taxonomy, &row.browse, &areas, Skip::Nothing, ctx.now);
        if !verdict.is_match() {
            continue;
        }
        matched_before_listed += 1;
        let keep = status_cache::listed(
            host,
            ctx.settings,
            ctx.views,
            &row.issuer,
            &row.intent_id,
            status_cache::ListedGuard {
                listed_by: row.listed_by.as_deref(),
                from_secs: row.listed_from_secs,
                until_secs: row.listed_until_secs,
                now: ctx.now,
            },
            cache_rows,
        )
        .await
        .map_err(Response::internal_error)?;
        if !keep {
            continue;
        }
        if raw.len() >= EXCHANGE_READ_LIMIT {
            more_after_listed = true;
            break;
        }
        sources.insert(row.intent_id.clone(), (row.record_id, row.issuer, area_match, raw.len()));
        raw.push((Matched { item: row.browse, areas, verdict, relevance: None }, score));
    }
    let truncated = read_cut || matched_before_listed > EXCHANGE_READ_LIMIT || more_after_listed;
    Ok((finalize_matched(ctx.query, ctx.now, raw), sources, truncated))
}
