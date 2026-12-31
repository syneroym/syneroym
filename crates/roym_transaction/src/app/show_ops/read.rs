//! What the owner reads before showing something: the numbers of a standing
//! card, and the deals that can be shown.

use std::{cmp::Reverse, collections::HashSet};

use serde::{Deserialize, Serialize};
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    envelope::Response,
    method::{NoParams, Reply, call_sibling, obligation::OutstandingOutput},
    paging,
    progress::AgreementState,
    reputation::show::{MAX_STANDING_CURRENCIES, StandingTotal},
    services, signing,
    transaction::ReceiptHalf,
};

use crate::app::{AGREEMENTS, AgreementRow, ensure_collections, refusal::refusal};

/// The most deals that one page of the form lists.
const MAX_SHOWABLE: u64 = 50;

/// The numbers of a standing card, as they would be signed now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StandingNumbers {
    pub first_agreement_at_secs: u64,
    pub agreements: u32,
    pub distinct_counterparties: u32,
    pub outstanding: Vec<StandingTotal>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShowableDealsInput {
    #[serde(default)]
    pub limit: Option<u64>,
    #[serde(default)]
    pub offset: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShowableDeal {
    pub agreement: String,
    pub other_did: String,
    pub formed_at_secs: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<AgreementState>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShowableDealsOutput {
    pub deals: Vec<ShowableDeal>,
    /// Whether there are older deals after these.
    pub more: bool,
}

pub async fn standing_card<H: AppHost>(host: &H, _: NoParams) -> Reply<StandingNumbers> {
    let owner = owner_did(host).await?;
    standing_numbers(host, &owner).await
}

pub async fn showable_deals<H: AppHost>(
    host: &H,
    input: ShowableDealsInput,
) -> Reply<ShowableDealsOutput> {
    let owner = owner_did(host).await?;
    let mut deals: Vec<ShowableDeal> =
        formed_deals(host).await?.iter().map(|row| showable(row, &owner)).collect();
    deals.sort_by(|a, b| {
        Reverse(a.formed_at_secs)
            .cmp(&Reverse(b.formed_at_secs))
            .then_with(|| a.agreement.cmp(&b.agreement))
    });
    let limit = input.limit.unwrap_or(MAX_SHOWABLE).min(MAX_SHOWABLE) as usize;
    let offset = input.offset.unwrap_or(0) as usize;
    let more = deals.len() > offset.saturating_add(limit);
    let deals = deals.into_iter().skip(offset).take(limit).collect();
    Ok(ShowableDealsOutput { deals, more })
}

/// The numbers that a standing card of this person states. It refuses rather
/// than state a number that the node could not read.
pub(in crate::app) async fn standing_numbers<H: AppHost>(
    host: &H,
    owner: &str,
) -> Result<StandingNumbers, Response> {
    let deals = formed_deals(host).await?;
    let first = deals.iter().map(formed_at_secs).min().ok_or_else(|| refusal("nothing-to-show"))?;
    let others: HashSet<&str> =
        deals.iter().map(|row| row.owner_role_and_counterparty(owner).1).collect();
    Ok(StandingNumbers {
        first_agreement_at_secs: first,
        agreements: u32::try_from(deals.len()).unwrap_or(u32::MAX),
        distinct_counterparties: u32::try_from(others.len()).unwrap_or(u32::MAX),
        outstanding: outstanding(host).await?,
    })
}

/// What the owner owes in EEPs, one total for each currency. A node that
/// cannot read this states nothing: an empty list would read as "owes
/// nothing".
async fn outstanding<H: AppHost>(host: &H) -> Result<Vec<StandingTotal>, Response> {
    let read: OutstandingOutput =
        call_sibling(host, services::OBLIGATION, "obligation.outstanding", &NoParams {})
            .await
            .map_err(|_| refusal("outstanding-unknown"))?;
    if read.totals.len() > MAX_STANDING_CURRENCIES {
        return Err(refusal("too-many-currencies"));
    }
    let mut totals: Vec<StandingTotal> = read
        .totals
        .into_iter()
        .map(|t| StandingTotal { currency: t.currency, total_minor: t.total_minor })
        .collect();
    totals.sort_by(|a, b| a.currency.cmp(&b.currency));
    Ok(totals)
}

async fn owner_did<H: AppHost>(host: &H) -> Result<String, Response> {
    signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))
}

/// The deals that both parties signed, on either side.
async fn formed_deals<H: AppHost>(host: &H) -> Result<Vec<AgreementRow>, Response> {
    ensure_collections(host).await.map_err(Response::internal_error)?;
    let rows: Vec<AgreementRow> =
        paging::query_all(host, AGREEMENTS, None).await.map_err(Response::internal_error)?;
    Ok(rows.into_iter().filter(AgreementRow::is_formed).collect())
}

/// When the second half of a formed deal was signed.
fn formed_at_secs(row: &AgreementRow) -> u64 {
    let signed = |half: &Option<ReceiptHalf>| half.as_ref().map_or(0, |h| h.issued_at_secs);
    signed(&row.counterparty).max(signed(&row.quote_author))
}

fn showable(row: &AgreementRow, owner: &str) -> ShowableDeal {
    ShowableDeal {
        agreement: row.quote_record_id.clone(),
        other_did: row.owner_role_and_counterparty(owner).1.to_string(),
        formed_at_secs: formed_at_secs(row),
        state: row.state,
    }
}
