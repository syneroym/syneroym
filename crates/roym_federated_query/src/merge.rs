//! Result merging and deduplication across fanned-out sources.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use syneroym_roym_core::{
    area::Area,
    directory::{MAX_HITS_PER_SOURCE, MAX_REFUSED_RESULTS, MAX_SEARCH_RESULTS},
    intent::{IntentTranslation, PaymentModel},
    membership::{self, CheckInput, IntentRef, MembershipEvidence, MembershipVerdict},
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HitSource {
    pub directory: String,
    pub record_id: String,
    pub received_at_secs: u64,
    pub membership: Option<MembershipVerdict>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MergedHit {
    pub intent_id: String,
    pub record_id: String,
    pub issuer: String,
    pub title: String,
    pub summary: String,
    pub categories: Vec<String>,
    pub conversation_address: String,
    pub status: String,
    pub verified: bool,
    pub revocation_status: String,
    pub age_secs: u64,
    pub sources: Vec<HitSource>,
    pub versions_differ: bool,
    pub lang: String,
    pub translations: Vec<IntentTranslation>,
    /// Whether "Agree as listed" can succeed for this offering without a
    /// slot. A directory computes it; a searcher only shows the action then.
    #[serde(default)]
    pub can_agree_as_listed: bool,
    /// The shop address the signed offering carries, so a client can read the
    /// offering's picture from its owner's node. A stranger chooses this
    /// value, so the client contacts that node only when the person asks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shop_address: Option<String>,
    /// The first image's thumbnail hash, verified with the offering.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumb_hash: Option<String>,
    /// The signed price, read from the verified payload.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price: Option<HitPrice>,
    /// The product's unit code, read from the verified payload.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
}

/// The part of a signed price a hit card shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HitPrice {
    pub currency: String,
    pub model: PaymentModel,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount_minor: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefusedHit {
    pub intent_id: String,
    pub reason: String,
    pub sources: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Row {
    pub intent_id: String,
    pub record_id: String,
    pub source: String,
    pub issuer: String,
    pub title: String,
    pub summary: String,
    pub categories: Vec<String>,
    pub conversation_address: String,
    pub status: String,
    pub reason: Option<String>,
    pub revocation_status: String,
    pub issued_at_secs: u64,
    pub received_at_secs: u64,
    pub raw_evidence: Option<MembershipEvidence>,
    pub pinned_issuer: Option<String>,
    pub areas: Vec<Area>,
    pub lang: String,
    pub translations: Vec<IntentTranslation>,
    pub can_agree_as_listed: bool,
    pub shop_address: Option<String>,
    pub thumb_hash: Option<String>,
    pub price: Option<HitPrice>,
    pub unit: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MergedRows {
    pub hits: Vec<MergedHit>,
    pub hits_truncated: bool,
    pub refused: Vec<RefusedHit>,
    pub refused_truncated: bool,
}

/// Merges verified and refused result rows across sources into a single page.
pub fn merge_rows(verified: Vec<Row>, refused: Vec<Row>, now_secs: u64) -> MergedRows {
    let by_source = dedupe_and_cap_verified(verified);
    let (order, seen, merge_truncated) = round_robin_merge(&by_source, MAX_SEARCH_RESULTS);
    let candidates = candidates_by_offering(&by_source, &seen);
    let hits = build_hits(order, candidates, now_secs);

    let refused_by_source = group_and_sort_refused(refused);
    let (refused_order, refused_seen, refused_truncated) =
        round_robin_merge(&refused_by_source, MAX_REFUSED_RESULTS);
    let refused_candidates = candidates_by_offering(&refused_by_source, &refused_seen);
    let refused = build_refused(refused_order, refused_candidates);

    MergedRows { hits, hits_truncated: merge_truncated, refused, refused_truncated }
}

/// Per source, first: dedupe by `intent_id`, keeping the newer row.
/// A source is untrusted by construction and its response is
/// arbitrary JSON, so nothing stops it returning two genuinely-signed
/// versions of one offering in a single answer; an honest directory's
/// own `search()` collapsing to one hit per offering narrows this but
/// does not close it. Then sort by (issued_at desc, intent_id asc) and take
/// at most `MAX_HITS_PER_SOURCE`.
fn dedupe_and_cap_verified(verified_rows: Vec<Row>) -> BTreeMap<String, Vec<Row>> {
    let mut by_source: BTreeMap<String, BTreeMap<String, Row>> = BTreeMap::new();
    for row in verified_rows {
        let per_offering = by_source.entry(row.source.clone()).or_default();
        match per_offering.get(&row.intent_id) {
            Some(existing) if existing.issued_at_secs >= row.issued_at_secs => {}
            _ => {
                per_offering.insert(row.intent_id.clone(), row);
            }
        }
    }
    let mut by_source: BTreeMap<String, Vec<Row>> = by_source
        .into_iter()
        .map(|(source, per_offering)| (source, per_offering.into_values().collect()))
        .collect();
    for rows in by_source.values_mut() {
        rows.sort_by(|a, b| {
            b.issued_at_secs.cmp(&a.issued_at_secs).then(a.intent_id.cmp(&b.intent_id))
        });
        rows.truncate(MAX_HITS_PER_SOURCE as usize);
    }
    by_source
}

/// Refused evidence: grouped by source, sorted by a key no single
/// source fully controls (`intent_id` then `record_id`). A per-source
/// sort key alone -- an earlier version used the row's own `intent_id`,
/// which a forger fully controls -- buys no resistance: a hostile source
/// whose forged `intent_id` (or whose DID) happens to sort first would
/// otherwise fill every slot before a second, honest source's evidence
/// is ever reached. `round_robin_merge` is what actually bounds one
/// source's share.
fn group_and_sort_refused(refused_rows: Vec<Row>) -> BTreeMap<String, Vec<Row>> {
    let mut refused_by_source: BTreeMap<String, Vec<Row>> = BTreeMap::new();
    for row in refused_rows {
        refused_by_source.entry(row.source.clone()).or_default().push(row);
    }
    for rows in refused_by_source.values_mut() {
        rows.sort_by(|a, b| a.intent_id.cmp(&b.intent_id).then(a.record_id.cmp(&b.record_id)));
    }
    refused_by_source
}

/// Round-robin across sources, visited in DID order, to decide *which*
/// offerings make the merged page (or the refused-evidence page) and to
/// enforce the per-source share and the total cap `cap`. The returned
/// order is the merged page order the round-robin produces -- recency
/// within a source, interleaved across sources; the returned set is only
/// the membership check. Iterating that set instead of the order (it is
/// a `BTreeSet`) would re-sort the page by `intent_id`, a content hash a
/// forger picks, discarding the round-robin entirely. The value each
/// selected offering carries is still computed afterward, in one pass
/// over every source's row for it (`candidates_by_offering`), so which
/// source's turn selected it first cannot change the result. Shared by
/// the verified merge and the refused-evidence merge, which round-robin
/// identically over differently-ordered, differently-capped input.
fn round_robin_merge(
    by_source: &BTreeMap<String, Vec<Row>>,
    cap: u32,
) -> (Vec<String>, BTreeSet<String>, bool) {
    let mut positions: BTreeMap<String, usize> =
        by_source.keys().map(|k| (k.clone(), 0usize)).collect();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut order: Vec<String> = Vec::new();
    let mut truncated = false;
    'outer: loop {
        let mut advanced = false;
        for (source, rows) in by_source {
            let Some(pos) = positions.get_mut(source) else { continue };
            while *pos < rows.len() && seen.contains(&rows[*pos].intent_id) {
                *pos += 1;
            }
            if *pos >= rows.len() {
                continue;
            }
            let intent_id = rows[*pos].intent_id.clone();
            *pos += 1;
            advanced = true;
            if seen.len() as u32 >= cap {
                truncated = true;
                break 'outer;
            }
            seen.insert(intent_id.clone());
            order.push(intent_id);
        }
        if !advanced {
            break;
        }
    }
    (order, seen, truncated)
}

/// Every source's row for each selected offering -- at most one per
/// (source, intent_id) pair, by construction of the grouping that
/// produced `by_source` (`dedupe_and_cap_verified` or
/// `group_and_sort_refused`).
fn candidates_by_offering<'a>(
    by_source: &'a BTreeMap<String, Vec<Row>>,
    seen: &BTreeSet<String>,
) -> BTreeMap<String, Vec<&'a Row>> {
    let mut out: BTreeMap<String, Vec<&Row>> = BTreeMap::new();
    for rows in by_source.values() {
        for row in rows {
            if seen.contains(&row.intent_id) {
                out.entry(row.intent_id.clone()).or_default().push(row);
            }
        }
    }
    out
}

fn build_hits(
    order: Vec<String>,
    mut candidates_by_offering: BTreeMap<String, Vec<&Row>>,
    now: u64,
) -> Vec<MergedHit> {
    order
        .into_iter()
        .filter_map(|intent_id| {
            // Keep the row with the greatest `issued_at_secs`, ties by
            // `record_id` ascending; union every source that answered.
            let mut candidates = candidates_by_offering.remove(&intent_id)?;
            candidates.sort_by(|a, b| {
                b.issued_at_secs.cmp(&a.issued_at_secs).then(a.record_id.cmp(&b.record_id))
            });
            let winner = *candidates.first()?;
            let sources: Vec<HitSource> = candidates
                .iter()
                .map(|r| HitSource {
                    directory: r.source.clone(),
                    record_id: r.record_id.clone(),
                    received_at_secs: r.received_at_secs,
                    membership: membership_of(r, now),
                })
                .collect();
            let distinct_record_ids: BTreeSet<&str> =
                candidates.iter().map(|r| r.record_id.as_str()).collect();
            Some(MergedHit {
                intent_id: winner.intent_id.clone(),
                record_id: winner.record_id.clone(),
                issuer: winner.issuer.clone(),
                title: winner.title.clone(),
                summary: winner.summary.clone(),
                categories: winner.categories.clone(),
                conversation_address: winner.conversation_address.clone(),
                status: winner.status.clone(),
                verified: true,
                revocation_status: winner.revocation_status.clone(),
                age_secs: now.saturating_sub(winner.issued_at_secs),
                sources,
                versions_differ: distinct_record_ids.len() > 1,
                lang: winner.lang.clone(),
                translations: winner.translations.clone(),
                can_agree_as_listed: winner.can_agree_as_listed,
                shop_address: winner.shop_address.clone(),
                thumb_hash: winner.thumb_hash.clone(),
                price: winner.price.clone(),
                unit: winner.unit.clone(),
            })
        })
        .collect()
}

fn membership_of(row: &Row, now: u64) -> Option<MembershipVerdict> {
    let evidence = row.raw_evidence.as_ref()?;
    Some(membership::evaluate(
        evidence,
        &CheckInput {
            pinned_issuer: row.pinned_issuer.as_deref(),
            member_did: &row.issuer,
            offering: Some(IntentRef {
                intent_id: &row.intent_id,
                categories: Some(&row.categories),
                areas: Some(&row.areas),
            }),
            now_secs: now,
            evidence_as_of_secs: now,
        },
    ))
}

fn build_refused(
    refused_order: Vec<String>,
    mut refused_candidates: BTreeMap<String, Vec<&Row>>,
) -> Vec<RefusedHit> {
    refused_order
        .into_iter()
        .filter_map(|intent_id| {
            let rows = refused_candidates.remove(&intent_id)?;
            let sources: Vec<String> = rows.iter().map(|r| r.source.clone()).collect();
            Some(RefusedHit {
                intent_id,
                reason: rows.first().and_then(|r| r.reason.clone()).unwrap_or_default(),
                sources,
            })
        })
        .collect()
}
