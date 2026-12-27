//! `exchange.evidence`: the records about one subject, newest first.

use std::collections::{HashMap, HashSet};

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
    membership::MembershipPair,
    method::{
        Reply,
        exchange::{
            ExchangeSettings,
            reputation::{
                AttachedItem, DEFAULT_EVIDENCE_PAGE, EvidenceInput, EvidenceItem, EvidenceOutput,
                EvidenceTotals, MAX_EVIDENCE_PAGE,
            },
        },
    },
};

use super::{
    super::status_cache::{self, AuthorityView, CacheRowMap},
    refused_because, removed_at,
    rows::{self, EvidenceRow, ROWS},
    settings, store,
};

pub(crate) async fn evidence<H: AppHost>(host: &H, input: EvidenceInput) -> Reply<EvidenceOutput> {
    if input.subject_did.is_empty() {
        return Err(refused_because("subject-required", "subject_did is required"));
    }
    let settings = settings(host).await?;
    rows::ensure(host).await.map_err(Response::internal_error)?;
    let limit = input.limit.unwrap_or(DEFAULT_EVIDENCE_PAGE).clamp(1, MAX_EVIDENCE_PAGE);
    let (rows, next_cursor) = page_rows(host, &input, limit).await?;
    let output = EvidenceOutput {
        records: Vec::new(),
        totals: totals(host, &input.subject_did).await?,
        memberships: Vec::new(),
        next_cursor: None,
    };
    fill(host, &settings, output, rows, next_cursor).await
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

/// Adds whole records while the answer stays under its size limit. The first
/// one always goes in, so a reader can always go on.
async fn fill<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    mut output: EvidenceOutput,
    rows: Rows,
    next_cursor: Option<String>,
) -> Reply<EvidenceOutput> {
    let now = clock::now_secs();
    let views =
        status_cache::load_views(host, settings, now).await.map_err(Response::internal_error)?;
    let mut memberships = Memberships::new(host, settings, &views, now);
    let mut size = FRAME_BYTES + json_len(&output)?;
    let mut last = None;
    for (row_id, row) in rows {
        let Some(item) = item(host, &row).await? else { continue };
        let pairs = memberships.of(&row.publisher_did).await?;
        size += json_len(&item)? + json_len(&pairs)?;
        if size > MAX_ANSWER_BYTES && !output.records.is_empty() {
            // A cursor of the data layer is the id of the last row it gave.
            output.next_cursor = last;
            return Ok(output);
        }
        output.records.push(item);
        output.memberships.extend(pairs);
        last = Some(row_id);
    }
    output.next_cursor = next_cursor;
    Ok(output)
}

fn json_len<T: Serialize>(value: &T) -> Result<usize, Response> {
    serde_json::to_vec(value)
        .map(|bytes| bytes.len())
        .map_err(|e| Response::internal_error(e.to_string()))
}

/// The membership pairs of each publisher of a page, each read once.
struct Memberships<'a, H> {
    host: &'a H,
    settings: &'a ExchangeSettings,
    views: &'a [AuthorityView<'a>],
    now: u64,
    cache: CacheRowMap,
    done: HashSet<String>,
}

impl<'a, H: AppHost> Memberships<'a, H> {
    fn new(
        host: &'a H,
        settings: &'a ExchangeSettings,
        views: &'a [AuthorityView<'a>],
        now: u64,
    ) -> Self {
        Self { host, settings, views, now, cache: CacheRowMap::new(), done: HashSet::new() }
    }

    /// The pairs of a publisher the first time it is asked, then nothing.
    async fn of(&mut self, publisher: &str) -> Result<Vec<MembershipPair>, Response> {
        if !self.done.insert(publisher.to_string()) {
            return Ok(Vec::new());
        }
        let pairs = status_cache::valid_pairs_for(
            self.host,
            &self.settings.policy,
            self.views,
            publisher,
            self.now,
            &mut self.cache,
        )
        .await
        .map_err(Response::internal_error)?;
        Ok(pairs
            .into_iter()
            .map(|(authority, evidence)| MembershipPair {
                member_did: publisher.to_string(),
                issuer_did: authority.issuer_did,
                evidence,
            })
            .collect())
    }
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
