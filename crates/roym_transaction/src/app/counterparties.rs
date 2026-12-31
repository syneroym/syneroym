//! Local list of the distinct other parties of the owner's agreements, on
//! either side of a deal.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use syneroym_app_host::AppHost;
use syneroym_roym_core::{envelope::Response, method::Reply, paging, signing};

use super::{AGREEMENTS, AgreementRow, ensure_collections};

pub(crate) const DEFAULT_LIMIT: u64 = 200;
pub(crate) const MAX_LIMIT: u64 = 500;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CounterpartiesInput {
    #[serde(default)]
    pub limit: Option<u64>,
    /// Lists only the parties of deals that both sides signed.
    #[serde(default)]
    pub formed_only: bool,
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
    let owner_did =
        signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;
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
    for row in rows.iter().filter(|row| !input.formed_only || row.is_formed()) {
        if dids.len() >= limit {
            break;
        }
        // `counterparty_did` names a role, which the owner holds when they
        // were the customer.
        let (_, other_did) = row.owner_role_and_counterparty(&owner_did);
        if seen.insert(other_did) {
            dids.push(other_did.to_owned());
        }
    }
    Ok(CounterpartiesOutput { dids })
}

#[cfg(test)]
mod tests;
