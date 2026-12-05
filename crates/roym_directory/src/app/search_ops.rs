//! Server half: search index and directory search.

use std::{
    collections::{BTreeMap, BTreeSet, btree_map::Entry},
    slice,
};

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use syneroym_app_host::{AppDataLayer, AppHost, AppSigning, types::data_layer::DataLayerError};
use syneroym_roym_core::{
    area::{self, Area},
    browse::{self, BrowseColumns, BrowseItem},
    clock,
    directory::{
        AreaMatch, MAX_CATEGORIES, MAX_HITS_PER_QUERY, MAX_QUERY_TEXT_LEN, SearchHit, SearchQuery,
        normalize_category,
    },
    envelope::Response,
    extension,
    intent::{self, IntentStatus},
    membership::{self, CheckInput, IntentRef, MembershipEvidence, MembershipVerdict},
    method::{NoParams, Reply, directory::SearchOutput},
    paging::{self, Pages},
    taxonomy::{self, Taxonomy},
};

use super::{
    PUBLICATIONS, SEARCH_INDEX, ensure_coll, ensure_search_index, get_json, issuer_did,
    publication_ops::{self, PublicationRow},
    put_json, serde_str, standing, synorg,
};

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct ReindexOutput {
    pub rebuilt: u64,
    pub standing: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(in crate::app) struct SearchIndexRow {
    pub(in crate::app) intent_id: String,
    record_id: String,
    pub(in crate::app) area_index: u32,
    pub(in crate::app) issuer: String,
    status: String,
    issued_at_secs: u64,
    received_at_secs: u64,
    categories: String,
    text: String,
    /// Case-folded, trimmed label of this row's named service area, if it
    /// has one. Lets a named-area query push a label equality down into
    /// the host filter, the way a geometric query pushes its bounding
    /// box -- without it the sieve keeps the alphabetically-first rows and
    /// a late-hashing label can be truncated away to zero hits.
    #[serde(skip_serializing_if = "Option::is_none")]
    area_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    open_to: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    extension: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    min_lat_e6: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_lat_e6: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    min_lon_e6: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_lon_e6: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    area: Option<Area>,
    /// The listed window from `membership::listed_window` over the
    /// member's standing. `(0, 0)` = not listed. Rewritten whenever the
    /// member's standing changes; time-based changes need no rewrite
    /// changes.
    listed_from_secs: u64,
    listed_until_secs: u64,
}

/// The full index row written by every index writer and read by
/// `directory.browse`. `SearchIndexRow` omits the browse columns and
/// projection so `directory.search` stays fast.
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
    pub(in crate::app) open_to: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(in crate::app) extension: Option<String>,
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
    pub(in crate::app) browse: BrowseItem,
}

pub(in crate::app) trait IndexRow {
    fn intent_id(&self) -> &str;
    fn area_index(&self) -> u32;
    fn issuer(&self) -> &str;
    fn area(&self) -> Option<&Area>;
}

impl IndexRow for SearchIndexRow {
    fn intent_id(&self) -> &str {
        &self.intent_id
    }

    fn area_index(&self) -> u32 {
        self.area_index
    }

    fn issuer(&self) -> &str {
        &self.issuer
    }

    fn area(&self) -> Option<&Area> {
        self.area.as_ref()
    }
}

impl IndexRow for BrowseIndexRow {
    fn intent_id(&self) -> &str {
        &self.intent_id
    }

    fn area_index(&self) -> u32 {
        self.area_index
    }

    fn issuer(&self) -> &str {
        &self.issuer
    }

    fn area(&self) -> Option<&Area> {
        self.area.as_ref()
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

pub(in crate::app) fn build_index_rows(
    payload: &intent::IntentPayload,
    record_id: &str,
    issuer: &str,
    issued_at_secs: u64,
    received_at_secs: u64,
    shop_name: Option<&str>,
    listed_window: (u64, u64),
) -> Vec<BrowseIndexRow> {
    let (listed_from_secs, listed_until_secs) = listed_window;
    let status = match payload.status {
        IntentStatus::Active => "active",
        IntentStatus::Withdrawn => "withdrawn",
        IntentStatus::Draft => "draft",
    }
    .to_string();
    let columns = BrowseColumns::from_payload(payload);
    let browse = BrowseItem::from_payload(payload, issued_at_secs);
    let text = index_text(payload, shop_name);
    let open_to = payload.relationship.as_ref().map(|r| serde_str(&r.open_to));
    let extension = payload.extension.as_ref().map(|e| e.id.clone());

    let areas: Vec<Area> =
        payload.location.as_ref().map(|l| l.service_area.clone()).unwrap_or_default();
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
            open_to,
            extension,
            min_lat_e6: None,
            max_lat_e6: None,
            min_lon_e6: None,
            max_lon_e6: None,
            area: None,
            listed_from_secs,
            listed_until_secs,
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
                open_to: open_to.clone(),
                extension: extension.clone(),
                min_lat_e6: bbox.map(|b| b.min_lat_e6),
                max_lat_e6: bbox.map(|b| b.max_lat_e6),
                min_lon_e6: bbox.map(|b| b.min_lon_e6),
                max_lon_e6: bbox.map(|b| b.max_lon_e6),
                area: Some(a),
                listed_from_secs,
                listed_until_secs,
                browse: browse.clone(),
            }
        })
        .collect()
}

fn area_match_precedence(m: &AreaMatch) -> u8 {
    match m {
        AreaMatch::Geometric { .. } => 0,
        AreaMatch::Named { .. } => 1,
        AreaMatch::NoAreaStated => 2,
        AreaMatch::NotQueried => 3,
    }
}

pub(crate) async fn search<H: AppHost>(host: &H, query: SearchQuery) -> Reply<SearchOutput> {
    validate_search_query(&query)?;
    if let Err(e) = ensure_search_index(host).await {
        return Err(Response::internal_error(e));
    }
    if let Err(e) = ensure_coll(host, PUBLICATIONS, &[]).await {
        return Err(Response::internal_error(e));
    }
    // Rate-gated by the stored marker (see `prune_expired_publications`),
    // so an anonymous stranger looping this verb pays one indexed marker
    // read, not a pair of delete scans, on all but one call per five
    // minutes -- and a directory nobody probes with `info` still ages out.
    if let Ok(Some(settings)) = synorg::load_settings(host).await {
        let _ = publication_ops::prune_expired_publications(host, settings.retention_secs).await;
    }

    let Some(taxonomy) = taxonomy::base() else {
        return Err(Response::internal_error("the base taxonomy did not load"));
    };
    let now = clock::now_secs();
    let own_issuer = issuer_did(host).await;
    let filter = match build_search_filter(&query, taxonomy, now) {
        Ok(f) => f,
        Err(resp) => return Err(resp),
    };

    // The ceiling counts *distinct offerings*, not index rows: one offering
    // holds up to `MAX_AREAS` rows, so a row count would let a page of
    // multi-area offerings starve the limit.
    let ceiling = (MAX_HITS_PER_QUERY as usize) * 4;
    let (candidates, truncated) = match collect_search_candidates::<H, SearchIndexRow>(
        host,
        &filter,
        ceiling,
        None,
        paging::PAGE_SIZE,
    )
    .await
    {
        Ok(v) => v,
        Err(CandidateError::Refused(m)) => return Err(Response::invalid_params(m)),
        Err(CandidateError::Host(e)) => return Err(Response::internal_error(e)),
    };

    let by_offering = refine_by_offering(candidates, query.area.as_ref());
    let standing = match standing_by_issuer(host, by_offering.values()).await {
        Ok(s) => s,
        Err(e) => return Err(Response::internal_error(e)),
    };
    let mut hits: Vec<(SearchIndexRow, AreaMatch)> = by_offering
        .into_values()
        .filter(|(row, _)| listed(&standing, row, own_issuer.as_deref(), now))
        .collect();
    hits.sort_by(|a, b| {
        b.0.issued_at_secs.cmp(&a.0.issued_at_secs).then(a.0.intent_id.cmp(&b.0.intent_id))
    });
    let limit = query.limit.unwrap_or(MAX_HITS_PER_QUERY).min(MAX_HITS_PER_QUERY) as usize;
    hits.truncate(limit);
    let out = hits_with_envelopes(host, hits, &standing).await;

    let directory_did = match AppSigning::signing_identity(host).await {
        Ok(id) => id.signing_did,
        Err(_) => String::new(),
    };
    Ok(SearchOutput { hits: out, truncated, directory: directory_did, answered_at_secs: now })
}

/// This is the one query shape an anonymous stranger controls end to
/// end, so every field gets checked before it reaches arithmetic or a
/// filter document: an unvalidated `Area` can drive `bounding_box`/
/// `areas_intersect` into overflow, an unbounded category list turns
/// into an unbounded `$and`, and unbounded text turns into an unbounded
/// bound-parameter list.
fn validate_search_query(query: &SearchQuery) -> Result<(), Response> {
    if let Some(q_area) = &query.area
        && let Err(e) = browse::validate_area(q_area)
    {
        return Err(Response::invalid_params(e.to_string()));
    }
    if query.categories.len() > MAX_CATEGORIES {
        return Err(Response::invalid_params(format!(
            "more than {MAX_CATEGORIES} categories in a query"
        )));
    }
    if let Some(text) = &query.text
        && text.len() > MAX_QUERY_TEXT_LEN
    {
        return Err(Response::invalid_params(format!(
            "query text is longer than {MAX_QUERY_TEXT_LEN} bytes"
        )));
    }
    Ok(())
}

pub(in crate::app) fn listed_clauses(now: u64) -> Vec<Value> {
    vec![
        json!({ "status": "active" }),
        json!({ "listed_from_secs": { "$lte": now } }),
        json!({ "listed_until_secs": { "$gt": now } }),
    ]
}

pub(in crate::app) fn area_and_text_clauses(area: Option<&Area>, text: Option<&str>) -> Vec<Value> {
    let mut clauses = Vec::new();
    if let Some(text) = text
        && !text.trim().is_empty()
    {
        clauses.push(json!({ "text": { "$search": text } }));
    }
    let geometric_query = matches!(area, Some(Area::Bbox { .. }) | Some(Area::Circle { .. }));
    if let Some(q_area) = area
        && geometric_query
        && let Some(bbox) = area::bounding_box(q_area)
    {
        clauses.push(json!({ "min_lat_e6": { "$lte": bbox.max_lat_e6 } }));
        clauses.push(json!({ "max_lat_e6": { "$gte": bbox.min_lat_e6 } }));
        clauses.push(json!({ "min_lon_e6": { "$lte": bbox.max_lon_e6 } }));
        clauses.push(json!({ "max_lon_e6": { "$gte": bbox.min_lon_e6 } }));
    }
    // A named-area query narrows the sieve by label, the way a geometric
    // one narrows it by bounding box -- so a directory with more matching
    // offerings than the candidate ceiling cannot truncate the wanted
    // label away in hash order.
    if let Some(Area::Named { label, .. }) = area {
        clauses.push(json!({ "area_label": area::normalize_label(label) }));
    }
    clauses
}

fn build_search_filter(
    query: &SearchQuery,
    taxonomy: &Taxonomy,
    now: u64,
) -> Result<Value, Response> {
    let mut and_clauses = listed_clauses(now);
    for cat in &query.categories {
        let normalized = normalize_category(cat);
        and_clauses.push(browse::category_clause_filter(taxonomy, &normalized));
    }
    // The index stores the enum's serde spelling (`past-counterparties`,
    // not `PastCounterparties`).
    if let Some(open_to) = &query.open_to {
        and_clauses.push(json!({ "open_to": serde_str(open_to) }));
    }
    if let Some(extension) = &query.extension {
        if !extension::is_extension_id(extension) {
            return Err(Response::invalid_params("extension is not an extension id"));
        }
        and_clauses.push(json!({ "extension": extension }));
    }
    and_clauses.extend(area_and_text_clauses(query.area.as_ref(), query.text.as_deref()));
    Ok(json!({ "$and": and_clauses }))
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

/// Refines candidates to exactly one row per offering and computes each
/// one's `AreaMatch`. A geometric query keeps only rows whose stored area
/// actually intersects; a named-area query keeps only matching labels; no
/// area at all keeps everything the filter already admitted. Among a
/// offering's several rows the more specific `AreaMatch` wins (see
/// `area_match_precedence`).
pub(in crate::app) fn refine_by_offering<R: IndexRow>(
    candidates: Vec<R>,
    query_area: Option<&Area>,
) -> BTreeMap<String, (R, AreaMatch)> {
    let mut by_offering: BTreeMap<String, (R, AreaMatch)> = BTreeMap::new();
    for row in candidates {
        // One index row holds one area; the shared rule reports the row's own
        // area index, which is what the hit carries.
        let one_area = row.area().map(slice::from_ref).unwrap_or_default();
        let effective = match browse::area_match(query_area, one_area) {
            Some(AreaMatch::Geometric { .. }) => {
                AreaMatch::Geometric { area_index: row.area_index() }
            }
            Some(other) => other,
            None => continue,
        };
        let entry = by_offering.entry(row.intent_id().to_string());
        match entry {
            Entry::Vacant(v) => {
                v.insert((row, effective));
            }
            Entry::Occupied(mut o) => {
                if area_match_precedence(&effective) < area_match_precedence(&o.get().1) {
                    o.insert((row, effective));
                }
            }
        }
    }
    by_offering
}

/// One `get` per distinct issuer among the candidates, never per row.
pub(in crate::app) async fn standing_by_issuer<'a, H: AppHost, R: IndexRow + 'a>(
    host: &H,
    rows: impl Iterator<Item = &'a (R, AreaMatch)>,
) -> Result<BTreeMap<String, MembershipEvidence>, String> {
    let issuers: BTreeSet<String> = rows.map(|(row, _)| row.issuer().to_string()).collect();
    let mut out = BTreeMap::new();
    for issuer in issuers {
        let evidence = standing::load(host, &issuer).await?;
        out.insert(issuer, evidence);
    }
    Ok(out)
}

/// Membership only, offering-scoped suspension included, scope not
/// judged (the index row carries no payload to judge it against). This
/// is the guest-side second guard: the host filter has already removed
/// rows outside their listed window, so this re-checks the returned hits
/// against the signed evidence the hit will carry, and the stored window
/// can never admit a hit the evidence does not support.
pub(in crate::app) fn listed<R: IndexRow>(
    standing: &BTreeMap<String, MembershipEvidence>,
    row: &R,
    issuer: Option<&str>,
    now: u64,
) -> bool {
    let Some(ev) = standing.get(row.issuer()) else { return false };
    matches!(
        membership::evaluate(
            ev,
            &CheckInput {
                pinned_issuer: issuer,
                member_did: row.issuer(),
                offering: Some(IntentRef {
                    intent_id: row.intent_id(),
                    categories: None,
                    areas: None
                }),
                now_secs: now,
                evidence_as_of_secs: now,
            },
        ),
        MembershipVerdict::Valid { .. }
    )
}

/// Recomputes the listed window on every index row of `member_did`'s
/// offerings. Rows are rewritten with `put` (same key), never deleted, so
/// a crash half-way leaves some rows with an old window and a later
/// rebuild fixes them.
pub(in crate::app) async fn rewrite_listed_windows<H: AppHost>(
    host: &H,
    member_did: &str,
    evidence: &MembershipEvidence,
    now: u64,
) -> Result<(), String> {
    let Some(issuer) = issuer_did(host).await else { return Ok(()) };
    ensure_search_index(host).await?;
    let filter = json!({ "issuer": member_did }).to_string();
    let rows: Vec<(String, BrowseIndexRow)> =
        paging::query_all_with_ids(host, SEARCH_INDEX, Some(filter)).await?;
    for (key, mut row) in rows {
        let (from, until) =
            membership::listed_window(evidence, &issuer, member_did, &row.intent_id, now);
        if row.listed_from_secs != from || row.listed_until_secs != until {
            row.listed_from_secs = from;
            row.listed_until_secs = until;
            put_json(host, SEARCH_INDEX, &key, &row).await?;
        }
    }
    Ok(())
}

/// Attaches each hit's stored envelope, keyed by `record_id` -- a direct
/// get, not the full-collection scan `load_publication_for_intent` does
/// for the (rare, owner-only) withdrawal/republish path. A row this node
/// cannot itself parse (e.g. an older schema left over from before a
/// field was added) drops that one hit rather than failing the whole
/// anonymous-reachable search.
async fn hits_with_envelopes<H: AppHost>(
    host: &H,
    hits: Vec<(SearchIndexRow, AreaMatch)>,
    standing: &BTreeMap<String, MembershipEvidence>,
) -> Vec<SearchHit> {
    let mut out = Vec::with_capacity(hits.len());
    for (row, area_match) in hits {
        let envelope = match get_json::<H, PublicationRow>(host, PUBLICATIONS, &row.record_id).await
        {
            Ok(Some(p)) => p.envelope,
            Ok(None) | Err(_) => continue,
        };
        let membership = standing.get(&row.issuer).cloned().unwrap_or_default();
        out.push(SearchHit {
            intent_id: row.intent_id,
            record_id: row.record_id,
            envelope,
            issued_at_secs: row.issued_at_secs,
            received_at_secs: row.received_at_secs,
            area_match,
            membership,
        });
    }
    out
}

pub(crate) async fn reindex<H: AppHost>(host: &H, _input: NoParams) -> Reply<ReindexOutput> {
    let standing_rebuilt = match standing::rebuild_all(host).await {
        Ok(n) => n,
        Err(e) => return Err(Response::internal_error(e)),
    };
    match rebuild_search_index(host).await {
        Ok(rebuilt) => Ok(ReindexOutput { rebuilt, standing: standing_rebuilt }),
        Err(e) => Err(Response::internal_error(e)),
    }
}

/// Drops and rebuilds `search_index` from `publications`. Shared by the
/// `directory.reindex` verb and `import()`: an imported bundle writes
/// `publications` directly and nothing else would ever populate the
/// projection from it, so `directory.search` would answer zero hits for
/// offerings that are demonstrably present until an owner happened to
/// notice and reindex by hand.
pub(in crate::app) async fn rebuild_search_index<H: AppHost>(host: &H) -> Result<u64, String> {
    ensure_search_index(host).await?;
    AppDataLayer::delete_many(host, SEARCH_INDEX.to_string(), json!({}).to_string())
        .await
        .map_err(|e| e.to_string())?;
    let rows: Vec<PublicationRow> = paging::query_all(host, PUBLICATIONS, None).await?;
    let mut rebuilt = 0u64;
    for row in rows {
        let verdict = intent::verify_envelope(&row.envelope, clock::now_secs());
        let Some(payload) = verdict.payload else { continue };
        let now = clock::now_secs();
        let listed_window = standing::listed_window_for(host, &row.issuer, &payload.intent_id, now)
            .await
            .unwrap_or((0, 0));
        for index_row in build_index_rows(
            &payload,
            &row.record_id,
            &row.issuer,
            row.issued_at_secs,
            row.received_at_secs,
            row.shop_name.as_deref(),
            listed_window,
        ) {
            let key = search_index_key(&index_row.intent_id, index_row.area_index);
            if put_json(host, SEARCH_INDEX, &key, &index_row).await.is_ok() {
                rebuilt += 1;
            }
        }
    }
    Ok(rebuilt)
}
