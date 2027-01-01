//! Sends the records of this node to their home exchanges, one step for one
//! call. First the exchange is asked who signs its receipts. Then it gets the
//! record, and the send is done when its receipt checks out.
//!
//! A call waits longer than what a busy drive has left at its end. So when no
//! call could start, the next drive makes one before its other work.

use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use syneroym_app_host::{AppDataLayer, AppHost, types::data_layer::QueryOptions};
use syneroym_roym_core::{
    clock,
    envelope::Response,
    exchange::DEFAULT_SOURCE_TIMEOUT_MS,
    method::{
        Reply, WireNoParams,
        exchange::reputation::{ReceiptOutput, SendState, WriteRecordInput},
    },
    paging::Pages,
    record::Envelope,
    reputation::check::{self, ExpectedReceipt},
    services,
};

use super::{
    super::{
        NODE_STATE, REPUTATION_SENDS, client_sources, ensure_coll,
        evidence::{publish, report_final, respond, withdraw, write_opinion},
        get_json, put_json, remote_call,
        reputation_client::{
            is_this_node,
            sends::{self, SendKind, SendRow},
        },
        synorg,
    },
    record_calls::{CALLS_PER_DRIVE, Calls, has_time},
};

#[cfg(test)]
mod tests;

const FIRST_RETRY_SECS: u64 = 60;
const MAX_RETRY_SECS: u64 = 6 * 3_600;
const RETRY_FOR_SECS: u64 = 30 * 86_400;
const KEEP_ENDED_SECS: u64 = 30 * 86_400;
const MAX_ENDED_PER_DRIVE: u32 = 100;
/// The most due rows one look reads. A row that was tried is not due again for
/// a while, so the rows after these get their turn.
const MAX_DUE_EXAMINED: usize = 100;
/// Rows read per page. A row may hold a signed record of 64 KiB.
const DUE_PAGE: u32 = 20;
/// The largest answer of another exchange that is read.
const MAX_ANSWER_BYTES: usize = 256 * 1024;
/// The most characters kept of a code that another exchange chose.
const MAX_CODE_CHARS: usize = 64;
/// The largest receipt that is kept. A good one holds a few short fields and
/// one certificate, and the person's backup takes every receipt.
const MAX_RECEIPT_BYTES: usize = 4 * 1024;
const OWED_KEY: &str = "reputation-owed";
/// The JSON-RPC code of a fault inside a service.
const INTERNAL_ERROR: i64 = -32603;

/// Why a step did not end well, and whether to try again.
enum Failure {
    Retry(String),
    Stop(String),
}

#[derive(Deserialize)]
struct InfoRead {
    #[serde(default)]
    issuer_did: Option<String>,
}

async fn ensure<H: AppHost>(host: &H) -> Result<(), String> {
    sends::ensure(host).await?;
    ensure_coll(host, NODE_STATE, &[]).await
}

/// Whether an earlier drive had no time for a send that was due.
pub(super) async fn is_owed<H: AppHost>(host: &H) -> Result<bool, String> {
    ensure(host).await?;
    let owed: Option<Value> = get_json(host, NODE_STATE, OWED_KEY).await?;
    Ok(owed.is_some())
}

/// The one call that an earlier drive had no time for. Answers how many calls
/// were made.
pub(super) async fn run_owed<H: AppHost>(
    host: &H,
    deadline_ms: u64,
    warnings: &mut Vec<String>,
) -> u32 {
    match owed_step(host, deadline_ms).await {
        Ok(calls) => calls,
        Err(e) => {
            warnings.push(format!("reputation-sends: {e}"));
            0
        }
    }
}

async fn owed_step<H: AppHost>(host: &H, deadline_ms: u64) -> Result<u32, String> {
    if !is_owed(host).await? || !has_time(deadline_ms) {
        return Ok(0);
    }
    let due = next_due(host, clock::now_secs()).await?;
    AppDataLayer::delete(host, NODE_STATE.to_string(), OWED_KEY.to_string())
        .await
        .map_err(|e| e.to_string())?;
    let Some(mut row) = due else {
        return Ok(0);
    };
    step(host, &mut row).await?;
    Ok(1)
}

/// The sends at the end of a drive, after the calls made at its start. Answers
/// whether a due send still waits.
pub(super) async fn run<H: AppHost>(
    host: &H,
    deadline_ms: u64,
    made: &mut Calls,
    warnings: &mut Vec<String>,
) -> bool {
    match end_steps(host, deadline_ms, made).await {
        Ok(more) => more,
        Err(e) => {
            warnings.push(format!("reputation-sends: {e}"));
            false
        }
    }
}

async fn end_steps<H: AppHost>(
    host: &H,
    deadline_ms: u64,
    made: &mut Calls,
) -> Result<bool, String> {
    ensure(host).await?;
    delete_old_rows(host, clock::now_secs()).await?;
    let mut current: Option<SendRow> = None;
    while made.total < CALLS_PER_DRIVE && has_time(deadline_ms) {
        let next = match current.take() {
            Some(row) => Some(row),
            None => next_due(host, clock::now_secs()).await?,
        };
        let Some(mut row) = next else {
            break;
        };
        step(host, &mut row).await?;
        made.total += 1;
        made.sends += 1;
        // The write follows at once, while the answer about the signer is new.
        if row.state == SendState::Waiting && row.issuer_did.is_some() {
            current = Some(row);
        }
    }
    let due = next_due(host, clock::now_secs()).await?.is_some();
    // A question of a watch is not a send, so it does not count here.
    if due && made.sends == 0 {
        put_json(host, NODE_STATE, OWED_KEY, &json!({})).await?;
    }
    Ok(due)
}

async fn delete_old_rows<H: AppHost>(host: &H, now: u64) -> Result<(), String> {
    let filter = json!({ "ended_at_secs": { "$lt": now.saturating_sub(KEEP_ENDED_SECS) } });
    let opts = QueryOptions {
        filter: Some(filter.to_string()),
        limit: Some(MAX_ENDED_PER_DRIVE),
        cursor: None,
    };
    let page = AppDataLayer::query(host, REPUTATION_SENDS.to_string(), opts)
        .await
        .map_err(|e| e.to_string())?;
    for record in page.records {
        sends::remove(host, &record.id).await?;
    }
    Ok(())
}

/// The due send that has waited longest.
async fn next_due<H: AppHost>(host: &H, now: u64) -> Result<Option<SendRow>, String> {
    let filter = json!({ "$and": [
        { "state": "waiting" },
        { "next_try_secs": { "$lte": now } },
    ] })
    .to_string();
    let mut pages = Pages::new(host, REPUTATION_SENDS, Some(filter)).with_page_size(DUE_PAGE);
    let mut oldest: Option<SendRow> = None;
    let mut examined = 0;
    while examined < MAX_DUE_EXAMINED
        && let Some(records) = pages.next_page().await?
    {
        for record in records {
            examined += 1;
            let row: SendRow =
                serde_json::from_slice(&record.payload).map_err(|e| e.to_string())?;
            if oldest.as_ref().is_none_or(|kept| row.next_try_secs < kept.next_try_secs) {
                oldest = Some(row);
            }
        }
    }
    Ok(oldest)
}

/// Makes the one call that the send is at, and stores what came of it.
async fn step<H: AppHost>(host: &H, row: &mut SendRow) -> Result<(), String> {
    let outcome = match row.issuer_did.clone() {
        None => ask_issuer(host, row).await,
        Some(issuer) => write(host, row, &issuer).await,
    };
    let now = clock::now_secs();
    match outcome {
        Ok(()) => {}
        Err(Failure::Retry(code)) => wait_again(row, code, now),
        Err(Failure::Stop(code)) => {
            row.code = Some(code);
            row.end(SendState::Stopped, now);
        }
    }
    sends::store(host, row).await
}

/// Each wait is twice the one before it. After 30 days the send stops with the
/// reason of the last try.
fn wait_again(row: &mut SendRow, code: String, now: u64) {
    row.code = Some(code);
    if now.saturating_sub(row.queued_at_secs) >= RETRY_FOR_SECS {
        row.end(SendState::Stopped, now);
        return;
    }
    let wait = FIRST_RETRY_SECS.saturating_mul(1 << row.tries.min(16)).min(MAX_RETRY_SECS);
    row.tries = row.tries.saturating_add(1);
    row.next_try_secs = now.saturating_add(wait);
    row.issuer_did = None;
}

async fn ask_issuer<H: AppHost>(host: &H, row: &mut SendRow) -> Result<(), Failure> {
    let answer: Reply<Option<InfoRead>> = if is_this_node(host, &row.home_exchange).await {
        synorg::info(host, WireNoParams {})
            .await
            .map(|info| info.map(|info| InfoRead { issuer_did: info.issuer_did }))
    } else {
        call(host, &row.home_exchange, "exchange.info", &json!({})).await
    };
    let Some(info) = answer.map_err(|resp| failure(row, resp))? else {
        return Err(Failure::Stop("no-exchange".to_string()));
    };
    let issuer = info.issuer_did.filter(|did| did.starts_with("did:") && did.len() <= 256);
    let Some(issuer) = issuer else {
        return Err(Failure::Retry("no-receipt-signer".to_string()));
    };
    row.issuer_did = Some(issuer);
    row.code = None;
    row.next_try_secs = clock::now_secs();
    Ok(())
}

async fn write<H: AppHost>(host: &H, row: &mut SendRow, issuer: &str) -> Result<(), Failure> {
    let Some(envelope) = row.envelope.clone() else {
        return Err(Failure::Stop("send-lost".to_string()));
    };
    let answer = if is_this_node(host, &row.home_exchange).await {
        write_here(host, row.kind, envelope).await
    } else {
        let params = json!({ "envelope": envelope });
        call(host, &row.home_exchange, row.kind.method(), &params).await
    };
    let receipt = answer.map_err(|resp| failure(row, resp))?.receipt;
    let Some(already_withdrawn) = checked_receipt(row, &receipt, issuer) else {
        return Err(Failure::Stop("receipt-not-valid".to_string()));
    };
    row.already_withdrawn = already_withdrawn;
    row.receipt = Some(receipt);
    row.code = None;
    row.end(SendState::Accepted, clock::now_secs());
    Ok(())
}

async fn write_here<H: AppHost>(
    host: &H,
    kind: SendKind,
    envelope: String,
) -> Reply<ReceiptOutput> {
    let input = WriteRecordInput { envelope };
    match kind {
        SendKind::Evidence => publish::publish(host, input).await,
        SendKind::Response => respond::respond(host, input).await,
        SendKind::Withdrawal => withdraw::withdraw(host, input).await,
        SendKind::Opinion => write_opinion::write_opinion(host, input).await,
        SendKind::FinalProof => report_final::report_final(host, input).await,
    }
}

async fn call<H: AppHost, O: DeserializeOwned>(
    host: &H,
    exchange: &str,
    method: &str,
    params: &Value,
) -> Reply<O> {
    let frame = json!({ "method": method, "params": params }).to_string();
    // One attempt. Attempts that the router repeats can last longer than a
    // drive may, and then nothing records the try. The send has its own pauses.
    let raw = remote_call::call_remote(
        host,
        exchange,
        services::EXCHANGE,
        &frame,
        false,
        DEFAULT_SOURCE_TIMEOUT_MS,
    )
    .await
    .map_err(|e| Response::internal_error(remote_call::unreachable_reason(&e)))?;
    if raw.len() > MAX_ANSWER_BYTES {
        return Err(Response::internal_error("the answer is too large"));
    }
    client_sources::remote_reply(&raw)
}

/// A busy exchange, a short fault and a call that failed are tried again.
/// Every other refusal ends the send.
fn failure(row: &mut SendRow, response: Response) -> Failure {
    let Some(error) = response.error else {
        return Failure::Retry("exchange-unreachable".to_string());
    };
    let busy = matches!(error.message.as_str(), "rate-limited" | "retry-later");
    let internal = error.code == INTERNAL_ERROR;
    let data = error.data.as_ref();
    let text = |key: &str| data.and_then(|d| d.get(key)).and_then(Value::as_str);
    let code = match text("code") {
        Some(code) => code,
        None if internal => "exchange-unreachable",
        None => error.message.as_str(),
    };
    let code: String = code.chars().take(MAX_CODE_CHARS).collect();
    if code == "not-latest" {
        row.stored_record_id = text("record_id").filter(|id| id.len() <= 128).map(str::to_string);
    }
    if busy || internal { Failure::Retry(code) } else { Failure::Stop(code) }
}

/// Whether the receipt proves that the exchange took this record, and then
/// whether it is for an earlier withdrawal of the same deal. The receipt of an
/// earlier final proof of the same party is good too.
fn checked_receipt(row: &SendRow, receipt: &str, issuer: &str) -> Option<bool> {
    if receipt.len() > MAX_RECEIPT_BYTES {
        return None;
    }
    let named = Envelope::from_json(receipt)
        .ok()
        .and_then(|e| e.payload.get("record_id").and_then(Value::as_str).map(str::to_string))?;
    let earlier = named != row.record_id;
    // The exchange answers a second withdrawal, and a second final proof, with
    // the receipt of the first.
    if earlier && !matches!(row.kind, SendKind::Withdrawal | SendKind::FinalProof) {
        return None;
    }
    let expect =
        ExpectedReceipt { record_id: &named, exchange: &row.home_exchange, issuer_did: issuer };
    let payload = check::check_receipt(receipt, &expect, clock::now_secs()).ok()?;
    if payload.agreement != row.about.agreement || payload.subject_did != row.about.subject_did {
        return None;
    }
    // Only a withdrawal tells the person that theirs was there already.
    Some(earlier && row.kind == SendKind::Withdrawal)
}
