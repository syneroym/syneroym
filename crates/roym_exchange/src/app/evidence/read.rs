//! `exchange.evidence`: what is shown to anyone about one subject, newest
//! first. It has two lists: the evidence records, and the published opinions.

use std::collections::HashMap;

use serde::Serialize;
use serde_json::json;
use syneroym_app_host::{
    AppDataLayer, AppHost,
    types::data_layer::{QueryOptions, SqlValue},
};
use syneroym_roym_core::{
    browse::{FRAME_BYTES, MAX_ANSWER_BYTES},
    clock,
    envelope::Response,
    exchange::{FRIEND_PART_BYTES, OWN_PAGE_FORWARD_BYTES},
    method::{
        Reply,
        exchange::{
            self, ExchangeSettings,
            reputation::{
                AttachedItem, DEFAULT_EVIDENCE_PAGE, EvidenceInput, EvidenceItem, EvidenceOutput,
                EvidenceTotals, MAX_EVIDENCE_PAGE,
            },
        },
    },
};

use super::{
    super::{forwarding, status_cache},
    forward, opinion_page,
    pairs::{AuthorPairs, Memberships},
    refused_because, removed_at,
    rows::{self, EvidenceRow, ROWS},
    settings, store,
};

mod part;

/// How large an answer may be, how much of it opinions may fill, and what
/// happens to an item that does not fit.
#[derive(Clone, Copy)]
pub(in crate::app) struct Shape {
    cap: usize,
    opinion_bytes: usize,
    over: TooLarge,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TooLarge {
    /// The first item of each list goes in whatever its size, so a reader can
    /// always go on with a cursor.
    FirstGoesIn,
    /// An item is made smaller, and skipped when that is not enough. Nothing is
    /// larger than the cap.
    ShrinkOrSkip,
}

impl Shape {
    /// A whole answer for one reader.
    pub(in crate::app) const FULL: Self = Self::pages(MAX_ANSWER_BYTES);
    /// The own page of an answer that also holds friend parts.
    pub(in crate::app) const BEFORE_FRIENDS: Self = Self::pages(OWN_PAGE_FORWARD_BYTES);
    /// The part that a friend exchange gives.
    pub(in crate::app) const FRIEND_PART: Self = Self {
        cap: FRIEND_PART_BYTES,
        opinion_bytes: FRIEND_PART_BYTES / 2,
        over: TooLarge::ShrinkOrSkip,
    };

    const fn pages(cap: usize) -> Self {
        Self { cap, opinion_bytes: cap / 2, over: TooLarge::FirstGoesIn }
    }
}

pub(crate) async fn evidence<H: AppHost>(host: &H, input: EvidenceInput) -> Reply<EvidenceOutput> {
    evidence_at(host, input, clock::now_secs()).await
}

/// The answer as it is given at `now`.
pub(super) async fn evidence_at<H: AppHost>(
    host: &H,
    input: EvidenceInput,
    now: u64,
) -> Reply<EvidenceOutput> {
    let started_ms = clock::now_ms();
    check_input(&input)?;
    if forwarding::is_passed_on(input.hops, &input.visited) {
        return page(host, &input, now, Shape::FRIEND_PART).await;
    }
    // A cursor goes on in the own lists only.
    let hops = if has_cursor(&input) { 0 } else { input.hops.unwrap_or(0) };
    let Some(asking) = forwarding::asking(host, hops, input.budget_ms, &input.visited).await?
    else {
        return page(host, &input, now, Shape::FULL).await;
    };
    forward::with_friends(host, &asking, input, now, started_ms).await
}

fn has_cursor(input: &EvidenceInput) -> bool {
    input.cursor.is_some() || input.opinions_cursor.is_some()
}

fn check_input(input: &EvidenceInput) -> Result<(), Response> {
    if input.subject_did.is_empty() {
        return Err(refused_because("subject-required", "subject_did is required"));
    }
    exchange::check_visited(&input.visited)?;
    if has_cursor(input) && !input.visited.is_empty() {
        return Err(refused_because("cursor-not-allowed", "an exchange passes no cursor on"));
    }
    Ok(())
}

/// The answer of this exchange's own records and opinions, in the given shape.
pub(super) async fn page<H: AppHost>(
    host: &H,
    input: &EvidenceInput,
    now: u64,
    shape: Shape,
) -> Reply<EvidenceOutput> {
    let settings = settings(host).await?;
    rows::ensure(host).await.map_err(Response::internal_error)?;
    let limit = input.limit.unwrap_or(DEFAULT_EVIDENCE_PAGE).clamp(1, MAX_EVIDENCE_PAGE);
    let output = EvidenceOutput {
        totals: totals(host, &input.subject_did).await?,
        opinion_totals: opinion_page::totals(host, &input.subject_did, now).await?,
        ..EvidenceOutput::default()
    };
    let views =
        status_cache::load_views(host, &settings, now).await.map_err(Response::internal_error)?;
    let mut answer = Answer::new(host, &settings, &views, now, output, shape)?;
    if shape.over == TooLarge::ShrinkOrSkip {
        answer.fill_part(input, limit).await?;
        return Ok(answer.output);
    }
    // With no cursor both lists start. With one, only its list goes on.
    let both = input.cursor.is_none() && input.opinions_cursor.is_none();
    if both || input.opinions_cursor.is_some() {
        answer.add_opinions(input, limit).await?;
    }
    if both || input.cursor.is_some() {
        answer.add_evidence(input, limit).await?;
    }
    Ok(answer.output)
}

/// An answer as it fills: its size, and the pairs it holds.
struct Answer<'a, H> {
    host: &'a H,
    memberships: Memberships<'a, H>,
    now: u64,
    size: usize,
    output: EvidenceOutput,
    shape: Shape,
}

impl<'a, H: AppHost> Answer<'a, H> {
    fn new(
        host: &'a H,
        settings: &'a ExchangeSettings,
        views: &'a [status_cache::AuthorityView<'a>],
        now: u64,
        output: EvidenceOutput,
        shape: Shape,
    ) -> Result<Self, Response> {
        let size = FRAME_BYTES + json_len(&output)?;
        let memberships = Memberships::new(host, settings, views, now);
        Ok(Self { host, memberships, now, size, output, shape })
    }

    /// Adds whole opinions while they stay under their share of the answer. The
    /// first one always goes in, so a reader can always go on.
    async fn add_opinions(&mut self, input: &EvidenceInput, limit: u32) -> Result<(), Response> {
        let cursor = input.opinions_cursor.clone();
        let (rows, next_cursor) =
            opinion_page::rows(self.host, &input.subject_did, self.now, limit, cursor).await?;
        let mut used = 0;
        let mut last = None;
        for (row_id, row) in rows {
            let Some(item) = opinion_page::item(self.host, &row, self.now).await? else {
                continue;
            };
            let pairs = self.memberships.of(&row.publisher_did).await?;
            let more = json_len(&item)? + json_len(&pairs.pairs)?;
            if used + more > self.shape.opinion_bytes && !self.output.opinions.is_empty() {
                // A cursor of the data layer is the id of the last row it gave.
                self.output.next_opinions_cursor = last;
                self.size += used;
                return Ok(());
            }
            used += more;
            self.output.opinions.push(item);
            self.add_pairs(&row.publisher_did, pairs);
            last = Some(row_id);
        }
        self.size += used;
        self.output.next_opinions_cursor = next_cursor;
        Ok(())
    }

    /// Adds whole records while the answer stays under its size limit. The
    /// first one always goes in.
    async fn add_evidence(&mut self, input: &EvidenceInput, limit: u32) -> Result<(), Response> {
        let (rows, next_cursor) = page_rows(self.host, input, limit).await?;
        let mut last = None;
        for (row_id, row) in rows {
            let Some(item) = item(self.host, &row).await? else { continue };
            let pairs = self.memberships.of(&row.publisher_did).await?;
            let more = json_len(&item)? + json_len(&pairs.pairs)?;
            if self.size + more > self.shape.cap && !self.output.records.is_empty() {
                self.output.next_cursor = last;
                return Ok(());
            }
            self.size += more;
            self.output.records.push(item);
            self.add_pairs(&row.publisher_did, pairs);
            last = Some(row_id);
        }
        self.output.next_cursor = next_cursor;
        Ok(())
    }

    fn add_pairs(&mut self, did: &str, pairs: AuthorPairs) {
        self.memberships.given(did);
        self.output.memberships.extend(pairs.pairs);
        self.output.memberships_left_out.extend(pairs.left_out);
    }
}

type Rows = Vec<(String, EvidenceRow)>;

/// The rows of one page. The id of a row starts with its inverted first
/// receive time, so the order of the ids is newest first.
async fn page_rows<H: AppHost>(
    host: &H,
    input: &EvidenceInput,
    limit: u32,
) -> Result<(Rows, Option<String>), Response> {
    let options = QueryOptions {
        filter: Some(json!({ "subject_did": input.subject_did }).to_string()),
        limit: Some(limit),
        cursor: input.cursor.clone(),
    };
    let page = AppDataLayer::query(host, ROWS.to_string(), options)
        .await
        .map_err(|e| Response::internal_error(e.to_string()))?;
    let mut rows = Vec::with_capacity(page.records.len());
    for record in page.records {
        let row = serde_json::from_slice(&record.payload)
            .map_err(|e| Response::internal_error(e.to_string()))?;
        rows.push((record.id, row));
    }
    Ok((rows, page.next_cursor))
}

/// Counts in the database. A record the owner removed counts in nothing.
async fn totals<H: AppHost>(host: &H, subject_did: &str) -> Result<EvidenceTotals, Response> {
    let pipeline = json!({
        "$match": { "subject_did": subject_did, "removed": 0 },
        "$group": {
            "_id": null,
            "records": { "$sum": 1 },
            "withdrawn": { "$sum": "withdrawn" },
            "with_not_received": { "$sum": "with_not_received" },
        },
    });
    let answer = AppDataLayer::aggregate(host, ROWS.to_string(), pipeline.to_string())
        .await
        .map_err(|e| Response::internal_error(e.to_string()))?;
    let counts: HashMap<&str, u64> = answer
        .columns
        .iter()
        .map(String::as_str)
        .zip(answer.rows.first().into_iter().flatten())
        .map(|(name, value)| match value {
            SqlValue::Integer(n) => (name, u64::try_from(*n).unwrap_or(0)),
            _ => (name, 0),
        })
        .collect();
    let count = |name: &str| counts.get(name).copied().unwrap_or(0);
    Ok(EvidenceTotals {
        records: count("records"),
        withdrawn: count("withdrawn"),
        with_not_received: count("with_not_received"),
    })
}

fn json_len<T: Serialize>(value: &T) -> Result<usize, Response> {
    serde_json::to_vec(value)
        .map(|bytes| bytes.len())
        .map_err(|e| Response::internal_error(e.to_string()))
}

/// One record with what was added to it. A signer the owner removed keeps its
/// place and loses its text. A row whose text is gone is being removed, and is
/// not shown.
async fn item<H: AppHost>(host: &H, row: &EvidenceRow) -> Result<Option<EvidenceItem>, Response> {
    let removed = removed_at(host, &row.publisher_did).await?;
    let envelope = shown_text(host, &row.record_id, removed).await?;
    if envelope.is_none() && removed.is_none() {
        return Ok(None);
    }
    let response = match &row.response_record_id {
        Some(record_id) => {
            let by = removed_at(host, &row.subject_did).await?;
            let written = (row.response_received_at_secs, row.response_for_record_id.as_ref());
            attached(host, record_id, written, by).await?
        }
        None => None,
    };
    let withdrawal = match &row.withdrawal_record_id {
        Some(record_id) => {
            let written = (row.withdrawal_received_at_secs, row.withdrawal_for_record_id.as_ref());
            attached(host, record_id, written, removed).await?
        }
        None => None,
    };
    Ok(Some(EvidenceItem {
        record_id: row.record_id.clone(),
        publisher_did: row.publisher_did.clone(),
        envelope,
        received_at_secs: row.received_at_secs,
        first_received_at_secs: row.first_received_at_secs,
        not_received_changed_at_secs: row.not_received_changed_at_secs,
        removed_at_secs: removed,
        response,
        withdrawal,
    }))
}

async fn shown_text<H: AppHost>(
    host: &H,
    record_id: &str,
    removed: Option<u64>,
) -> Result<Option<String>, Response> {
    if removed.is_some() {
        return Ok(None);
    }
    store::kept_text(host, record_id).await
}

async fn attached<H: AppHost>(
    host: &H,
    record_id: &str,
    (received_at_secs, for_record_id): (Option<u64>, Option<&String>),
    removed: Option<u64>,
) -> Result<Option<AttachedItem>, Response> {
    let envelope = shown_text(host, record_id, removed).await?;
    if envelope.is_none() && removed.is_none() {
        return Ok(None);
    }
    Ok(Some(AttachedItem {
        record_id: record_id.to_string(),
        envelope,
        received_at_secs: received_at_secs.unwrap_or_default(),
        for_record_id: for_record_id.cloned().unwrap_or_default(),
        removed_at_secs: removed,
    }))
}
