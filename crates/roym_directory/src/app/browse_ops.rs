//! `directory.browse` (wire-reachable) and `directory.browse-source` (local,
//! owner-only).
//!
//! `directory.browse` reuses the shared browse reads and evaluator over
//! `search_index` (`BrowseIndexRow`), attaches stored envelopes from
//! `publications` and stored thumbnails from `thumbnails`, and sends each
//! page issuer's membership evidence once. `directory.browse-source` calls one
//! remote directory and checks every returned result on this node.

use std::collections::{BTreeMap, HashMap};

use serde_json::{Value, json};
use syneroym_app_host::{AppDataLayer, AppHost, types::data_layer::DataLayerError};
use syneroym_roym_core::{
    area::Area,
    browse::{
        self, BROWSE_CALL_CAP_BYTES, BrowseItem, BrowseOutput, BrowseQuery, BrowseResult,
        DIRECTORY_PAGE_SIZE, DIRECTORY_READ_LIMIT, DIRECTORY_ROW_LIMIT, FacetRow,
        MAX_SKIPPED_CURRENCY, Matched, PagedResult, ResultCheck, ResultThumb, Skip,
        SkippedCurrency, ThumbSource, Truncated, Verdict,
    },
    clock,
    directory::AreaMatch,
    envelope::Response,
    intent::{self, IntentKind, MAX_SHOP_ADDRESS_LEN},
    membership::{self, CheckInput, IntentRef, MembershipEvidence},
    method::{
        Reply,
        directory::{BrowseSourceInput, BrowseSourceOutput},
    },
    paging, person, services,
    taxonomy::{self, Taxonomy},
};

use super::{
    PUBLICATIONS, SOURCES,
    client_sources::{SourceRow, remote_reply},
    ensure_coll, ensure_search_index, issuer_did,
    publication_ops::{self, PublicationRow},
    remote_call,
    search_ops::{self, BrowseIndexRow, CandidateError},
    synorg, thumbnail_ops,
};

type StandingMap = BTreeMap<String, MembershipEvidence>;
type SourceMap = HashMap<String, (String, String, AreaMatch, usize)>;
type PagedItem = (PagedResult, Option<(String, MembershipEvidence)>);

struct BrowseContext<'a> {
    query: &'a BrowseQuery,
    taxonomy: &'a Taxonomy,
    own_issuer: Option<&'a str>,
    now: u64,
}

pub(crate) async fn browse<H: AppHost>(host: &H, query: BrowseQuery) -> Reply<BrowseOutput> {
    query.check().map_err(|error| error.response())?;
    let now = clock::now_secs();
    if query.kind() == IntentKind::Want {
        return Ok(empty_page(now));
    }
    let Some(taxonomy) = taxonomy::base() else {
        return Err(Response::internal_error("the base taxonomy did not load"));
    };
    if let Err(e) = ensure_search_index(host).await {
        return Err(Response::internal_error(e));
    }
    if let Err(e) = ensure_coll(host, PUBLICATIONS, &[]).await {
        return Err(Response::internal_error(e));
    }
    if let Ok(Some(settings)) = synorg::load_settings(host).await {
        let _ = publication_ops::prune_expired_publications(host, settings.retention_secs).await;
    }

    let own_issuer = issuer_did(host).await;
    let ctx = BrowseContext { query: &query, taxonomy, own_issuer: own_issuer.as_deref(), now };
    let reads = browse::reads(&query, taxonomy);
    let (matched, sources, result_standing, results_truncated) =
        scan_matches(host, &reads.results, &ctx).await?;

    let (facets, facets_truncated) =
        compute_facets(host, reads.facets.as_ref(), &ctx, &matched, results_truncated).await?;

    let skipped_currency = match &reads.other_currency {
        Some(filter) => count_other_currency(host, filter, &ctx).await?,
        None => SkippedCurrency::default(),
    };

    let selection = browse::page(&query, &matched);
    let paged =
        page_results(host, &query, &selection, &matched, &sources, &result_standing).await?;
    let output = BrowseOutput {
        results: Vec::new(),
        facets,
        issuers: BTreeMap::new(),
        next_cursor: None,
        truncated: Truncated { results: results_truncated, facets: facets_truncated },
        skipped_currency,
        answered_at_secs: now,
    };
    Ok(browse::fill_directory_page(output, paged, selection.next_cursor))
}

async fn compute_facets<H: AppHost>(
    host: &H,
    facet_filter: Option<&Value>,
    ctx: &BrowseContext<'_>,
    matched: &[Matched],
    results_truncated: bool,
) -> Result<(browse::Facets, bool), Response> {
    let Some(filter) = facet_filter else {
        let refs: Vec<FacetRow> = matched
            .iter()
            .map(|matched| FacetRow { item: &matched.item, areas: &matched.areas })
            .collect();
        return Ok((browse::facets(ctx.query, ctx.taxonomy, &refs), results_truncated));
    };
    let (listed_rows, _, truncated) =
        read_listed(host, filter, ctx, DIRECTORY_READ_LIMIT, DIRECTORY_PAGE_SIZE).await?;
    let items: Vec<(BrowseItem, Vec<Area>)> = listed_rows
        .into_iter()
        .map(|(row, _)| (row.browse, row.area.into_iter().collect()))
        .collect();
    let refs: Vec<FacetRow> = items.iter().map(|(item, areas)| FacetRow { item, areas }).collect();
    Ok((browse::facets(ctx.query, ctx.taxonomy, &refs), truncated))
}

fn empty_page(now: u64) -> BrowseOutput {
    BrowseOutput { answered_at_secs: now, ..Default::default() }
}

fn directory_filter(query_part: &Value, query: &BrowseQuery, now: u64) -> Value {
    let mut clauses = search_ops::listed_clauses(now);
    if query_part.as_object().is_some_and(|object| !object.is_empty()) {
        clauses.push(query_part.clone());
    }
    clauses.extend(search_ops::area_and_text_clauses(query.area.as_ref(), query.text.as_deref()));
    json!({ "$and": clauses })
}

async fn read_listed<H: AppHost>(
    host: &H,
    query_part: &Value,
    ctx: &BrowseContext<'_>,
    ceiling: usize,
    page_size: u32,
) -> Result<(Vec<(BrowseIndexRow, AreaMatch)>, StandingMap, bool), Response> {
    let filter = directory_filter(query_part, ctx.query, ctx.now);
    let (candidates, truncated) = match search_ops::collect_search_candidates::<H, BrowseIndexRow>(
        host,
        &filter,
        ceiling,
        Some(DIRECTORY_ROW_LIMIT),
        page_size,
    )
    .await
    {
        Ok(v) => v,
        Err(CandidateError::Refused(m)) => return Err(Response::invalid_params(m)),
        Err(CandidateError::Host(e)) => return Err(Response::internal_error(e)),
    };
    let by_offering = search_ops::refine_by_offering(candidates, ctx.query.area.as_ref());
    let standing = search_ops::standing_by_issuer(host, by_offering.values())
        .await
        .map_err(Response::internal_error)?;
    let listed_rows = by_offering
        .into_values()
        .filter(|(row, _)| search_ops::listed(&standing, row, ctx.own_issuer, ctx.now))
        .collect();
    Ok((listed_rows, standing, truncated))
}

async fn scan_matches<H: AppHost>(
    host: &H,
    filter: &Value,
    ctx: &BrowseContext<'_>,
) -> Result<(Vec<Matched>, SourceMap, StandingMap, bool), Response> {
    let (rows, standing, truncated) =
        read_listed(host, filter, ctx, DIRECTORY_READ_LIMIT, DIRECTORY_PAGE_SIZE).await?;
    let mut matched = Vec::new();
    let mut sources = HashMap::new();
    for (row, area_match) in rows {
        let areas: Vec<Area> = row.area.into_iter().collect();
        let verdict = browse::evaluate(ctx.query, ctx.taxonomy, &row.browse, &areas, Skip::Nothing);
        if verdict.is_match() {
            sources.insert(
                row.intent_id.clone(),
                (row.record_id, row.issuer, area_match, matched.len()),
            );
            matched.push(Matched { item: row.browse, areas, verdict });
        }
    }
    Ok((matched, sources, standing, truncated))
}

async fn count_other_currency<H: AppHost>(
    host: &H,
    filter: &Value,
    ctx: &BrowseContext<'_>,
) -> Result<SkippedCurrency, Response> {
    let (rows, _, truncated) =
        read_listed(host, filter, ctx, MAX_SKIPPED_CURRENCY as usize, MAX_SKIPPED_CURRENCY).await?;
    let mut without_price = ctx.query.clone();
    without_price.price = None;
    let mut count = 0u32;
    for (row, _) in rows {
        let areas: Vec<Area> = row.area.into_iter().collect();
        if browse::evaluate(&without_price, ctx.taxonomy, &row.browse, &areas, Skip::Nothing)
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
    query: &BrowseQuery,
    selection: &browse::PageSelection,
    matched: &[Matched],
    sources: &SourceMap,
    standing: &StandingMap,
) -> Result<Vec<PagedItem>, Response> {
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
            query.thumbnails,
        )
        .await;
        let evidence = standing.get(issuer).cloned().unwrap_or_default();
        paged.push((
            PagedResult { result, cursor: selection.cursors[index].clone() },
            Some((issuer.clone(), evidence)),
        ));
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
            source: ThumbSource::Directory,
            data: Some(data),
        };
    }
    ResultThumb { hash: hash.to_string(), source: ThumbSource::Shop, data: None }
}

/// Calls `directory.browse` on one remote directory and verifies every result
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
    let pinned_issuer = load_pinned_issuer(host, &input.source).await;
    let frame = json!({ "method": "directory.browse", "params": input.query }).to_string();
    let raw = match remote_call::call_remote(host, &input.source, services::DIRECTORY, &frame, true)
        .await
    {
        Ok(raw) => raw,
        Err(e) => {
            let reason = remote_call::unreachable_reason(&e);
            return Err(Response::internal_error(format!(
                "the directory could not be reached: {reason}"
            ))
            .with_data(json!({ "code": "source-unreachable", "reason": reason })));
        }
    };
    remote_call::check_answer_cap(
        &raw,
        BROWSE_CALL_CAP_BYTES,
        "source-answer-too-large",
        "the directory answered more than this method may",
    )?;
    let answer = remote_reply::<BrowseOutput>(&raw)?;
    let max_results = input.query.page_size() as usize;
    if answer.results.len() > max_results {
        return Err(Response::invalid_params("the directory answered more results than asked")
            .with_data(json!({
                "code": "source-answer-too-large",
                "reason": "results",
                "count": answer.results.len(),
                "limit": max_results,
            })));
    }
    let now = clock::now_secs();
    let checks = answer
        .results
        .iter()
        .map(|result| {
            check_source_result(
                &input.query,
                taxonomy,
                result,
                &answer.issuers,
                pinned_issuer.as_deref(),
                now,
            )
        })
        .collect();
    Ok(BrowseSourceOutput { answer, checks })
}

async fn load_pinned_issuer<H: AppHost>(host: &H, source: &str) -> Option<String> {
    let row = match AppDataLayer::get(host, SOURCES.to_string(), source.to_string()).await {
        Ok(Some(row)) => row,
        Ok(None) | Err(DataLayerError::CollectionNotFound) | Err(_) => return None,
    };
    serde_json::from_slice::<SourceRow>(&row.payload).ok().and_then(|s| s.issuer_did)
}

fn check_source_result(
    query: &BrowseQuery,
    taxonomy: &Taxonomy,
    result: &BrowseResult,
    issuers: &StandingMap,
    pinned_issuer: Option<&str>,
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
    let mut check = browse::check_result(query, taxonomy, &payload, issued_at_secs, result);
    let areas = payload.location.as_ref().map(|loc| loc.service_area.clone()).unwrap_or_default();
    let evidence = issuers.get(&issuer).cloned().unwrap_or_default();
    let membership_verdict = membership::evaluate(
        &evidence,
        &CheckInput {
            pinned_issuer,
            member_did: &issuer,
            offering: Some(IntentRef {
                intent_id: &payload.intent_id,
                categories: Some(&payload.categories),
                areas: Some(&areas),
            }),
            now_secs: now,
            evidence_as_of_secs: now,
        },
    );
    check.membership = Some(membership_verdict);
    check
}
