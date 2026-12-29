//! What this node knows about its own records of one deal: where each of them
//! stands, and what a record made now may say.

use serde::{Deserialize, Serialize};
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    clock,
    envelope::Response,
    method::Reply,
    presentation::{self, PRESENTATION_VERSION, Presentation},
    record::Envelope,
    reputation::{
        proof,
        windows::{OPINION_CAP_SECS, OPINION_WRITE_SECS},
    },
    signing,
};

use super::{
    collect::{self, Deal},
    evidence::{self, MayList},
    state::{self, OpinionWords, OutcomeKind, OutcomeRow, OutcomeState},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OutcomeStatusInput {
    pub agreement: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutcomeStatusOutput {
    /// Absent for a deal with no home exchange.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub home_exchange: Option<String>,
    /// The other party of the deal.
    pub other_did: String,
    /// At most one row for each kind. No signed text.
    pub records: Vec<OutcomeStatus>,
    /// The commitments that a record made now may list as not received.
    pub may_list: Vec<String>,
    /// Why a record made now would be refused.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refused: Option<String>,
    pub opinion: OpinionPart,
}

/// What this person wrote about the deal, and whether they still can.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OpinionPart {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub words: Option<OpinionWords>,
    /// Until when a first opinion is taken, counted from the report that the
    /// work ended. The exchange may give more time when the other party wrote.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_write_until_secs: Option<u64>,
    /// Why no opinion can be written about the deal any more.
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
    outcome_at(host, input, clock::now_secs()).await
}

pub(crate) async fn outcome_at<H: AppHost>(
    host: &H,
    input: OutcomeStatusInput,
    now: u64,
) -> Reply<OutcomeStatusOutput> {
    let owner =
        signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;
    let deal = collect::load_deal(host, &input.agreement, &owner, now).await?;
    let rows = state::rows(host, &deal.agreement).await?;
    let (may_list, refused) = match deal.require_home() {
        Ok(_) => match evidence::may_list(host, &deal, now).await? {
            MayList::Ids(ids) => (ids, None),
            MayList::Refused(code) => (Vec::new(), Some(code.to_string())),
        },
        Err(_) => (Vec::new(), Some("no-home-exchange".to_string())),
    };
    let words = rows.iter().find(|r| r.kind == OutcomeKind::Opinion).and_then(|r| r.words.clone());
    let opinion = opinion_part(host, &deal, words, now).await?;
    // A final proof that is only watched for is not a record yet.
    let records = rows.into_iter().filter(|row| row.state != OutcomeState::Watching);
    Ok(OutcomeStatusOutput {
        home_exchange: deal.home_exchange,
        other_did: deal.other,
        records: records.map(OutcomeStatus::from).collect(),
        may_list,
        refused,
        opinion,
    })
}

async fn opinion_part<H: AppHost>(
    host: &H,
    deal: &Deal,
    words: Option<OpinionWords>,
    now: u64,
) -> Result<OpinionPart, Response> {
    let signed_at =
        |half: &String| Envelope::from_json(half).map(|e| e.issued_at_secs).unwrap_or_default();
    let formed_at = deal.halves.iter().map(signed_at).max().unwrap_or_default();
    let cap = formed_at.saturating_add(OPINION_CAP_SECS);
    let ended_at = ended_at(host, deal, now).await?;
    let until = ended_at.map(|at| at.saturating_add(OPINION_WRITE_SECS).min(cap));
    let refused = (words.is_none() && now > cap).then(|| "window-closed".to_string());
    Ok(OpinionPart { words, first_write_until_secs: until, refused })
}

/// The signing time of the report that says the work ended, when this node
/// holds one that checks out.
async fn ended_at<H: AppHost>(host: &H, deal: &Deal, now: u64) -> Result<Option<u64>, Response> {
    let Some(snapshot) = collect::snapshot(host, deal).await? else { return Ok(None) };
    let mut records = deal.halves.to_vec();
    records.push(snapshot.envelope);
    let presentation = Presentation {
        presentation_version: PRESENTATION_VERSION,
        records,
        disclosures: Vec::new(),
    };
    let view = presentation::verify_presentation(&presentation, now).ok();
    Ok(view.as_ref().and_then(proof::final_snapshot_at_secs))
}
