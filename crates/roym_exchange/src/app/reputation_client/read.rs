//! `exchange.read-evidence` and `exchange.read-counterparty-sets`: what an
//! exchange holds about a person, asked of it by this node.
//!
//! The evidence records are checked here before anything about them is shown.
//! The counterparty sets carry no signatures, so they stay the exchange's own
//! statement.

use std::collections::HashSet;

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    clock,
    envelope::Response,
    exchange::{self, DEFAULT_SOURCE_TIMEOUT_MS},
    method::{
        Reply,
        exchange::{
            MAX_FRIENDS,
            reputation::{
                CounterpartySet, CounterpartySetsInput, CounterpartySetsOutput, EvidenceInput,
                EvidenceOutput, MAX_COUNTERPARTIES, MAX_COUNTERPARTY_DIDS, MAX_EVIDENCE_PAGE,
                MAX_READ_RECORD_IDS, ReadCounterpartySetsInput, ReadCounterpartySetsOutput,
                ReadEvidenceInput, ReadEvidenceOutput,
            },
        },
    },
    person,
};

use super::{
    super::{
        evidence::{read, refused, sets},
        trust,
    },
    ask, check_address, internal, is_this_node, too_large,
};

pub(super) mod check;
#[cfg(test)]
pub(super) mod tests;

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
    check_hops(&input)?;
    let trusted = trust::load_trusted_issuers(host).await.map_err(Response::internal_error)?;
    let page = page_of(host, &input).await?;
    Ok(check::checked(page, &input, &trusted, clock::now_secs()))
}

/// Friends are asked with one step, for a first page of a whole read.
fn check_hops(input: &ReadEvidenceInput) -> Result<(), Response> {
    let first_page = input.cursor.is_none() && input.opinions_cursor.is_none();
    match input.hops.unwrap_or(0) {
        0 => Ok(()),
        1 if first_page && input.record_ids.is_none() => Ok(()),
        _ => Err(refused("hops-not-allowed")),
    }
}

/// The page that the exchange holds, not yet checked.
async fn page_of<H: AppHost>(host: &H, input: &ReadEvidenceInput) -> Reply<EvidenceOutput> {
    let hops = input.hops.filter(|hops| *hops > 0);
    let budget_ms = hops.map(exchange::find_budget_ms);
    let asked = EvidenceInput {
        subject_did: input.subject_did.clone(),
        cursor: input.cursor.clone(),
        limit: None,
        opinions_cursor: input.opinions_cursor.clone(),
        hops,
        budget_ms,
        visited: Vec::new(),
    };
    let page = if is_this_node(host, &input.exchange).await {
        read::evidence(host, asked).await?
    } else {
        let params = serde_json::to_value(&asked).map_err(internal)?;
        let timeout_ms = budget_ms.unwrap_or(DEFAULT_SOURCE_TIMEOUT_MS);
        let method = "exchange.evidence";
        ask(host, &input.exchange, method, params, MAX_PAGE_ANSWER_BYTES, timeout_ms).await?
    };
    check_sizes(&page, &input.exchange)?;
    Ok(page)
}

/// Refuses an answer of more than an exchange sends, and parts that no
/// exchange names. Nothing of such an answer is read.
fn check_sizes(page: &EvidenceOutput, answering: &str) -> Result<(), Response> {
    let most = MAX_EVIDENCE_PAGE as usize;
    let too_long = |records: usize, opinions: usize| records > most || opinions > most;
    if too_long(page.records.len(), page.opinions.len())
        || page.parts.len() > MAX_FRIENDS
        || page.parts.iter().any(|part| too_long(part.records.len(), part.opinions.len()))
    {
        return Err(too_large());
    }
    let mut sources = HashSet::new();
    let named_well = page.parts.iter().all(|part| {
        part.source != answering
            && person::is_did_key(&part.source)
            && sources.insert(part.source.as_str())
    });
    if !named_well {
        return Err(refused("evidence-parts-refused"));
    }
    Ok(())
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
        let timeout_ms = DEFAULT_SOURCE_TIMEOUT_MS;
        ask(host, &input.exchange, method, params, MAX_SETS_ANSWER_BYTES, timeout_ms).await?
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
