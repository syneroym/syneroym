//! `exchange.read-evidence` and `exchange.read-counterparty-sets`: what an
//! exchange holds about a person, asked of it by this node.
//!
//! The evidence records are checked here before anything about them is shown.
//! The counterparty sets carry no signatures, so they stay the exchange's own
//! statement.

use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use syneroym_app_host::{AppHost, types::proxy::ProxyError};
use syneroym_roym_core::{
    admit, clock,
    envelope::Response,
    intent::MAX_SHOP_ADDRESS_LEN,
    method::{
        Reply,
        exchange::reputation::{
            CounterpartySet, CounterpartySetsInput, CounterpartySetsOutput, EvidenceInput,
            EvidenceOutput, MAX_COUNTERPARTIES, MAX_COUNTERPARTY_DIDS, MAX_EVIDENCE_PAGE,
            MAX_READ_RECORD_IDS, ReadCounterpartySetsInput, ReadCounterpartySetsOutput,
            ReadEvidenceInput, ReadEvidenceOutput,
        },
    },
    person, services,
};

use super::super::{
    client_sources,
    evidence::{read, refused, sets},
    remote_call, trust,
};

mod check;
#[cfg(test)]
mod tests;

/// The largest answer of another exchange that is read. A page of records
/// stays under it, also when its first record is a large one.
const MAX_PAGE_ANSWER_BYTES: usize = 1024 * 1024;
const MAX_SETS_ANSWER_BYTES: usize = 256 * 1024;
/// What the answer of `exchange.read-counterparty-sets` says about itself.
const UNCHECKED_SOURCE: &str = "exchange-statement";

pub(crate) async fn read_evidence<H: AppHost>(
    host: &H,
    input: ReadEvidenceInput,
) -> Reply<ReadEvidenceOutput> {
    check_address(&input.exchange)?;
    let wanted = input.record_ids.as_deref();
    if wanted.is_some_and(|ids| ids.len() > MAX_READ_RECORD_IDS) {
        return Err(refused("too-many-records"));
    }
    let trusted = trust::load_trusted_issuers(host).await.map_err(Response::internal_error)?;
    let page = page_of(host, &input).await?;
    Ok(check::checked(page, &input, &trusted, clock::now_secs()))
}

fn check_address(exchange: &str) -> Result<(), Response> {
    if !person::is_did_key(exchange) || exchange.len() > MAX_SHOP_ADDRESS_LEN {
        return Err(Response::invalid_params("exchange must be a did:key within the length limit"));
    }
    Ok(())
}

async fn is_this_node<H: AppHost>(host: &H, exchange: &str) -> bool {
    admit::service_id(host).await == exchange
}

/// The page that the exchange holds, not yet checked.
async fn page_of<H: AppHost>(host: &H, input: &ReadEvidenceInput) -> Reply<EvidenceOutput> {
    let asked = EvidenceInput {
        subject_did: input.subject_did.clone(),
        cursor: input.cursor.clone(),
        limit: None,
    };
    let page = if is_this_node(host, &input.exchange).await {
        read::evidence(host, asked).await?
    } else {
        let params = serde_json::to_value(&asked).map_err(internal)?;
        ask(host, &input.exchange, "exchange.evidence", params, MAX_PAGE_ANSWER_BYTES).await?
    };
    if page.records.len() > MAX_EVIDENCE_PAGE as usize {
        return Err(too_large());
    }
    Ok(page)
}

fn internal(error: serde_json::Error) -> Response {
    Response::internal_error(error.to_string())
}

fn too_large() -> Response {
    Response::invalid_params("the exchange answered more than this method may")
        .with_data(json!({ "code": "evidence-answer-too-large" }))
}

async fn ask<H: AppHost, O: DeserializeOwned>(
    host: &H,
    exchange: &str,
    method: &str,
    params: Value,
    cap: usize,
) -> Reply<O> {
    let frame = json!({ "method": method, "params": params }).to_string();
    let raw = remote_call::call_remote(host, exchange, services::EXCHANGE, &frame, true)
        .await
        .map_err(|e| unreachable(&e))?;
    if raw.len() > cap {
        return Err(too_large());
    }
    client_sources::remote_reply(&raw)
}

fn unreachable(error: &ProxyError) -> Response {
    let reason = remote_call::unreachable_reason(error);
    Response::internal_error(format!("the exchange could not be reached: {reason}"))
        .with_data(json!({ "code": "source-unreachable", "reason": reason }))
}

pub(crate) async fn read_counterparty_sets<H: AppHost>(
    host: &H,
    input: ReadCounterpartySetsInput,
) -> Reply<ReadCounterpartySetsOutput> {
    check_address(&input.exchange)?;
    if input.dids.len() > MAX_COUNTERPARTY_DIDS {
        return Err(Response::invalid_params("too many DIDs"));
    }
    let asked = CounterpartySetsInput { dids: input.dids.clone() };
    let answer: CounterpartySetsOutput = if is_this_node(host, &input.exchange).await {
        sets::counterparty_sets(host, asked).await?
    } else {
        let params = serde_json::to_value(&asked).map_err(internal)?;
        let method = "exchange.counterparty-sets";
        ask(host, &input.exchange, method, params, MAX_SETS_ANSWER_BYTES).await?
    };
    Ok(ReadCounterpartySetsOutput {
        source: UNCHECKED_SOURCE.to_string(),
        sets: answer.sets.into_iter().filter_map(|set| bounded(set, &input.dids)).collect(),
    })
}

/// Only a set about a DID that was asked about, no longer than the limit.
fn bounded(mut set: CounterpartySet, asked: &[String]) -> Option<CounterpartySet> {
    if !asked.contains(&set.did) {
        return None;
    }
    if set.counterparties.len() > MAX_COUNTERPARTIES {
        set.counterparties.truncate(MAX_COUNTERPARTIES);
        set.truncated = true;
    }
    Some(set)
}
