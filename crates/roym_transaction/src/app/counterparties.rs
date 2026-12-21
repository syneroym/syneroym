//! Local list of distinct counterparties this node has agreements with.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use syneroym_app_host::AppHost;
use syneroym_roym_core::{envelope::Response, method::Reply, paging};

use super::{AGREEMENTS, AgreementRow, ensure_collections};

pub(crate) const DEFAULT_LIMIT: u64 = 200;
pub(crate) const MAX_LIMIT: u64 = 500;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CounterpartiesInput {
    #[serde(default)]
    pub limit: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct CounterpartiesOutput {
    pub dids: Vec<String>,
}

pub(crate) async fn counterparties<H: AppHost>(
    host: &H,
    input: CounterpartiesInput,
) -> Reply<CounterpartiesOutput> {
    ensure_collections(host).await.map_err(Response::internal_error)?;
    let mut rows: Vec<AgreementRow> = match paging::query_all(host, AGREEMENTS, None).await {
        Ok(rows) => rows,
        Err(e) => return Err(Response::internal_error(e)),
    };
    rows.sort_by(|a, b| {
        b.updated_at_secs
            .cmp(&a.updated_at_secs)
            .then_with(|| a.quote_record_id.cmp(&b.quote_record_id))
    });
    let limit = input.limit.unwrap_or(DEFAULT_LIMIT).min(MAX_LIMIT) as usize;
    let mut seen = HashSet::new();
    let mut dids = Vec::new();
    for row in rows {
        if dids.len() >= limit {
            break;
        }
        if seen.insert(row.counterparty_did.clone()) {
            dids.push(row.counterparty_did);
        }
    }
    Ok(CounterpartiesOutput { dids })
}

#[cfg(test)]
mod tests;
