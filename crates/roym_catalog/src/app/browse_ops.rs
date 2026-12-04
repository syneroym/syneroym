//! `shop.browse`: the owner's current active offerings that match one query.
//!
//! The data layer narrows the read with the stored browse columns, then the
//! pure evaluator makes the exact decision. The method writes nothing and
//! calls no other service. A node with no `intents` collection answers an
//! empty page.

use std::collections::{BTreeMap, HashMap};

use serde::Deserialize;
use serde_json::{Value, json};
use syneroym_app_host::{AppHost, types::data_layer::DataLayerError};
use syneroym_roym_core::{
    area::Area,
    browse::{
        self, BrowseItem, BrowseOutput, BrowseQuery, BrowseResult, FacetRow, MAX_SKIPPED_CURRENCY,
        Matched, PagedResult, ResultThumb, SHOP_READ_LIMIT, Skip, SkippedCurrency, ThumbSource,
        Truncated, Verdict,
    },
    clock,
    directory::AreaMatch,
    envelope::Response,
    intent::{IntentKind, IntentPayload, IntentStatus},
    method::Reply,
    paging::Pages,
    record::Envelope,
    taxonomy,
};

use super::{INTENTS, image_ops, intent_ops};

#[cfg(test)]
mod tests;

/// Rows per page in a browse read.
const SHOP_PAGE_SIZE: u32 = 50;
/// The most rows the other-currency count reads.
const CURRENCY_COUNT_LIMIT: usize = MAX_SKIPPED_CURRENCY as usize;

/// The fields of an `intents` row a browse read needs. The browse columns are
/// used by the data-layer filter, not read here.
#[derive(Debug, Deserialize)]
struct Row {
    envelope: String,
    record_id: String,
    intent_id: String,
    kind: IntentKind,
    status: IntentStatus,
}

/// One row that passed the checks every read shares: a current active
/// offering, a parsed payload, and the text test.
struct Candidate {
    row: Row,
    item: BrowseItem,
    areas: Vec<Area>,
}

/// One browse call.
pub(crate) async fn browse<H: AppHost>(host: &H, query: BrowseQuery) -> Reply<BrowseOutput> {
    query.check().map_err(|error| error.response())?;
    let now = clock::now_secs();
    if query.kind() == IntentKind::Want {
        return Ok(empty_page(now));
    }
    let Some(taxonomy) = taxonomy::base() else {
        return Err(Response::internal_error("the base taxonomy did not load"));
    };
    let reads = browse::reads(&query, taxonomy);
    // One call's reads overlap: the facet read holds the result rows, and a
    // row with the same record id has the same signed payload. Parse each
    // version once.
    let mut cache = HashMap::new();
    let (matched, record_ids, results_truncated) =
        scan_matches(host, &shop_filter(&reads.results), &query, taxonomy, &mut cache).await?;

    let (facets, facets_truncated) = match &reads.facets {
        Some(filter) => {
            let (rows, truncated) =
                scan_facets(host, &shop_filter(filter), &query, &mut cache).await?;
            let refs: Vec<FacetRow> =
                rows.iter().map(|(item, areas)| FacetRow { item, areas }).collect();
            (browse::facets(&query, taxonomy, &refs), truncated)
        }
        None => {
            let refs: Vec<FacetRow> = matched
                .iter()
                .map(|matched| FacetRow { item: &matched.item, areas: &matched.areas })
                .collect();
            (browse::facets(&query, taxonomy, &refs), results_truncated)
        }
    };

    let skipped_currency = match &reads.other_currency {
        Some(filter) => {
            let (count, at_least) =
                count_other_currency(host, &shop_filter(filter), &query, taxonomy, &mut cache)
                    .await?;
            SkippedCurrency { count, at_least }
        }
        None => SkippedCurrency::default(),
    };

    let selection = browse::page(&query, &matched);
    let paged = page_results(host, &query, &selection, &matched, &record_ids).await?;
    let output = BrowseOutput {
        results: Vec::new(),
        facets,
        issuers: BTreeMap::new(),
        next_cursor: None,
        truncated: Truncated { results: results_truncated, facets: facets_truncated },
        skipped_currency,
        answered_at_secs: now,
    };
    Ok(browse::fill_page(output, paged, selection.next_cursor))
}

fn empty_page(now: u64) -> BrowseOutput {
    BrowseOutput {
        results: Vec::new(),
        facets: browse::Facets::default(),
        issuers: BTreeMap::new(),
        next_cursor: None,
        truncated: Truncated::default(),
        skipped_currency: SkippedCurrency::default(),
        answered_at_secs: now,
    }
}

/// The base clauses every shop browse read shares, beside the query's own.
pub(crate) fn shop_filter(query_part: &Value) -> String {
    let mut clauses = vec![json!({ "status": "active" }), json!({ "kind": "offer" })];
    if query_part.as_object().is_some_and(|object| !object.is_empty()) {
        clauses.push(query_part.clone());
    }
    json!({ "$and": clauses }).to_string()
}

/// Reads rows in id order until the limit, then says whether more remain.
async fn read_rows<H: AppHost>(
    host: &H,
    filter: &str,
    limit: usize,
) -> Result<(Vec<Row>, bool), Response> {
    let mut rows = Vec::new();
    let mut seen = 0usize;
    let mut pages =
        Pages::new(host, INTENTS, Some(filter.to_string())).with_page_size(SHOP_PAGE_SIZE);
    loop {
        let records = match pages.next_page_typed().await {
            Ok(Some(records)) => records,
            Ok(None) => return Ok((rows, false)),
            Err(DataLayerError::CollectionNotFound) => return Ok((Vec::new(), false)),
            Err(e) => return Err(Response::internal_error(e.to_string())),
        };
        for record in records {
            seen += 1;
            if let Ok(row) = serde_json::from_slice::<Row>(&record.payload) {
                rows.push(row);
            }
        }
        if seen >= limit {
            return Ok((rows, !pages.is_done()));
        }
    }
}

/// The result read: keeps the rows that match the whole query, and remembers
/// each one's signed version and its place in `matched` so the page can check
/// it again without parsing the envelope a second time.
async fn scan_matches<H: AppHost>(
    host: &H,
    filter: &str,
    query: &BrowseQuery,
    taxonomy: &taxonomy::Taxonomy,
    cache: &mut HashMap<String, (BrowseItem, Vec<Area>)>,
) -> Result<(Vec<Matched>, HashMap<String, (String, usize)>, bool), Response> {
    let (rows, truncated) = read_rows(host, filter, SHOP_READ_LIMIT).await?;
    let mut matched = Vec::new();
    let mut sources = HashMap::new();
    for candidate in candidates(rows, query, cache) {
        let verdict =
            browse::evaluate(query, taxonomy, &candidate.item, &candidate.areas, Skip::Nothing);
        if verdict.is_match() {
            sources.insert(
                candidate.row.intent_id.clone(),
                (candidate.row.record_id.clone(), matched.len()),
            );
            matched.push(Matched { item: candidate.item, areas: candidate.areas, verdict });
        }
    }
    Ok((matched, sources, truncated))
}

/// The facet read: keeps the rows the result read would drop, so each facet
/// can count the choices its own filter hides.
async fn scan_facets<H: AppHost>(
    host: &H,
    filter: &str,
    query: &BrowseQuery,
    cache: &mut HashMap<String, (BrowseItem, Vec<Area>)>,
) -> Result<(Vec<(BrowseItem, Vec<Area>)>, bool), Response> {
    let (rows, truncated) = read_rows(host, filter, SHOP_READ_LIMIT).await?;
    let out = candidates(rows, query, cache)
        .into_iter()
        .map(|candidate| (candidate.item, candidate.areas))
        .collect();
    Ok((out, truncated))
}

async fn count_other_currency<H: AppHost>(
    host: &H,
    filter: &str,
    query: &BrowseQuery,
    taxonomy: &taxonomy::Taxonomy,
    cache: &mut HashMap<String, (BrowseItem, Vec<Area>)>,
) -> Result<(u32, bool), Response> {
    let (rows, truncated) = read_rows(host, filter, CURRENCY_COUNT_LIMIT).await?;
    // The SQL part cannot test the shop's text and area, so the count applies
    // the rest of the query in the guest. The price filter is left out: every
    // row it read is in another currency by construction.
    let mut without_price = query.clone();
    without_price.price = None;
    let mut count = 0u32;
    for candidate in candidates(rows, query, cache) {
        if browse::evaluate(
            &without_price,
            taxonomy,
            &candidate.item,
            &candidate.areas,
            Skip::Nothing,
        )
        .is_match()
        {
            count += 1;
        }
    }
    Ok((count, truncated))
}

/// The checks every browse read shares, so a rule changes in one place. A
/// row whose record id was parsed in an earlier read of this call reuses it.
fn candidates(
    rows: Vec<Row>,
    query: &BrowseQuery,
    cache: &mut HashMap<String, (BrowseItem, Vec<Area>)>,
) -> Vec<Candidate> {
    let mut out = Vec::new();
    for row in rows {
        if row.kind != IntentKind::Offer || row.status != IntentStatus::Active {
            continue;
        }
        if let Some((item, areas)) = cache.get(&row.record_id) {
            out.push(Candidate { row, item: item.clone(), areas: areas.clone() });
            continue;
        }
        let Some((payload, issued_at_secs)) = parse_row(&row) else { continue };
        if let Some(text) = &query.text
            && !text.trim().is_empty()
            && !browse::text_contains(&payload, text)
        {
            continue;
        }
        let item = BrowseItem::from_payload(&payload, issued_at_secs);
        let areas = areas_of(&payload);
        cache.insert(row.record_id.clone(), (item.clone(), areas.clone()));
        out.push(Candidate { row, item, areas });
    }
    out
}

fn parse_row(row: &Row) -> Option<(IntentPayload, u64)> {
    let envelope = Envelope::from_json(&row.envelope).ok()?;
    let payload = serde_json::from_value(envelope.payload).ok()?;
    Some((payload, envelope.issued_at_secs))
}

fn areas_of(payload: &IntentPayload) -> Vec<Area> {
    payload.location.as_ref().map(|location| location.service_area.clone()).unwrap_or_default()
}

/// Reads the chosen page's envelopes again, so a row that changed between the
/// two reads is not served. The row's signed version did not change when its
/// record id matches, so the scan's parsed item and verdict are still valid.
async fn page_results<H: AppHost>(
    host: &H,
    query: &BrowseQuery,
    selection: &browse::PageSelection,
    matched: &[Matched],
    sources: &HashMap<String, (String, usize)>,
) -> Result<Vec<PagedResult>, Response> {
    let mut paged = Vec::new();
    for (index, intent_id) in selection.ids.iter().enumerate() {
        let Some((record_id, source_index)) = sources.get(intent_id) else { continue };
        let Some(state) = intent_ops::intent_state(host, intent_id).await? else { continue };
        if state.kind != IntentKind::Offer || state.status != IntentStatus::Active {
            continue;
        }
        if &state.record_id != record_id {
            continue;
        }
        let Some(matched) = matched.get(*source_index) else { continue };
        let mut result =
            build_result(&state, &matched.item, &matched.verdict, &matched.areas, query);
        if query.thumbnails
            && let Some(thumb) = &mut result.thumb
        {
            thumb.data = thumb_data(host, &thumb.hash).await;
        }
        paged.push(PagedResult { result, cursor: selection.cursors[index].clone() });
    }
    Ok(paged)
}

fn build_result(
    state: &intent_ops::IntentState,
    item: &BrowseItem,
    verdict: &Verdict,
    areas: &[Area],
    query: &BrowseQuery,
) -> BrowseResult {
    let variant_ids = match verdict {
        Verdict::Match { variant_ids, .. } => variant_ids.clone(),
        _ => Vec::new(),
    };
    let area_match =
        browse::area_match(query.area.as_ref(), areas).unwrap_or(AreaMatch::NoAreaStated);
    let thumb = item.thumb_hash.clone().map(|hash| ResultThumb {
        hash,
        source: ThumbSource::Shop,
        data: None,
    });
    BrowseResult {
        intent_id: item.intent_id.clone(),
        record_id: state.record_id.clone(),
        envelope: state.envelope.clone(),
        issued_at_secs: item.issued_at_secs,
        variant_ids,
        area_match,
        thumb,
    }
}

/// A thumbnail is one stored image, at most 32 KiB. A missing row or a
/// failed read gives a result with no picture, never an error.
async fn thumb_data<H: AppHost>(host: &H, hash: &str) -> Option<String> {
    let row = image_ops::get_image_row(host, hash).await.ok().flatten()?;
    image_ops::read_part(host, row, 0).await.ok().map(|part| part.data)
}
