//! Candidate ordering and result shapes across fanned-out sources.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use syneroym_roym_core::{
    browse::{BrowseOutput, BrowseResult},
    intent::IntentTranslation,
    membership::{MembershipLabel, MembershipPair},
};

use crate::{LocalPart, trust::dedupe_pairs};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HitSource {
    pub source: String,
    pub record_id: String,
    pub received_at_secs: u64,
    pub membership: Option<MembershipLabel>,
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
    pub model: syneroym_roym_core::intent::PaymentModel,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount_minor: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefusedHit {
    pub intent_id: String,
    pub reason: String,
    pub sources: Vec<String>,
}

/// One unverified result from one source, waiting for its envelope check.
#[derive(Debug, Clone)]
pub(crate) struct SourceCandidate {
    pub source: String,
    pub result: BrowseResult,
    pub received_at_secs: u64,
}

/// Every source's result for one offering id, newest first.
#[derive(Debug, Clone)]
pub(crate) struct CandidateGroup {
    pub intent_id: String,
    pub occurrences: Vec<SourceCandidate>,
}

/// Removes duplicate offering ids inside one source, keeping the newest
/// version. Remote sources are sorted newest-first, as before; the local
/// part keeps its own order.
fn dedupe_source(
    source: &str,
    results: &[BrowseResult],
    received_at_secs: u64,
    local: bool,
) -> Vec<SourceCandidate> {
    let mut by_id: BTreeMap<String, BrowseResult> = BTreeMap::new();
    if local {
        let mut order: Vec<String> = Vec::new();
        for result in results {
            match by_id.get(&result.intent_id) {
                Some(existing) if existing.issued_at_secs >= result.issued_at_secs => {}
                _ => {
                    if !by_id.contains_key(&result.intent_id) {
                        order.push(result.intent_id.clone());
                    }
                    by_id.insert(result.intent_id.clone(), result.clone());
                }
            }
        }
        return order
            .into_iter()
            .filter_map(|id| by_id.remove(&id))
            .map(|result| SourceCandidate { source: source.to_string(), result, received_at_secs })
            .collect();
    }
    for result in results {
        match by_id.get(&result.intent_id) {
            Some(existing) if existing.issued_at_secs >= result.issued_at_secs => {}
            _ => {
                by_id.insert(result.intent_id.clone(), result.clone());
            }
        }
    }
    let mut rows: Vec<BrowseResult> = by_id.into_values().collect();
    rows.sort_by(|a, b| {
        b.issued_at_secs.cmp(&a.issued_at_secs).then(a.intent_id.cmp(&b.intent_id))
    });
    rows.into_iter()
        .map(|result| SourceCandidate { source: source.to_string(), result, received_at_secs })
        .collect()
}

/// Each source page's membership pairs, deduplicated in page order.
pub(crate) fn page_pairs_by_source(
    local: Option<&LocalPart>,
    remote_pages: &[(String, BrowseOutput)],
) -> BTreeMap<String, Vec<MembershipPair>> {
    let mut map = BTreeMap::new();
    if let Some(local) = local {
        map.insert(local.source.clone(), dedupe_pairs(&local.output.memberships));
    }
    for (source, output) in remote_pages {
        map.insert(source.clone(), dedupe_pairs(&output.memberships));
    }
    map
}

/// Builds the round-robin verification order: the local part first, then
/// remote sources in address order, one unseen offering id per source per
/// turn. Duplicate offering ids across sources become one group with every
/// source's occurrence listed.
pub(crate) fn build_order(
    local: Option<&LocalPart>,
    remote_pages: &[(String, BrowseOutput)],
) -> Vec<CandidateGroup> {
    let mut lists: Vec<(String, Vec<SourceCandidate>)> = Vec::new();
    if let Some(local) = local {
        let rows = dedupe_source(
            &local.source,
            &local.output.results,
            local.output.answered_at_secs,
            true,
        );
        lists.push((local.source.clone(), rows));
    }
    let mut sorted_pages: Vec<&(String, BrowseOutput)> = remote_pages.iter().collect();
    sorted_pages.sort_by(|a, b| a.0.cmp(&b.0));
    for (source, output) in sorted_pages {
        let rows = dedupe_source(source, &output.results, output.answered_at_secs, false);
        lists.push((source.clone(), rows));
    }

    let mut groups_by_id: BTreeMap<String, Vec<SourceCandidate>> = BTreeMap::new();
    for (_, rows) in &lists {
        for row in rows {
            groups_by_id.entry(row.result.intent_id.clone()).or_default().push(row.clone());
        }
    }

    let mut positions: Vec<usize> = vec![0; lists.len()];
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut order: Vec<String> = Vec::new();
    loop {
        let mut advanced = false;
        for (index, (_, rows)) in lists.iter().enumerate() {
            let position = &mut positions[index];
            while *position < rows.len() && seen.contains(&rows[*position].result.intent_id) {
                *position += 1;
            }
            if *position >= rows.len() {
                continue;
            }
            let id = rows[*position].result.intent_id.clone();
            *position += 1;
            advanced = true;
            if seen.insert(id.clone()) {
                order.push(id);
            }
        }
        if !advanced {
            break;
        }
    }

    order
        .into_iter()
        .filter_map(|intent_id| {
            groups_by_id.remove(&intent_id).map(|mut occurrences| {
                occurrences.sort_by(|a, b| {
                    b.result
                        .issued_at_secs
                        .cmp(&a.result.issued_at_secs)
                        .then(a.result.record_id.cmp(&b.result.record_id))
                        .then(a.source.cmp(&b.source))
                });
                CandidateGroup { intent_id, occurrences }
            })
        })
        .collect()
}
