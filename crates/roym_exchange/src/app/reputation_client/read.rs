//! `exchange.read-evidence` and `exchange.read-counterparty-sets`: what an
//! exchange holds about a person, asked of it by this node.
//!
//! The evidence records are checked here before anything about them is shown.
//! The counterparty sets carry no signatures, so they stay the exchange's own
//! statement.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    clock,
    envelope::Response,
    method::{
        Reply,
        exchange::reputation::{
            CounterpartySet, CounterpartySetsInput, CounterpartySetsOutput, EvidenceInput,
            EvidenceOutput, MAX_COUNTERPARTIES, MAX_COUNTERPARTY_DIDS, MAX_EVIDENCE_PAGE,
            MAX_READ_RECORD_IDS, ReadCounterpartySetsInput, ReadCounterpartySetsOutput,
            ReadEvidenceInput, ReadEvidenceOutput,
        },
    },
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
    let trusted = trust::load_trusted_issuers(host).await.map_err(Response::internal_error)?;
    let page = page_of(host, &input).await?;
    Ok(check::checked(page, &input, &trusted, clock::now_secs()))
}

/// The page that the exchange holds, not yet checked.
async fn page_of<H: AppHost>(host: &H, input: &ReadEvidenceInput) -> Reply<EvidenceOutput> {
    let asked = EvidenceInput {
        subject_did: input.subject_did.clone(),
        cursor: input.cursor.clone(),
        limit: None,
        opinions_cursor: input.opinions_cursor.clone(),
        ..EvidenceInput::default()
    };
    let page = if is_this_node(host, &input.exchange).await {
        read::evidence(host, asked).await?
    } else {
        let params = serde_json::to_value(&asked).map_err(internal)?;
        ask(host, &input.exchange, "exchange.evidence", params, MAX_PAGE_ANSWER_BYTES).await?
    };
    let most = MAX_EVIDENCE_PAGE as usize;
    if page.records.len() > most || page.opinions.len() > most {
        return Err(too_large());
    }
    Ok(page)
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
