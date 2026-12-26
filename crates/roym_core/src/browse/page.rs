//! Sorting, the cursor and the byte cut: one page builder both services
//! call, so a size cut and a byte cut move the cursor the same way.

use std::cmp::Ordering;

use serde::Serialize;

use crate::{
    area::Area,
    browse::{BrowseItem, BrowseOutput, BrowseQuery, BrowseResult, BrowseSort, Cursor, Verdict},
    membership::MembershipPair,
};

/// One offering that passed the query, with what the evaluator decided.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Matched {
    pub item: BrowseItem,
    pub areas: Vec<Area>,
    pub verdict: Verdict,
    /// The exchange's relevance key; `None` for a shop, which keeps the
    /// newest order.
    pub relevance: Option<i64>,
}

/// The ids of one page, in order, each with its cursor.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PageSelection {
    pub ids: Vec<String>,
    pub cursors: Vec<String>,
    /// The cursor for the next page when the whole selection is kept.
    pub next_cursor: Option<String>,
}

/// The answer is at most this much JSON, so it fits the Hub's route.
pub const MAX_ANSWER_BYTES: usize = 768 * 1024;
/// Room for the JSON-RPC frame around the answer.
pub const FRAME_BYTES: usize = 2_048;
/// JSON bytes added when `memberships` moves from empty (skipped) to one
/// entry: `,"memberships":[` (16) + `]` (1).
const FIRST_MEMBERSHIP_JSON_OVERHEAD: usize = 17;
/// JSON bytes added for each extra entry in `memberships`: `,` (1).
const EXTRA_MEMBERSHIP_JSON_OVERHEAD: usize = 1;

/// Sorts every match, starts after the cursor, and returns the page's ids.
pub fn page(query: &BrowseQuery, matched: &[Matched]) -> PageSelection {
    let mut sorted: Vec<&Matched> = matched.iter().collect();
    sorted.sort_by(|left, right| compare(left, right, query.sort));

    let start = query
        .page
        .cursor
        .as_deref()
        .and_then(Cursor::parse)
        .map(|cursor| {
            sorted
                .iter()
                .position(|matched| is_after(matched, &cursor, query.sort))
                .unwrap_or(sorted.len())
        })
        .unwrap_or(0);
    let size = query.page_size() as usize;
    let end = start.saturating_add(size).min(sorted.len());
    let ids = sorted[start..end].iter().map(|matched| matched.item.intent_id.clone()).collect();
    let cursors: Vec<String> =
        sorted[start..end].iter().map(|matched| cursor_of(matched, query.sort)).collect();
    let next_cursor = if end < sorted.len() { cursors.last().cloned() } else { None };
    PageSelection { ids, cursors, next_cursor }
}

/// Where the byte cut of one answer falls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageCap {
    /// The answer and its frame are at most this much JSON.
    pub bytes: usize,
    /// Whether the first result stays when it alone is over the cap. When it
    /// does not, a result too large for an empty page is skipped, and the
    /// cursor moves past it.
    pub keep_first: bool,
}

impl PageCap {
    pub const ANSWER: Self = Self { bytes: MAX_ANSWER_BYTES, keep_first: true };
}

/// One result with its own cursor, before the byte cut.
#[derive(Debug, Clone)]
pub struct PagedResult {
    pub result: BrowseResult,
    pub cursor: String,
}

/// Adds results until the next one would pass the cap. The cursor names the
/// last result that stayed, so nothing is skipped.
pub fn fill_page(
    output: BrowseOutput,
    results: Vec<PagedResult>,
    full_next_cursor: Option<String>,
) -> BrowseOutput {
    let items = results.into_iter().map(|paged| (paged, Vec::new())).collect();
    fill_exchange_page(output, items, full_next_cursor, PageCap::ANSWER)
}

/// Exchange variant of [`fill_page`]: inserts each kept result's membership
/// pairs once into `output.memberships`, counting new pairs against the byte
/// cap so dropped results never leave unused evidence behind.
pub fn fill_exchange_page(
    mut output: BrowseOutput,
    items: Vec<(PagedResult, Vec<MembershipPair>)>,
    full_next_cursor: Option<String>,
    page_cap: PageCap,
) -> BrowseOutput {
    let cap = page_cap.bytes.saturating_sub(FRAME_BYTES);
    let total = items.len();
    // Measure the part that does not change once, then add each result's own
    // size. Serializing the growing answer after every result is quadratic
    // and dominated the cost of a large shop page.
    let empty = serialized_len(&output);
    let mut used = empty;
    let mut next_cursor = full_next_cursor;
    let mut last_cursor: Option<String> = None;
    for (index, (paged, member_pairs)) in items.into_iter().enumerate() {
        let result_len = serialized_len(&paged.result);
        // The comma before every result but the first, and the array's own
        // brackets, are covered by the one byte of slack this adds.
        if !page_cap.keep_first {
            let alone = result_len + new_pairs(&[], member_pairs.clone()).1 + 1;
            if empty.saturating_add(alone) > cap {
                last_cursor = Some(paged.cursor);
                continue;
            }
        }
        let (pairs, pair_len) = new_pairs(&output.memberships, member_pairs);
        let add = result_len.saturating_add(pair_len).saturating_add(1);
        if used.saturating_add(add) > cap && (index > 0 || !page_cap.keep_first) {
            next_cursor = last_cursor;
            break;
        }
        output.results.push(paged.result);
        output.memberships.extend(pairs);
        used = used.saturating_add(add);
        last_cursor = Some(paged.cursor);
        if used > cap {
            // The largest first result always fits. Keep it, and let the
            // next page start after it when anything remains.
            next_cursor = if index + 1 < total { last_cursor.clone() } else { next_cursor };
        }
    }
    output.next_cursor = next_cursor;
    output
}

/// The pairs of `member_pairs` that `kept` does not hold yet, and the bytes
/// they add to the answer.
fn new_pairs(
    kept: &[MembershipPair],
    member_pairs: Vec<MembershipPair>,
) -> (Vec<MembershipPair>, usize) {
    let mut added: Vec<MembershipPair> = Vec::new();
    let mut added_len = 0usize;
    for pair in member_pairs {
        let seen = |other: &MembershipPair| {
            other.member_did == pair.member_did && other.issuer_did == pair.issuer_did
        };
        if kept.iter().any(seen) || added.iter().any(seen) {
            continue;
        }
        let overhead = if kept.is_empty() && added.is_empty() {
            FIRST_MEMBERSHIP_JSON_OVERHEAD
        } else {
            EXTRA_MEMBERSHIP_JSON_OVERHEAD
        };
        added_len = added_len.saturating_add(serialized_len(&pair)).saturating_add(overhead);
        added.push(pair);
    }
    (added, added_len)
}

pub fn serialized_len<T: Serialize>(value: &T) -> usize {
    serde_json::to_vec(value).map(|bytes| bytes.len()).unwrap_or(usize::MAX)
}

fn compare(left: &Matched, right: &Matched, sort: BrowseSort) -> Ordering {
    match sort {
        BrowseSort::Newest => newest_order(left, right),
        BrowseSort::Relevance => match (left.relevance, right.relevance) {
            (Some(left_key), Some(right_key)) => right_key
                .cmp(&left_key)
                .then_with(|| left.item.intent_id.cmp(&right.item.intent_id)),
            _ => newest_order(left, right),
        },
        BrowseSort::PriceAsc => price_order(left, right, false),
        BrowseSort::PriceDesc => price_order(left, right, true),
    }
}

fn newest_order(left: &Matched, right: &Matched) -> Ordering {
    right
        .item
        .issued_at_secs
        .cmp(&left.item.issued_at_secs)
        .then_with(|| left.item.intent_id.cmp(&right.item.intent_id))
}

fn price_order(left: &Matched, right: &Matched, descending: bool) -> Ordering {
    let left_amount = left.verdict_sort_amount();
    let right_amount = right.verdict_sort_amount();
    // An offering with no amount sorts after every priced offering.
    let missing = left_amount.is_none().cmp(&right_amount.is_none());
    if missing != Ordering::Equal {
        return missing;
    }
    let by_amount = match (left_amount, right_amount) {
        (Some(left), Some(right)) => left.cmp(&right),
        _ => Ordering::Equal,
    };
    let by_amount = if descending { by_amount.reverse() } else { by_amount };
    by_amount.then_with(|| left.item.intent_id.cmp(&right.item.intent_id))
}

impl Matched {
    fn verdict_sort_amount(&self) -> Option<i64> {
        match &self.verdict {
            Verdict::Match { sort_amount, .. } => *sort_amount,
            _ => None,
        }
    }
}

fn cursor_of(matched: &Matched, sort: BrowseSort) -> String {
    Cursor { sort, key: cursor_key(matched, sort), intent_id: matched.item.intent_id.clone() }
        .to_text()
}

fn cursor_key(matched: &Matched, sort: BrowseSort) -> i64 {
    match sort {
        BrowseSort::Newest => i64::try_from(matched.item.issued_at_secs).unwrap_or(i64::MAX),
        BrowseSort::Relevance => matched
            .relevance
            .unwrap_or_else(|| i64::try_from(matched.item.issued_at_secs).unwrap_or(i64::MAX)),
        BrowseSort::PriceAsc => matched.verdict_sort_amount().unwrap_or(i64::MAX),
        BrowseSort::PriceDesc => matched.verdict_sort_amount().unwrap_or(i64::MIN),
    }
}

fn is_after(matched: &Matched, cursor: &Cursor, sort: BrowseSort) -> bool {
    let key = cursor_key(matched, sort);
    match key.cmp(&cursor.key) {
        Ordering::Less => {
            matches!(sort, BrowseSort::Newest | BrowseSort::Relevance | BrowseSort::PriceDesc)
        }
        Ordering::Greater => {
            matches!(sort, BrowseSort::PriceAsc)
        }
        Ordering::Equal => matched.item.intent_id > cursor.intent_id,
    }
}
