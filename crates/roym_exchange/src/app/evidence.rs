//! What a home exchange keeps about the deals of its members: evidence
//! records, the responses to them and their withdrawals. A party writes one
//! at the exchange that its deal names, and gets a signed receipt.

pub mod backup;
mod forward;
pub mod limits;
mod opinion_item;
mod opinion_page;
pub(in crate::app) mod opinion_rows;
pub mod opinion_state;
mod pairs;
pub mod publish;
pub mod publishers;
pub mod read;
pub mod receipts;
pub mod remove;
pub mod report_final;
pub mod respond;
pub mod retention;
pub(in crate::app) mod rows;
pub mod sets;
mod store;
#[cfg(test)]
mod tests;
pub(in crate::app) mod times;
pub mod withdraw;
pub mod write_opinion;

use rows::{REMOVED_SIGNERS, RemovedSigner};
use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    clock,
    envelope::Response,
    method::exchange::ExchangeSettings,
    reputation::{
        check::{self, OpenedEvidence},
        error::CheckError,
        windows::DealTimes,
    },
};

use self::{
    opinion_rows::OpinionRow,
    rows::{DealRecord, EvidenceRow, KeyRow, Kind, OPINIONS},
};
use super::{get_json, no_exchange, synorg};

/// A refusal of a write or a read, with the code in `data.code` too.
pub(in crate::app) fn refused(code: &str) -> Response {
    refused_because(code, code)
}

/// A refusal whose message says more than its code does.
fn refused_because(code: &str, why: impl Into<String>) -> Response {
    Response::invalid_params(why).with_data(json!({ "code": code }))
}

fn now_ms() -> u64 {
    clock::now_ms().max(0) as u64
}

pub(in crate::app) fn check_refusal(error: CheckError) -> Response {
    refused(error.code())
}

/// Only an exchange that declared its settings takes records.
async fn settings<H: AppHost>(host: &H) -> Result<ExchangeSettings, Response> {
    synorg::load_settings(host).await.map_err(Response::internal_error)?.ok_or_else(no_exchange)
}

/// When the owner removed the records of this signer, if they did.
async fn removed_at<H: AppHost>(host: &H, did: &str) -> Result<Option<u64>, Response> {
    let marker: Option<RemovedSigner> =
        get_json(host, REMOVED_SIGNERS, did).await.map_err(Response::internal_error)?;
    Ok(marker.map(|marker| marker.removed_at_secs))
}

/// A signer whose records the owner removed writes nothing more here.
async fn is_removed_signer<H: AppHost>(host: &H, did: &str) -> Result<bool, Response> {
    Ok(removed_at(host, did).await?.is_some())
}

async fn require_signer<H: AppHost>(host: &H, did: &str) -> Result<(), Response> {
    if is_removed_signer(host, did).await? {
        return Err(refused("signer-removed"));
    }
    Ok(())
}

/// A replaced id never comes back, and a replacement names the stored record.
async fn check_place<H: AppHost>(
    host: &H,
    record_id: &str,
    supersedes: Option<&str>,
    stored_id: Option<&str>,
) -> Result<(), Response> {
    if store::is_replaced(host, record_id).await? {
        return Err(refused("superseded"));
    }
    match stored_id {
        Some(stored) if supersedes != Some(stored) => Err(Response::invalid_params("not-latest")
            .with_data(json!({ "code": "not-latest", "record_id": stored }))),
        _ => Ok(()),
    }
}

/// Whether the new report is older than the stored one, or there is none where
/// the stored record had one.
fn is_older(new_seq: Option<u32>, stored_seq: Option<u32>) -> bool {
    stored_seq.is_some_and(|stored| new_seq.is_none_or(|new| new < stored))
}

/// The opinion that an answer or a withdrawal is about.
struct StoredOpinion {
    key: KeyRow,
    row: OpinionRow,
    times: DealTimes,
}

async fn stored_opinion<H: AppHost>(
    host: &H,
    deal: &DealRecord,
) -> Result<StoredOpinion, Response> {
    let Some(key) = store::repair(host, deal, Kind::Record).await? else {
        return Err(refused("no-such-record"));
    };
    let row = store::read::<H, OpinionRow>(host, OPINIONS, &key.row_id).await?;
    let Some(row) = row else { return Err(refused("already-removed")) };
    let times = times::load(host, &deal.deal_key)
        .await?
        .ok_or_else(|| Response::internal_error("an opinion with no times"))?;
    Ok(StoredOpinion { key, row, times })
}

/// The evidence record that a response or a withdrawal is about.
struct Stored {
    key: KeyRow,
    row: EvidenceRow,
    opened: OpenedEvidence,
}

async fn stored_evidence<H: AppHost>(
    host: &H,
    deal: &DealRecord,
    now: u64,
) -> Result<Stored, Response> {
    let Some(key) = store::repair(host, deal, Kind::Record).await? else {
        return Err(refused("no-such-record"));
    };
    let row = store::row(host, &key.row_id).await?;
    let removed = key.removed_at_secs.is_some()
        || is_removed_signer(host, &deal.publisher_did).await?
        || row.as_ref().is_some_and(|row| row.removed != 0);
    if removed {
        return Err(refused("already-removed"));
    }
    let row = row.ok_or_else(|| Response::internal_error("the evidence row is missing"))?;
    let text = store::text_of(host, &key.record_id).await?;
    let opened = check::open_evidence(&text, now)
        .map_err(|e| Response::internal_error(format!("a stored record: {e}")))?;
    Ok(Stored { key, row, opened })
}
