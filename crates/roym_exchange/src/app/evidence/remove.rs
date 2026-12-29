//! `exchange.remove-signer`: the owner takes away everything that a signer
//! wrote here. The marker hides it at once; the texts are deleted in steps.

use std::collections::BTreeSet;

use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use syneroym_app_host::{AppDataLayer, AppHost, types::data_layer::QueryOptions};
use syneroym_roym_core::{
    clock,
    envelope::Response,
    method::{
        Reply,
        exchange::reputation::{MAX_REMOVED_SIGNERS, RemoveSignerInput, RemoveSignerOutput},
    },
    reputation::windows::{OPINION_CAP_SECS, OPINION_RESOLUTION_SECS, OpinionState},
};

use super::{
    now_ms,
    opinion_rows::OpinionRow,
    refused, refused_because,
    rows::{self, EvidenceRow, ListedRow, OPINIONS, REMOVED_SIGNERS, ROWS, RemovedSigner, TEXTS},
    settings, store, times,
};
use crate::app::{put_json, warning_log};

/// The most rows that one step clears.
pub(super) const ROWS_PER_STEP: u32 = 200;
/// The most time the call of the owner spends clearing. The drive does the
/// rest.
const CALL_BUDGET_MS: u64 = 2_000;

pub(crate) async fn remove_signer<H: AppHost>(
    host: &H,
    input: RemoveSignerInput,
) -> Reply<RemoveSignerOutput> {
    if input.signer_dids.len() > MAX_REMOVED_SIGNERS {
        return Err(refused("too-many-dids"));
    }
    if input.signer_dids.iter().any(String::is_empty) {
        return Err(refused_because("empty-did", "signer_dids holds an empty DID"));
    }
    settings(host).await?;
    rows::ensure(host).await.map_err(Response::internal_error)?;
    let now = clock::now_secs();
    let mut marked = 0;
    for did in input.signer_dids.iter().collect::<BTreeSet<_>>() {
        marked += u64::from(mark(host, did, now).await?);
    }
    let deadline_ms = now_ms().saturating_add(CALL_BUDGET_MS);
    let (cleared, more) = clear_pending(host, ROWS_PER_STEP, deadline_ms).await?;
    Ok(RemoveSignerOutput { marked, cleared, more })
}

/// Creates the marker. A signer keeps the time of the first call.
async fn mark<H: AppHost>(host: &H, did: &str, now: u64) -> Result<bool, Response> {
    let marker = RemovedSigner { removed_at_secs: now, pending: 1 };
    store::create(host, REMOVED_SIGNERS, did, &marker).await
}

/// Deletes the texts of removed signers, at most `budget` rows, and starts no
/// row after `deadline_ms`. Answers the number of rows cleared and whether any
/// are left.
pub(super) async fn clear_pending<H: AppHost>(
    host: &H,
    budget: u32,
    deadline_ms: u64,
) -> Result<(u64, bool), Response> {
    let (pending, mut more) =
        query::<H, RemovedSigner>(host, REMOVED_SIGNERS, &json!({ "pending": 1 }), 100).await?;
    let mut left = budget;
    for (did, marker) in pending {
        if left == 0 {
            more = true;
            break;
        }
        // Not done means that the rows or the time of this step ran out.
        if !clear_signer(host, &did, marker.removed_at_secs, &mut left, deadline_ms).await? {
            more = true;
            break;
        }
        let marker = RemovedSigner { pending: 0, ..marker };
        put_json(host, REMOVED_SIGNERS, &did, &marker).await.map_err(Response::internal_error)?;
    }
    Ok((u64::from(budget - left), more))
}

/// Clears what the signer published, then its responses on what others
/// published. `true` when none are left.
async fn clear_signer<H: AppHost>(
    host: &H,
    did: &str,
    removed_at_secs: u64,
    left: &mut u32,
    deadline_ms: u64,
) -> Result<bool, Response> {
    Ok(clear_evidence(host, did, left, deadline_ms).await?
        && clear_opinions(host, did, removed_at_secs, left, deadline_ms).await?
        && clear_responses(host, ROWS, did, left, deadline_ms).await?
        && clear_responses(host, OPINIONS, did, left, deadline_ms).await?)
}

async fn clear_evidence<H: AppHost>(
    host: &H,
    did: &str,
    left: &mut u32,
    deadline_ms: u64,
) -> Result<bool, Response> {
    let published = json!({ "publisher_did": did, "removed": 0 });
    let (found, more) = query::<H, EvidenceRow>(host, ROWS, &published, *left).await?;
    for (row_id, row) in found {
        if now_ms() >= deadline_ms {
            return Ok(false);
        }
        store::delete(host, TEXTS, &row.record_id).await?;
        if let Some(withdrawal) = &row.withdrawal_record_id {
            store::delete(host, TEXTS, withdrawal).await?;
        }
        store::patch(host, ROWS, &row_id, &json!({ "removed": 1 })).await?;
        *left -= 1;
    }
    Ok(!more && *left > 0)
}

async fn clear_opinions<H: AppHost>(
    host: &H,
    did: &str,
    removed_at_secs: u64,
    left: &mut u32,
    deadline_ms: u64,
) -> Result<bool, Response> {
    if *left == 0 {
        return Ok(false);
    }
    let published = json!({ "publisher_did": did, "removed": 0 });
    let (found, more) = query::<H, OpinionRow>(host, OPINIONS, &published, *left).await?;
    for (row_id, row) in found {
        if now_ms() >= deadline_ms {
            return Ok(false);
        }
        take_away(host, &row_id, &row, removed_at_secs).await?;
        *left -= 1;
    }
    Ok(!more && *left > 0)
}

/// Deletes the texts of one opinion. One that nobody could read when the owner
/// removed its author gets no publication time and no marker, and counts as
/// written, so the other party's opinion opens.
async fn take_away<H: AppHost>(
    host: &H,
    row_id: &str,
    row: &OpinionRow,
    removed_at_secs: u64,
) -> Result<(), Response> {
    let times = times::load(host, rows::deal_of_key(&row.key)).await?;
    let texts =
        [Some(&row.record_id), row.first_record_id.as_ref(), row.withdrawal_record_id.as_ref()];
    for record_id in texts.into_iter().flatten() {
        store::delete(host, TEXTS, record_id).await?;
    }
    let sealed = row.taken_sealed != 0
        || times.is_none_or(|times| times.state_at(removed_at_secs) == OpinionState::Sealed);
    let mut changes = json!({ "removed": 1 });
    if sealed {
        let cap = times.map_or_else(
            || row.first_received_at_secs.saturating_add(OPINION_CAP_SECS),
            |times| times.cap(),
        );
        changes["taken_sealed"] = json!(1);
        changes["publish_at_secs"] = Value::Null;
        changes["remove_after_secs"] = json!(cap.saturating_add(OPINION_RESOLUTION_SECS));
    }
    store::patch(host, OPINIONS, row_id, &changes).await
}

/// The signer's answers to what others published, in `collection`.
async fn clear_responses<H: AppHost>(
    host: &H,
    collection: &str,
    did: &str,
    left: &mut u32,
    deadline_ms: u64,
) -> Result<bool, Response> {
    if *left == 0 {
        return Ok(false);
    }
    let answered = json!({
        "subject_did": did,
        "response_received_at_secs": { "$gt": 0 },
        "response_removed": 0,
    });
    let (found, more) = query::<H, ListedRow>(host, collection, &answered, *left).await?;
    for (row_id, row) in found {
        if now_ms() >= deadline_ms {
            return Ok(false);
        }
        if let Some(response) = &row.response_record_id {
            store::delete(host, TEXTS, response).await?;
        }
        store::patch(host, collection, &row_id, &json!({ "response_removed": 1 })).await?;
        *left -= 1;
    }
    Ok(!more)
}

/// The rows that match, at most `limit`, and whether there are more.
pub(super) async fn query<H: AppHost, T: DeserializeOwned>(
    host: &H,
    collection: &str,
    filter: &serde_json::Value,
    limit: u32,
) -> Result<(Vec<(String, T)>, bool), Response> {
    let options =
        QueryOptions { filter: Some(filter.to_string()), limit: Some(limit), cursor: None };
    let page = AppDataLayer::query(host, collection.to_string(), options)
        .await
        .map_err(|e| Response::internal_error(e.to_string()))?;
    let mut rows = Vec::with_capacity(page.records.len());
    for record in page.records {
        match serde_json::from_slice(&record.payload) {
            Ok(row) => rows.push((record.id, row)),
            Err(e) => {
                warning_log::record(host, format!("unreadable row in {collection}: {e}")).await
            }
        }
    }
    Ok((rows, page.next_cursor.is_some()))
}
