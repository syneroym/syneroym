//! `exchange.counterparty-sets`: who the records of this exchange name beside
//! each of some DIDs.

use std::collections::BTreeSet;

use serde_json::json;
use syneroym_app_host::{AppDataLayer, AppHost, types::data_layer::SqlValue};
use syneroym_roym_core::{
    envelope::Response,
    method::{
        Reply,
        exchange::reputation::{
            CounterpartySet, CounterpartySetsInput, CounterpartySetsOutput, MAX_COUNTERPARTIES,
            MAX_COUNTERPARTY_DIDS,
        },
    },
};

use super::{
    refused,
    rows::{self, ROWS},
    settings,
};

/// The most groups that one query of the data layer may answer.
const MAX_GROUPS: usize = 1_000;

pub(crate) async fn counterparty_sets<H: AppHost>(
    host: &H,
    input: CounterpartySetsInput,
) -> Reply<CounterpartySetsOutput> {
    if input.dids.len() > MAX_COUNTERPARTY_DIDS {
        return Err(refused("too-many-dids"));
    }
    settings(host).await?;
    rows::ensure(host).await.map_err(Response::internal_error)?;
    let mut sets = Vec::with_capacity(input.dids.len());
    for did in input.dids {
        sets.push(set_of(host, did).await?);
    }
    Ok(CounterpartySetsOutput { sets })
}

/// A DID is a subject of some records and the publisher of others. A pair that
/// wrote about each other counts once.
async fn set_of<H: AppHost>(host: &H, did: String) -> Result<CounterpartySet, Response> {
    let mut others = BTreeSet::new();
    let mut cut = false;
    for (own, other) in [("subject_did", "publisher_did"), ("publisher_did", "subject_did")] {
        let found = group_others(host, &did, own, other).await?;
        cut |= found.len() >= MAX_GROUPS;
        others.extend(found);
    }
    let total = others.len();
    Ok(CounterpartySet {
        did,
        counterparties: others.into_iter().take(MAX_COUNTERPARTIES).collect(),
        total: total as u64,
        truncated: cut || total > MAX_COUNTERPARTIES,
    })
}

async fn group_others<H: AppHost>(
    host: &H,
    did: &str,
    own: &str,
    other: &str,
) -> Result<Vec<String>, Response> {
    let pipeline = json!({
        "$match": { own: did, "removed": 0 },
        "$group": { "_id": other, "records": { "$sum": 1 } },
        "$limit": MAX_GROUPS,
    });
    let answer = AppDataLayer::aggregate(host, ROWS.to_string(), pipeline.to_string())
        .await
        .map_err(|e| Response::internal_error(e.to_string()))?;
    let column = answer.columns.iter().position(|name| name == "_id");
    Ok(answer
        .rows
        .into_iter()
        .filter_map(|mut row| match column.map(|at| row.swap_remove(at)) {
            Some(SqlValue::Text(did)) => Some(did),
            _ => None,
        })
        .collect())
}
