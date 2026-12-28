//! What this node knows about its own records of one deal: where each of them
//! stands, and what a record made now may say.

use serde::{Deserialize, Serialize};
use syneroym_app_host::AppHost;
use syneroym_roym_core::{clock, envelope::Response, method::Reply, signing};

use super::{
    collect,
    evidence::{self, MayList},
    state::{self, OutcomeKind, OutcomeRow, OutcomeState},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OutcomeStatusInput {
    pub agreement: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutcomeStatusOutput {
    pub home_exchange: String,
    /// The other party of the deal.
    pub other_did: String,
    /// At most one row for each kind. No signed text.
    pub records: Vec<OutcomeStatus>,
    /// The commitments that a record made now may list as not received.
    pub may_list: Vec<String>,
    /// Why a record made now would be refused.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refused: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutcomeStatus {
    pub kind: OutcomeKind,
    pub state: OutcomeState,
    pub record_id: String,
    pub code: Option<String>,
    /// The version that the exchange holds, as far as this node knows. It can
    /// be an earlier one than `record_id`.
    pub published_record_id: Option<String>,
    pub already_withdrawn: bool,
    pub updated_at_secs: u64,
}

impl From<OutcomeRow> for OutcomeStatus {
    fn from(row: OutcomeRow) -> Self {
        Self {
            kind: row.kind,
            state: row.state,
            record_id: row.record_id,
            code: row.code,
            published_record_id: row.latest_record_id,
            already_withdrawn: row.already_withdrawn,
            updated_at_secs: row.updated_at_secs,
        }
    }
}

/// Reads only. It signs nothing, so it works also when this node can no longer
/// sign: the person must still see where their records stand.
pub(crate) async fn outcome<H: AppHost>(
    host: &H,
    input: OutcomeStatusInput,
) -> Reply<OutcomeStatusOutput> {
    let now = clock::now_secs();
    let owner =
        signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;
    let deal = collect::load_deal(host, &input.agreement, &owner, now).await?;
    let records = state::rows(host, &deal.agreement).await?;
    let (may_list, refused) = match evidence::may_list(host, &deal, now).await? {
        MayList::Ids(ids) => (ids, None),
        MayList::Refused(code) => (Vec::new(), Some(code.to_string())),
    };
    Ok(OutcomeStatusOutput {
        home_exchange: deal.home_exchange,
        other_did: deal.other,
        records: records.into_iter().map(OutcomeStatus::from).collect(),
        may_list,
        refused,
    })
}
