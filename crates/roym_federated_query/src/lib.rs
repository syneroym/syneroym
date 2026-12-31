#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]
//! Federated query library: fan-out, verification, and result merging across
//! sources.

mod forward;
mod gather;
mod merge;
mod trust;
mod verify;

#[cfg(test)]
mod tests;

pub use forward::{FriendAnswer, forward};
pub use gather::{FriendReply, Source, map_proxy_error};
pub use merge::{HitPrice, HitSource, MergedHit, MergedWantView, RefusedHit};
use serde::{Deserialize, Serialize};
use syneroym_app_host::AppProxy;
use syneroym_roym_core::{
    browse::{BROWSE_CALL_CAP_BYTES, BrowseOutput, BrowseQuery, SourceError},
    exchange::{MAX_SEARCH_RESULTS, MAX_SOURCES},
    method::exchange::{FriendRef, friends::PartOutcome},
    taxonomy,
};
use thiserror::Error;
pub use trust::{
    JudgedPair, JudgedPairRef, LabelOutcome, Labeler, MAX_TRUSTED_PAIRS_PER_MEMBER, TrustedIssuer,
};
pub use verify::HeldEvidence;
use verify::QueryCheck;

/// Errors returned by [`find`]: too many sources, or a cursor that a
/// merged page cannot continue.
#[derive(Debug, Error)]
pub enum FindError {
    #[error("too many sources: requested {count}, maximum is {MAX_SOURCES}")]
    TooManySources { count: usize },
    #[error("a find across sources does not support a cursor")]
    CursorNotSupported,
    #[error("the base taxonomy did not load")]
    TaxonomyUnavailable,
}

/// An already-built local part of a search: the local source's name and
/// its browse page.
#[derive(Debug, Clone, PartialEq)]
pub struct LocalPart {
    pub source: String,
    pub output: BrowseOutput,
}

/// Per-source query outcome and hit verification counts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceReport {
    pub source: String,
    pub verified: u32,
    pub refused: u32,
    pub truncated: bool,
    pub error: Option<SourceError>,
    /// One report for each friend the exchange asked.
    #[serde(default)]
    pub parts: Vec<PartReport>,
    /// The exchange's friends, so the person can search one directly.
    #[serde(default)]
    pub friends: Vec<FriendRef>,
}

/// How the friend part of one exchange's answer went.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PartReport {
    pub source: String,
    pub outcome: PartOutcome,
    pub verified: u32,
    pub refused: u32,
    /// Copies of this friend were left unchecked, so there is more there.
    pub truncated: bool,
    pub next_cursor: Option<String>,
}

/// Merged search results, refusal list, and per-source outcome reports.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Page {
    pub outcomes: Vec<SourceReport>,
    pub hits: Vec<MergedHit>,
    pub hits_truncated: bool,
    pub refused: Vec<RefusedHit>,
    pub refused_truncated: bool,
}

/// Find output including the merged page, envelopes for records on the page
/// (`page_envelopes`), and `evidence` to remember.
#[derive(Debug, Clone, PartialEq)]
pub struct Gathered {
    pub page: Page,
    pub page_envelopes: Vec<(String, String)>,
    pub evidence: Vec<HeldEvidence>,
}

/// Run federated search fan-out across sources, each of which may take `hops`
/// more steps to its friends, verifying envelopes,
/// evaluating membership, and merging results into a page.
pub async fn find<P: AppProxy>(
    proxy: &P,
    local: Option<LocalPart>,
    remote: &[Source],
    query: &BrowseQuery,
    hops: u8,
    trusted: &[TrustedIssuer],
    now_secs: u64,
) -> Result<Gathered, FindError> {
    if remote.len() > MAX_SOURCES {
        return Err(FindError::TooManySources { count: remote.len() });
    }
    if query.page.cursor.is_some() {
        return Err(FindError::CursorNotSupported);
    }
    if local.is_none() && remote.is_empty() {
        return Ok(empty_gathered());
    }

    let mut bounded = query.clone();
    if let Some(size) = bounded.page.size {
        bounded.page.size = Some(size.min(MAX_SEARCH_RESULTS));
    }
    let taxonomy = taxonomy::base().ok_or(FindError::TaxonomyUnavailable)?;
    let query_check = QueryCheck { query: &bounded, taxonomy };
    let requests = gather::build_requests(remote, &bounded, hops);
    let outcomes = gather::execute_and_parse(proxy, remote, requests, BROWSE_CALL_CAP_BYTES).await;
    Ok(verify::verify_outcomes(local.as_ref(), outcomes, trusted, query_check, now_secs))
}

fn empty_gathered() -> Gathered {
    Gathered {
        page: Page {
            outcomes: Vec::new(),
            hits: Vec::new(),
            hits_truncated: false,
            refused: Vec::new(),
            refused_truncated: false,
        },
        page_envelopes: Vec::new(),
        evidence: Vec::new(),
    }
}
