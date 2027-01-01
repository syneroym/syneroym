//! `exchange.search` (wire-reachable) and `exchange.browse-source` (local,
//! owner-only).
//!
//! `exchange.search` reuses the shared browse reads and evaluator over
//! `search_index` (`BrowseIndexRow`), attaches stored envelopes from
//! `publications` and stored thumbnails from `thumbnails`, and sends each
//! page issuer's membership evidence once. `exchange.browse-source` calls one
//! remote exchange and checks every returned result on this node.

use std::collections::HashMap;

use serde_json::{Value, json};
use syneroym_app_host::{AppHost, types::data_layer::DataLayerError};
use syneroym_roym_core::{
    admit,
    area::{self, Area},
    browse::{
        self, AreaMatch, BrowseItem, BrowseOutput, BrowseQuery, BrowseResult, BrowseSort,
        EXCHANGE_PAGE_SIZE, EXCHANGE_READ_LIMIT, EXCHANGE_ROW_LIMIT, FacetRow,
        MAX_SKIPPED_CURRENCY, Matched, PageCap, PagedResult, RelevanceInput, ResultCheck,
        ResultThumb, Skip, SkippedCurrency, ThumbSource, Truncated, Verdict, relevance_key,
    },
    clock,
    envelope::Response,
    exchange::{DEFAULT_SOURCE_TIMEOUT_MS, FRIEND_PART_BYTES, OWN_PAGE_FORWARD_BYTES},
    intent::{self, MAX_SHOP_ADDRESS_LEN},
    membership::{IntentRef, MembershipPair},
    method::{
        Reply,
        exchange::{BrowseSourceInput, BrowseSourceOutput, ExchangeSettings},
    },
    paging, person, services,
    taxonomy::{self, Taxonomy},
};
use syneroym_roym_federated_query::Labeler;

use super::{
    PUBLICATIONS, checked_page, ensure_coll, ensure_search_index,
    publication_ops::{self, PublicationRow},
    remote_call,
    search_ops::{self, BrowseIndexRow, CandidateError, ScoredRow},
    status_cache, synorg, thumbnail_ops, trust,
};

mod ranked;

type SourceMap = HashMap<String, (String, String, AreaMatch, usize)>;

/// How much one answer holds.
#[derive(Debug, Clone, Copy)]
pub(in crate::app) struct PageShape {
    cap: PageCap,
    facets: bool,
}

impl PageShape {
    /// A whole answer for the person who searches.
    pub(in crate::app) const FULL: Self = Self { cap: PageCap::ANSWER, facets: true };
    /// The own page of an exchange that also asks its friends.
    pub(in crate::app) const BEFORE_FRIENDS: Self =
        Self { cap: PageCap { bytes: OWN_PAGE_FORWARD_BYTES, keep_first: true }, facets: true };
    /// The part a friend exchange gives. The exchange that asked reads no
    /// facets and no currency count, so none are made.
    pub(in crate::app) const FRIEND_PART: Self =
        Self { cap: PageCap { bytes: FRIEND_PART_BYTES, keep_first: false }, facets: false };
}
type PagedItem = (PagedResult, Vec<MembershipPair>);

pub(in crate::app) struct BrowseContext<'a> {
    pub(in crate::app) query: &'a BrowseQuery,
    pub(in crate::app) taxonomy: &'a Taxonomy,
    pub(in crate::app) settings: &'a ExchangeSettings,
    pub(in crate::app) views: &'a [status_cache::AuthorityView<'a>],
    pub(in crate::app) now: u64,
}

/// This exchange's own page for a query.
pub(in crate::app) async fn browse<H: AppHost>(
    host: &H,
    query: BrowseQuery,
    shape: PageShape,
) -> Reply<BrowseOutput> {
    query.check().map_err(|error| error.response())?;
    let now = clock::now_secs();
    let Some(taxonomy) = taxonomy::base() else {
        return Err(Response::internal_error("the base taxonomy did not load"));
    };
    if let Err(e) = ensure_search_index(host).await {
        return Err(Response::internal_error(e));
    }
    if let Err(e) = ensure_coll(host, PUBLICATIONS, &[]).await {
        return Err(Response::internal_error(e));
    }
    let settings = match synorg::load_settings(host).await {
        Ok(Some(settings)) => settings,
        Ok(None) => return Ok(empty_page(now)),
        Err(e) => return Err(Response::internal_error(e)),
    };
    let _ = publication_ops::prune_expired_publications(host, settings.retention_secs).await;

    let views =
        status_cache::load_views(host, &settings, now).await.map_err(Response::internal_error)?;
    let ctx = BrowseContext { query: &query, taxonomy, settings: &settings, views: &views, now };
    let mut cache_rows = status_cache::CacheRowMap::new();
    let reads = browse::reads(&query, taxonomy);
    let (matched, sources, results_truncated) = if ranked_results_query(&query) {
        ranked::scan_ranked_matches(host, &reads.results, &ctx, &mut cache_rows).await?
    } else {
        scan_matches(host, &reads.results, &ctx, &mut cache_rows).await?
    };

    let (facets, facets_truncated) = if shape.facets {
        compute_facets(
            host,
            reads.facets.as_ref(),
            &ctx,
            &matched,
            results_truncated,
            &mut cache_rows,
        )
        .await?
    } else {
        Default::default()
    };

    let skipped_currency = match &reads.other_currency {
        Some(filter) if shape.facets => {
            count_other_currency(host, filter, &ctx, &mut cache_rows).await?
        }
        _ => SkippedCurrency::default(),
    };

    let selection = browse::page(&query, &matched);
    let paged = page_results(host, &selection, &matched, &sources, &ctx, &mut cache_rows).await?;
    let output = BrowseOutput {
        results: Vec::new(),
        facets,
        memberships: Vec::new(),
        next_cursor: None,
        truncated: Truncated { results: results_truncated, facets: facets_truncated },
        skipped_currency,
        answered_at_secs: now,
        source: Some(admit::service_id(host).await),
        friends: settings.friends.clone(),
        parts: Vec::new(),
    };
    Ok(browse::fill_exchange_page(output, paged, selection.next_cursor, shape.cap))
}

async fn compute_facets<H: AppHost>(
    host: &H,
    facet_filter: Option<&Value>,
    ctx: &BrowseContext<'_>,
    matched: &[Matched],
    results_truncated: bool,
    cache_rows: &mut status_cache::CacheRowMap,
) -> Result<(browse::Facets, bool), Response> {
    let Some(filter) = facet_filter else {
        let refs: Vec<FacetRow> = matched
            .iter()
            .map(|matched| FacetRow { item: &matched.item, areas: &matched.areas })
            .collect();
        return Ok((browse::facets(ctx.query, ctx.taxonomy, &refs, ctx.now), results_truncated));
    };
    let (listed_rows, truncated) =
        read_listed(host, filter, ctx, EXCHANGE_READ_LIMIT, EXCHANGE_PAGE_SIZE, &[], cache_rows)
            .await?;
    let items: Vec<(BrowseItem, Vec<Area>)> = listed_rows
        .into_iter()
        .map(|(row, _)| (row.browse, row.area.into_iter().collect()))
        .collect();
    let refs: Vec<FacetRow> = items.iter().map(|(item, areas)| FacetRow { item, areas }).collect();
    Ok((browse::facets(ctx.query, ctx.taxonomy, &refs, ctx.now), truncated))
}

fn empty_page(now: u64) -> BrowseOutput {
    BrowseOutput { answered_at_secs: now, ..Default::default() }
}

fn ranked_results_query(query: &BrowseQuery) -> bool {
    query.sort == BrowseSort::Relevance
        && query.text.as_deref().is_some_and(|text| !text.trim().is_empty())
}

pub(in crate::app) fn exchange_filter(
    query_part: &Value,
    query: &BrowseQuery,
    now: u64,
    extra_clauses: &[Value],
) -> Value {
    let mut clauses = search_ops::listed_clauses(now, query.kind());
    clauses.extend(extra_clauses.iter().cloned());
    if query_part.as_object().is_some_and(|object| !object.is_empty()) {
        clauses.push(query_part.clone());
    }
    clauses.extend(search_ops::area_and_text_clauses(query));
    json!({ "$and": clauses })
}

pub(in crate::app) async fn read_listed<H: AppHost>(
    host: &H,
    query_part: &Value,
    ctx: &BrowseContext<'_>,
    ceiling: usize,
    page_size: u32,
    extra_clauses: &[Value],
    cache_rows: &mut status_cache::CacheRowMap,
) -> Result<(Vec<(BrowseIndexRow, AreaMatch)>, bool), Response> {
    let filter = exchange_filter(query_part, ctx.query, ctx.now, extra_clauses);
    let (candidates, truncated) = match search_ops::collect_search_candidates::<H, BrowseIndexRow>(
        host,
        &filter,
        ceiling,
        Some(EXCHANGE_ROW_LIMIT),
        page_size,
    )
    .await
    {
        Ok(v) => v,
        Err(CandidateError::Refused(m)) => return Err(Response::invalid_params(m)),
        Err(CandidateError::Host(e)) => return Err(Response::internal_error(e)),
    };
    let candidates: Vec<ScoredRow<BrowseIndexRow>> =
        candidates.into_iter().map(|row| ScoredRow { row, score: None }).collect();
    let by_offering = search_ops::refine_by_offering(candidates, ctx.query);
    let mut listed_rows = Vec::new();
    for (row, area_match, _score) in by_offering {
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
        if keep {
            listed_rows.push((row, area_match));
        }
    }
    Ok((listed_rows, truncated))
}

async fn scan_matches<H: AppHost>(
    host: &H,
    filter: &Value,
    ctx: &BrowseContext<'_>,
    cache_rows: &mut status_cache::CacheRowMap,
) -> Result<(Vec<Matched>, SourceMap, bool), Response> {
    let (rows, truncated) =
        read_listed(host, filter, ctx, EXCHANGE_READ_LIMIT, EXCHANGE_PAGE_SIZE, &[], cache_rows)
            .await?;
    let mut matched = Vec::new();
    let mut sources = HashMap::new();
    for (row, area_match) in rows {
        let areas: Vec<Area> = row.area.into_iter().collect();
        let verdict =
            browse::evaluate(ctx.query, ctx.taxonomy, &row.browse, &areas, Skip::Nothing, ctx.now);
        if verdict.is_match() {
            sources.insert(
                row.intent_id.clone(),
                (row.record_id, row.issuer, area_match, matched.len()),
            );
            matched.push((Matched { item: row.browse, areas, verdict, relevance: None }, None));
        }
    }
    Ok((finalize_matched(ctx.query, ctx.now, matched), sources, truncated))
}

/// Computes the relevance key of every matched row for a relevance sort.
/// Rows without a text score (no text, or a shop) keep the distance and
/// freshness parts only.
pub(super) fn finalize_matched(
    query: &BrowseQuery,
    now: u64,
    raw: Vec<(Matched, Option<f64>)>,
) -> Vec<Matched> {
    if query.sort != BrowseSort::Relevance {
        return raw.into_iter().map(|(matched, _)| matched).collect();
    }
    let mut best_text_score = 0.0f64;
    for (_, score) in &raw {
        if let Some(score) = *score
            && score > best_text_score
        {
            best_text_score = score;
        }
    }
    let radius_m = query.area.as_ref().and_then(area::radius_m).unwrap_or(0);
    raw.into_iter()
        .map(|(mut matched, score)| {
            let distance_m = query.area.as_ref().and_then(|query_area| {
                matched
                    .areas
                    .iter()
                    .filter_map(|row_area| area::center_distance_m(query_area, row_area))
                    .min()
            });
            let age_secs = now.saturating_sub(matched.item.issued_at_secs);
            matched.relevance = Some(relevance_key(&RelevanceInput {
                text_score: score,
                best_text_score,
                distance_m,
                radius_m,
                age_secs,
                semantic: None,
            }));
            matched
        })
        .collect()
}

async fn count_other_currency<H: AppHost>(
    host: &H,
    filter: &Value,
    ctx: &BrowseContext<'_>,
    cache_rows: &mut status_cache::CacheRowMap,
) -> Result<SkippedCurrency, Response> {
    let (rows, truncated) = read_listed(
        host,
        filter,
        ctx,
        MAX_SKIPPED_CURRENCY as usize,
        MAX_SKIPPED_CURRENCY,
        &[],
        cache_rows,
    )
    .await?;
    let mut without_price = ctx.query.clone();
    without_price.price = None;
    let mut count = 0u32;
    for (row, _) in rows {
        let areas: Vec<Area> = row.area.into_iter().collect();
        if browse::evaluate(
            &without_price,
            ctx.taxonomy,
            &row.browse,
            &areas,
            Skip::Nothing,
            ctx.now,
        )
        .is_match()
        {
            count += 1;
        }
    }
    let capped = count.min(MAX_SKIPPED_CURRENCY);
    let at_least = truncated || count > MAX_SKIPPED_CURRENCY;
    Ok(SkippedCurrency { count: capped, at_least })
}

async fn load_publications<H: AppHost>(
    host: &H,
    record_ids: &[String],
) -> Result<HashMap<String, PublicationRow>, Response> {
    if record_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let filter = json!({ "record_id": { "$in": record_ids } }).to_string();
    match paging::query_all_typed::<H, PublicationRow>(host, PUBLICATIONS, Some(filter)).await {
        Ok(rows) => Ok(rows.into_iter().map(|row| (row.record_id.clone(), row)).collect()),
        Err(DataLayerError::CollectionNotFound) => Ok(HashMap::new()),
        Err(e) => Err(Response::internal_error(e.to_string())),
    }
}

async fn page_results<H: AppHost>(
    host: &H,
    selection: &browse::PageSelection,
    matched: &[Matched],
    sources: &SourceMap,
    ctx: &BrowseContext<'_>,
    cache_rows: &mut status_cache::CacheRowMap,
) -> Result<Vec<PagedItem>, Response> {
    let settings = ctx.settings;
    let now = ctx.now;
    let record_ids: Vec<String> = selection
        .ids
        .iter()
        .filter_map(|intent_id| {
            sources.get(intent_id).map(|(record_id, _, _, _)| record_id.clone())
        })
        .collect();
    let pubs = load_publications(host, &record_ids).await?;
    let mut paged = Vec::new();
    for (index, intent_id) in selection.ids.iter().enumerate() {
        let Some((record_id, issuer, area_match, source_index)) = sources.get(intent_id) else {
            continue;
        };
        let Some(pub_row) = pubs.get(record_id) else { continue };
        if pub_row.intent_id != *intent_id || pub_row.record_id != *record_id {
            continue;
        }
        let Some(matched_row) = matched.get(*source_index) else { continue };
        let result = build_result(
            host,
            &pub_row.envelope,
            record_id,
            &matched_row.item,
            &matched_row.verdict,
            area_match.clone(),
            ctx.query.thumbnails,
        )
        .await;
        let pairs = status_cache::valid_pairs_for(
            host,
            &settings.policy,
            ctx.views,
            issuer,
            now,
            cache_rows,
        )
        .await
        .map_err(Response::internal_error)?;
        let pairs = pairs
            .into_iter()
            .map(|(authority, evidence)| MembershipPair {
                member_did: issuer.clone(),
                issuer_did: authority.issuer_did,
                evidence,
            })
            .collect();
        paged.push((PagedResult { result, cursor: selection.cursors[index].clone() }, pairs));
    }
    Ok(paged)
}

async fn build_result<H: AppHost>(
    host: &H,
    envelope: &str,
    record_id: &str,
    item: &BrowseItem,
    verdict: &Verdict,
    area_match: AreaMatch,
    want_thumb: bool,
) -> BrowseResult {
    let variant_ids = match verdict {
        Verdict::Match { variant_ids, .. } => variant_ids.clone(),
        _ => Vec::new(),
    };
    let thumb = match &item.thumb_hash {
        Some(hash) => Some(resolve_thumb(host, &item.intent_id, hash, want_thumb).await),
        None => None,
    };
    BrowseResult {
        intent_id: item.intent_id.clone(),
        record_id: record_id.to_string(),
        envelope: envelope.to_string(),
        issued_at_secs: item.issued_at_secs,
        variant_ids,
        area_match,
        thumb,
        sources: Vec::new(),
    }
}

async fn resolve_thumb<H: AppHost>(
    host: &H,
    intent_id: &str,
    hash: &str,
    want_thumb: bool,
) -> ResultThumb {
    if want_thumb && let Some(data) = thumbnail_ops::get_data(host, intent_id, hash).await {
        return ResultThumb {
            hash: hash.to_string(),
            source: ThumbSource::Exchange,
            data: Some(data),
        };
    }
    ResultThumb { hash: hash.to_string(), source: ThumbSource::Shop, data: None }
}

/// Calls `exchange.search` on one remote exchange and verifies every result
/// and its membership evidence on this node.
pub(crate) async fn browse_source<H: AppHost>(
    host: &H,
    input: BrowseSourceInput,
) -> Reply<BrowseSourceOutput> {
    if !person::is_did_key(&input.source) || input.source.len() > MAX_SHOP_ADDRESS_LEN {
        return Err(Response::invalid_params("source must be a did:key within the length limit"));
    }
    input.query.check().map_err(|error| error.response())?;
    let Some(taxonomy) = taxonomy::base() else {
        return Err(Response::internal_error("the base taxonomy did not load"));
    };
    let trusted = match trust::load_trusted_issuers(host).await {
        Ok(v) => v,
        Err(e) => return Err(Response::internal_error(e)),
    };
    let now = clock::now_secs();
    let source = input.source.as_str();
    let frame =
        json!({ "method": "exchange.search", "params": { "query": input.query } }).to_string();
    let raw = match remote_call::call_remote(
        host,
        source,
        services::EXCHANGE,
        &frame,
        true,
        DEFAULT_SOURCE_TIMEOUT_MS,
    )
    .await
    {
        Ok(raw) => raw,
        Err(e) => {
            let reason = remote_call::unreachable_reason(&e);
            return Err(Response::internal_error(format!(
                "the exchange could not be reached: {reason}"
            ))
            .with_data(json!({ "code": "source-unreachable", "reason": reason })));
        }
    };
    let mut labeler: Option<Labeler<'_>> = None;
    checked_page::checked_page(
        &raw,
        &input.query,
        taxonomy,
        "source-answer-too-large",
        "the exchange answered more than this method may",
        |query, taxonomy, answer, result| {
            let labeler = labeler.get_or_insert_with(|| {
                let mut labeler = Labeler::new(&trusted);
                labeler.add_source(source, &answer.memberships);
                labeler
            });
            check_source_result(query, taxonomy, source, result, labeler, now)
        },
    )
}

fn check_source_result(
    query: &BrowseQuery,
    taxonomy: &Taxonomy,
    source: &str,
    result: &BrowseResult,
    labeler: &mut Labeler<'_>,
    now: u64,
) -> ResultCheck {
    let verdict = intent::verify_envelope(&result.envelope, now);
    if !verdict.verified {
        return ResultCheck::unverified(result.intent_id.clone());
    }
    let (Some(payload), Some(issuer), Some(issued_at_secs)) =
        (verdict.payload, verdict.issuer, verdict.issued_at_secs)
    else {
        return ResultCheck::unverified(result.intent_id.clone());
    };
    let mut check =
        browse::check_result(query, taxonomy, &payload, issued_at_secs, result, Some(&issuer), now);
    let areas = payload.areas();
    let label = labeler
        .label(
            source,
            &issuer,
            IntentRef {
                intent_id: &payload.intent_id,
                categories: Some(&payload.categories),
                areas: Some(&areas),
            },
            now,
        )
        .label;
    check.membership = Some(label);
    check
}

#[cfg(test)]
mod tests;
