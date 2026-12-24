//! Candidate ordering and result shapes across fanned-out sources.

use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet},
};

use serde::{Deserialize, Serialize};
use syneroym_roym_core::{
    area::Area,
    browse::{AreaMatch, BrowseOutput, BrowseResult},
    deal::LocalText,
    intent::{Budget, GiveEntry, IntentKind, IntentTranslation, PaymentModel},
    membership::MembershipLabel,
    transaction::TimeWindow,
};

use crate::LocalPart;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HitSource {
    pub source: String,
    /// The exchange that answered, when `source` is one of its friends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via: Option<String>,
    pub record_id: String,
    pub received_at_secs: u64,
    pub membership: Option<MembershipLabel>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MergedWantView {
    pub description: LocalText,
    pub area: Area,
    pub window: TimeWindow,
    pub closes_at_secs: u64,
    pub gives: Vec<GiveEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget: Option<Budget>,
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
    pub kind: IntentKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub want: Option<MergedWantView>,
    pub verified: bool,
    pub revocation_status: String,
    pub age_secs: u64,
    pub sources: Vec<HitSource>,
    pub versions_differ: bool,
    pub lang: String,
    pub translations: Vec<IntentTranslation>,
    /// Whether "Agree as listed" can succeed for this offering without a
    /// slot. An exchange computes it; a searcher only shows the action then.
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
    /// The area match computed from the verified payload and the query.
    #[serde(default = "default_area_match")]
    pub area_match: AreaMatch,
    /// Metres from the query area's centre to the nearest stated area's
    /// centre; geometric queries only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distance_m: Option<u64>,
}

fn default_area_match() -> AreaMatch {
    AreaMatch::NotQueried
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

/// One unverified result from one answer, waiting for its envelope check.
#[derive(Debug, Clone)]
pub(crate) struct SourceCandidate {
    /// The exchange that answered.
    pub source: String,
    /// The exchanges that hold this copy: the answering one, its friends, or
    /// both. Never empty.
    pub names: Vec<String>,
    pub result: BrowseResult,
    pub received_at_secs: u64,
}

impl SourceCandidate {
    /// The exchange this copy came from first.
    pub fn origin(&self) -> &str {
        self.names.first().map_or(self.source.as_str(), String::as_str)
    }

    /// Whether the person did not choose the exchange this copy came from.
    pub fn is_friend_copy(&self) -> bool {
        self.origin() != self.source
    }
}

/// Every copy of one offering id, in the order they are tried.
#[derive(Debug, Clone)]
pub(crate) struct CandidateGroup {
    pub intent_id: String,
    pub occurrences: Vec<SourceCandidate>,
}

/// Removes duplicate offering ids among the results of one answer that came
/// from the same exchange, keeping the newest claimed version where the id
/// first appeared. A friend's copy never pushes out the exchange's own one.
/// The answer keeps its own order.
fn dedupe_source(
    source: &str,
    results: &[BrowseResult],
    received_at_secs: u64,
) -> Vec<SourceCandidate> {
    let mut by_key: BTreeMap<(String, String), SourceCandidate> = BTreeMap::new();
    let mut order: Vec<(String, String)> = Vec::new();
    for result in results {
        let names = if result.sources.is_empty() {
            vec![source.to_string()]
        } else {
            result.sources.clone()
        };
        let candidate = SourceCandidate {
            source: source.to_string(),
            names,
            result: result.clone(),
            received_at_secs,
        };
        let key = (candidate.origin().to_string(), result.intent_id.clone());
        match by_key.get(&key) {
            Some(existing) if existing.result.issued_at_secs >= result.issued_at_secs => {}
            _ => {
                if !by_key.contains_key(&key) {
                    order.push(key.clone());
                }
                by_key.insert(key, candidate);
            }
        }
    }
    order.into_iter().filter_map(|key| by_key.remove(&key)).collect()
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
        let rows =
            dedupe_source(&local.source, &local.output.results, local.output.answered_at_secs);
        lists.push((local.source.clone(), rows));
    }
    let mut sorted_pages: Vec<&(String, BrowseOutput)> = remote_pages.iter().collect();
    sorted_pages.sort_by(|a, b| a.0.cmp(&b.0));
    for (source, output) in sorted_pages {
        let rows = dedupe_source(source, &output.results, output.answered_at_secs);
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
                // Newest claimed time, then a copy the person's own
                // exchange gave, then the order the copies came in. A friend
                // can change the text of a real envelope so that it still
                // verifies; this way the other copy is the one kept.
                occurrences.sort_by_key(|copy| {
                    (Reverse(copy.result.issued_at_secs), copy.is_friend_copy())
                });
                CandidateGroup { intent_id, occurrences }
            })
        })
        .collect()
}
