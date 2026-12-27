//! Server half: search index and exchange browse reads.

use std::{
    collections::{BTreeMap, BTreeSet},
    slice,
};

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use syneroym_app_host::{AppDataLayer, AppHost, types::data_layer::DataLayerError};
use syneroym_roym_core::{
    area::{self, Area},
    browse::{self, AreaMatch, BrowseColumns, BrowseItem, BrowseQuery},
    clock,
    envelope::Response,
    intent::{self, IntentKind, IntentStatus, OpenTo},
    matching,
    method::{NoParams, Reply, exchange::ExchangeSettings},
    paging::{self, Pages},
};

use super::{
    PUBLICATIONS, SEARCH_INDEX, ensure_search_index, evidence::publishers,
    publication_ops::PublicationRow, put_json, status_cache, synorg,
};

#[cfg(test)]
pub(in crate::app) mod tests;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct ReindexOutput {
    pub rebuilt: u64,
}

/// The full index row written by every index writer and read by
/// `exchange.search`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(in crate::app) struct BrowseIndexRow {
    pub(in crate::app) intent_id: String,
    pub(in crate::app) record_id: String,
    pub(in crate::app) area_index: u32,
    pub(in crate::app) issuer: String,
    pub(in crate::app) status: String,
    pub(in crate::app) issued_at_secs: u64,
    pub(in crate::app) received_at_secs: u64,
    #[serde(flatten)]
    pub(in crate::app) columns: BrowseColumns,
    pub(in crate::app) text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(in crate::app) area_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(in crate::app) min_lat_e6: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(in crate::app) max_lat_e6: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(in crate::app) min_lon_e6: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(in crate::app) max_lon_e6: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(in crate::app) area: Option<Area>,
    pub(in crate::app) listed_from_secs: u64,
    pub(in crate::app) listed_until_secs: u64,
    pub(in crate::app) closes_at_secs: u64,
    // A want's query, the fields matching and notification decisions read,
    // and the flags the match jobs filter on without reading envelopes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(in crate::app) inbox_address: Option<String>,
    #[serde(default)]
    pub(in crate::app) notify: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(in crate::app) want_query: Option<BrowseQuery>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(in crate::app) members_of: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(in crate::app) listed_by: Option<String>,
    pub(in crate::app) browse: BrowseItem,
}

pub(in crate::app) trait IndexRow {
    fn intent_id(&self) -> &str;
    fn area_index(&self) -> u32;
    fn area(&self) -> Option<&Area>;
    fn browse_item(&self) -> &BrowseItem;
}

impl IndexRow for BrowseIndexRow {
    fn intent_id(&self) -> &str {
        &self.intent_id
    }

    fn area_index(&self) -> u32 {
        self.area_index
    }

    fn area(&self) -> Option<&Area> {
        self.area.as_ref()
    }

    fn browse_item(&self) -> &BrowseItem {
        &self.browse
    }
}

pub(in crate::app) fn index_text(
    payload: &intent::IntentPayload,
    shop_name: Option<&str>,
) -> String {
    let mut parts: Vec<&str> = Vec::new();
    if let Some(name) = shop_name.filter(|name| !name.is_empty()) {
        parts.push(name);
    }
    if !payload.title.is_empty() {
        parts.push(&payload.title);
    }
    if !payload.summary.is_empty() {
        parts.push(&payload.summary);
    }
    if let Some(want) = &payload.want {
        if !want.description.text.is_empty() {
            parts.push(&want.description.text);
        }
        for translation in &want.description.translations {
            if !translation.text.is_empty() {
                parts.push(&translation.text);
            }
        }
    }
    for cat in &payload.categories {
        if !cat.is_empty() {
            parts.push(cat);
        }
    }
    for trans in &payload.translations {
        if !trans.title.is_empty() {
            parts.push(&trans.title);
        }
        if !trans.summary.is_empty() {
            parts.push(&trans.summary);
        }
    }
    parts.join(" ")
}

pub(in crate::app) fn search_index_key(intent_id: &str, area_index: u32) -> String {
    format!("{intent_id}#{area_index}")
}

/// Every index row of one intent, across its stated areas.
pub(in crate::app) async fn rows_for_intent<H: AppHost>(
    host: &H,
    intent_id: &str,
) -> Result<Vec<BrowseIndexRow>, String> {
    let filter = json!({ "intent_id": intent_id }).to_string();
    paging::query_all(host, SEARCH_INDEX, Some(filter)).await
}

pub(in crate::app) fn build_index_rows(
    payload: &intent::IntentPayload,
    record_id: &str,
    issuer: &str,
    issued_at_secs: u64,
    received_at_secs: u64,
    shop_name: Option<&str>,
    listed: (u64, u64, Option<String>),
) -> Vec<BrowseIndexRow> {
    let (listed_from_secs, listed_until_secs, listed_by) = listed;
    let status = match payload.status {
        IntentStatus::Active => "active",
        IntentStatus::Withdrawn => "withdrawn",
        IntentStatus::Draft => "draft",
    }
    .to_string();
    let columns = BrowseColumns::from_payload(payload);
    let browse = BrowseItem::from_payload(payload, issued_at_secs);
    let text = index_text(payload, shop_name);
    let inbox_address = payload.inbox_address.clone();
    let notify = inbox_address.is_some();
    let want_query = (payload.kind == IntentKind::Want).then(|| matching::query_for_want(payload));
    let members_of = (payload.kind == IntentKind::Offer)
        .then_some(payload.relationship.as_ref())
        .flatten()
        .filter(|rel| rel.open_to == OpenTo::Members)
        .and_then(|rel| rel.member_of.clone());

    let areas = payload.areas();
    let closes_at_secs = payload.closes_at_secs().unwrap_or(status_cache::OPEN_LISTED_UNTIL_SECS);
    if areas.is_empty() {
        return vec![BrowseIndexRow {
            intent_id: payload.intent_id.clone(),
            record_id: record_id.to_string(),
            area_index: 0,
            issuer: issuer.to_string(),
            status,
            issued_at_secs,
            received_at_secs,
            columns,
            text,
            area_label: None,
            min_lat_e6: None,
            max_lat_e6: None,
            min_lon_e6: None,
            max_lon_e6: None,
            area: None,
            listed_from_secs,
            listed_until_secs,
            closes_at_secs,
            inbox_address,
            notify,
            want_query,
            members_of,
            listed_by,
            browse,
        }];
    }
    areas
        .into_iter()
        .enumerate()
        .map(|(i, a)| {
            let bbox = area::bounding_box(&a);
            let area_label = match &a {
                Area::Named { label, .. } => Some(area::normalize_label(label)),
                _ => None,
            };
            BrowseIndexRow {
                intent_id: payload.intent_id.clone(),
                record_id: record_id.to_string(),
                area_index: i as u32,
                issuer: issuer.to_string(),
                status: status.clone(),
                issued_at_secs,
                received_at_secs,
                columns: columns.clone(),
                text: text.clone(),
                area_label,
                min_lat_e6: bbox.map(|b| b.min_lat_e6),
                max_lat_e6: bbox.map(|b| b.max_lat_e6),
                min_lon_e6: bbox.map(|b| b.min_lon_e6),
                max_lon_e6: bbox.map(|b| b.max_lon_e6),
                area: Some(a),
                listed_from_secs,
                listed_until_secs,
                closes_at_secs,
                inbox_address: inbox_address.clone(),
                notify,
                want_query: want_query.clone(),
                members_of: members_of.clone(),
                listed_by: listed_by.clone(),
                browse: browse.clone(),
            }
        })
        .collect()
}

fn area_match_precedence(m: &AreaMatch) -> u8 {
    match m {
        AreaMatch::Geometric { .. } => 0,
        AreaMatch::Named { .. } => 1,
        AreaMatch::Remote => 2,
        AreaMatch::NoAreaStated => 3,
        AreaMatch::NotQueried => 4,
    }
}

pub(in crate::app) fn listed_clauses(now: u64, kind: IntentKind) -> Vec<Value> {
    vec![
        json!({ "status": "active" }),
        json!({ "kind": kind }),
        json!({ "listed_from_secs": { "$lte": now } }),
        json!({ "listed_until_secs": { "$gt": now } }),
        json!({ "closes_at_secs": { "$gt": now } }),
    ]
}

pub(in crate::app) fn area_and_text_clauses(query: &BrowseQuery) -> Vec<Value> {
    let mut clauses = Vec::new();
    if let Some(text) = query.text.as_deref()
        && !text.trim().is_empty()
    {
        clauses.push(json!({ "text": { "$search": text } }));
    }
    let geometric_query = matches!(query.area, Some(Area::Bbox { .. }) | Some(Area::Circle { .. }));
    let area_clause = if let Some(q_area) = query.area.as_ref() {
        if geometric_query && let Some(bbox) = area::bounding_box(q_area) {
            Some(json!([{ "min_lat_e6": { "$lte": bbox.max_lat_e6 } },
                { "max_lat_e6": { "$gte": bbox.min_lat_e6 } },
                { "min_lon_e6": { "$lte": bbox.max_lon_e6 } },
                { "max_lon_e6": { "$gte" : bbox.min_lon_e6 } }]))
        } else if let Area::Named { label, .. } = q_area {
            // A named-area query narrows the sieve by label, the way a
            // geometric one narrows it by bounding box -- so an exchange
            // with more matching offerings than the candidate ceiling
            // cannot truncate the wanted label away in hash order.
            Some(json!({ "area_label": area::normalize_label(label) }))
        } else {
            None
        }
    } else {
        None
    };
    if let Some(clause) = area_clause {
        if query.include_remote {
            let area_part =
                if let Some(list) = clause.as_array() { json!({ "$and": list }) } else { clause };
            clauses.push(json!({ "$or": [area_part, { "remote": true }] }));
        } else if let Some(list) = clause.as_array() {
            clauses.extend(list.iter().cloned());
        } else {
            clauses.push(clause);
        }
    }
    clauses
}

pub(in crate::app) enum CandidateError {
    Refused(String),
    Host(String),
}

/// Pages through `search_index` rows matching `filter` until either the
/// host runs out of pages, distinct offerings reach `ceiling`, or rows read
/// reach `max_rows`.
pub(in crate::app) async fn collect_search_candidates<
    H: AppHost,
    R: DeserializeOwned + IndexRow,
>(
    host: &H,
    filter: &Value,
    ceiling: usize,
    max_rows: Option<usize>,
    page_size: u32,
) -> Result<(Vec<R>, bool), CandidateError> {
    let mut candidates: Vec<R> = Vec::new();
    let mut distinct_intents: BTreeSet<String> = BTreeSet::new();
    let mut rows_seen = 0usize;
    let mut truncated = false;
    let mut pages =
        Pages::new(host, SEARCH_INDEX, Some(filter.to_string())).with_page_size(page_size);
    loop {
        let records_opt = match pages.next_page_typed().await {
            Ok(opt) => opt,
            Err(DataLayerError::SchemaViolation(msg)) => {
                return Err(CandidateError::Refused(msg));
            }
            Err(e) => return Err(CandidateError::Host(e.to_string())),
        };
        let Some(records) = records_opt else {
            break;
        };
        for r in records {
            rows_seen += 1;
            if let Ok(row) = serde_json::from_slice::<R>(&r.payload) {
                distinct_intents.insert(row.intent_id().to_string());
                candidates.push(row);
            }
        }
        let hit_rows = max_rows.is_some_and(|limit| rows_seen >= limit);
        if distinct_intents.len() >= ceiling || hit_rows {
            truncated = if max_rows.is_some() { !pages.is_done() } else { true };
            break;
        }
    }
    Ok((candidates, truncated))
}

/// One candidate row next to its text score, when the results read was
/// ranked.
#[derive(Debug, Clone)]
pub(in crate::app) struct ScoredRow<R> {
    pub row: R,
    pub score: Option<f64>,
}

/// Refines candidates to exactly one row per offering and computes each
/// one's `AreaMatch`. A geometric query keeps only rows whose stored area
/// actually intersects; a named-area query keeps only matching labels; a
/// remote offering passes when `include_remote` is set; no area at all
/// keeps everything the filter already admitted. Among an offering's
/// several rows the more specific `AreaMatch` wins (see
/// `area_match_precedence`), then the better text score. The returned rows
/// keep first-seen order; each carries its winning score.
pub(in crate::app) fn refine_by_offering<R: IndexRow>(
    candidates: Vec<ScoredRow<R>>,
    query: &BrowseQuery,
) -> Vec<(R, AreaMatch, Option<f64>)> {
    let mut order: Vec<String> = Vec::new();
    let mut by_offering: BTreeMap<String, (R, AreaMatch, Option<f64>)> = BTreeMap::new();
    for candidate in candidates {
        let row = candidate.row;
        // One index row holds one area; the shared rule reports the row's own
        // area index, which is what the hit carries.
        let one_area = row.area().map(slice::from_ref).unwrap_or_default();
        let effective = match browse::item_area_match(query, row.browse_item(), one_area) {
            Some(AreaMatch::Geometric { .. }) => {
                AreaMatch::Geometric { area_index: row.area_index() }
            }
            Some(other) => other,
            None => continue,
        };
        let id = row.intent_id().to_string();
        let score = candidate.score;
        match by_offering.get_mut(&id) {
            None => {
                order.push(id.clone());
                by_offering.insert(id, (row, effective, score));
            }
            Some(existing) => {
                let precedence = area_match_precedence(&effective);
                let old_precedence = area_match_precedence(&existing.1);
                let better = precedence < old_precedence
                    || (precedence == old_precedence
                        && score.unwrap_or(f64::NEG_INFINITY)
                            > existing.2.unwrap_or(f64::NEG_INFINITY));
                if better {
                    *existing = (row, effective, score);
                }
            }
        }
    }
    order.into_iter().filter_map(|id| by_offering.remove(&id)).collect()
}

pub(crate) async fn reindex<H: AppHost>(host: &H, _input: NoParams) -> Reply<ReindexOutput> {
    let settings = match synorg::load_settings(host).await {
        Ok(s) => s,
        Err(e) => return Err(Response::internal_error(e)),
    };
    match rebuild_search_index(host, settings.as_ref()).await {
        Ok(rebuilt) => Ok(ReindexOutput { rebuilt }),
        Err(e) => Err(Response::internal_error(e)),
    }
}

/// Drops and rebuilds `search_index` from `publications`. Shared by the
/// `exchange.reindex` verb and `import()`: an imported bundle writes
/// `publications` directly and nothing else would ever populate the
/// projection from it, so `exchange.search` would answer zero hits for
/// offerings that are demonstrably present until an owner happened to
/// notice and reindex by hand.
pub(in crate::app) async fn rebuild_search_index<H: AppHost>(
    host: &H,
    settings: Option<&ExchangeSettings>,
) -> Result<u64, String> {
    ensure_search_index(host).await?;
    AppDataLayer::delete_many(host, SEARCH_INDEX.to_string(), json!({}).to_string())
        .await
        .map_err(|e| e.to_string())?;
    let rows: Vec<PublicationRow> = paging::query_all(host, PUBLICATIONS, None).await?;
    let now = clock::now_secs();
    let views = match settings {
        Some(settings) => Some(status_cache::load_views(host, settings, now).await?),
        None => None,
    };
    let mut rebuilt = 0u64;
    for row in rows {
        publishers::note(host, &row.issuer, row.received_at_secs).await;
        let verdict = intent::verify_envelope(&row.envelope, now);
        let Some(payload) = verdict.payload else { continue };
        let (listed_window, listed_by) = match (settings, views.as_deref()) {
            (Some(settings), Some(views)) => {
                let ((from, until), by) = status_cache::listed_window_for(
                    host,
                    settings,
                    views,
                    &row.issuer,
                    &payload.intent_id,
                    now,
                )
                .await?;
                ((from, until), by)
            }
            _ => ((0, 0), None),
        };
        for index_row in build_index_rows(
            &payload,
            &row.record_id,
            &row.issuer,
            row.issued_at_secs,
            row.received_at_secs,
            row.shop_name.as_deref(),
            (listed_window.0, listed_window.1, listed_by),
        ) {
            let key = search_index_key(&index_row.intent_id, index_row.area_index);
            if put_json(host, SEARCH_INDEX, &key, &index_row).await.is_ok() {
                rebuilt += 1;
            }
        }
    }
    Ok(rebuilt)
}
