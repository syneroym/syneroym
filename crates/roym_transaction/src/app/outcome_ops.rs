//! Publishing how a deal ended, answering what the other party published, and
//! taking a publication back. Each is a signed record that the deal's home
//! exchange keeps.

pub(crate) mod backup;
pub(super) mod collect;
mod eeps;
mod evidence;
pub(super) mod final_proof;
mod opinion;
mod pieces;
mod response;
pub(crate) mod state;
mod status;

use serde::{Deserialize, Serialize};
use syneroym_app_host::{AppHost, types::signing::Principal};
use syneroym_roym_core::{
    clock,
    deal::LocalText,
    method::Reply,
    record::RECORD_WITHDRAWAL,
    reputation::records::{Target, WITHDRAWAL_VERSION, WithdrawalLabel, WithdrawalPayload},
};

use self::state::{Draft, OutcomeKind, OutcomeState};
#[cfg(test)]
pub(crate) use self::status::outcome_at;
pub use self::{
    opinion::{DeleteOpinionInput, DeleteOpinionOutput, WriteOpinionInput},
    status::{OpinionPart, OutcomeStatusInput, OutcomeStatusOutput},
};
pub(crate) use self::{
    opinion::{delete_opinion, write_opinion},
    status::outcome,
};
use crate::app::resolve_principal_and_owner;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublishOutcomeInput {
    pub agreement: String,
    /// The commitments of the other party that this person did not receive.
    #[serde(default)]
    pub not_received: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RespondInput {
    pub agreement: String,
    pub target: Target,
    /// The party whose record is answered.
    pub author_did: String,
    pub text: LocalText,
    /// The deal records to show. Absent: this node chooses them.
    #[serde(default)]
    pub records: Option<Vec<String>>,
    /// The demands whose decline the person wants to show.
    #[serde(default)]
    pub declines: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WithdrawInput {
    pub agreement: String,
    pub target: Target,
    pub label: WithdrawalLabel,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutcomeOutput {
    pub record_id: String,
    /// The records that this node did not put in.
    pub left_out: Vec<String>,
    pub state: OutcomeState,
}

/// The record ids that stay of the node's own choice when everything that may
/// leave a too large record has left. No real deal is that large, so a test
/// states the limit as reached.
#[cfg(test)]
pub(crate) async fn never_leaving<H: AppHost>(
    host: &H,
    agreement: &str,
    owner: &str,
    not_received: &[String],
) -> Reply<Vec<String>> {
    use self::pieces::Piece;

    let deal = collect::load_deal(host, agreement, owner, clock::now_secs()).await?;
    let mut chosen = evidence::deal_pieces(host, &deal, not_received).await?;
    pieces::fit(&mut chosen, &mut Vec::new(), |left| {
        let may_leave = left.iter().any(|piece| piece.rank.is_some());
        Ok(if may_leave { usize::MAX } else { 0 })
    })?;
    Ok(chosen.iter().flat_map(Piece::ids).collect())
}

/// What a record made at `now` may list, or why it would be refused. The read
/// of the owner takes the clock, so only a test can choose the time.
#[cfg(test)]
pub(crate) async fn may_list_at<H: AppHost>(
    host: &H,
    agreement: &str,
    owner: &str,
    now: u64,
) -> Reply<Result<Vec<String>, &'static str>> {
    use self::evidence::MayList;

    let deal = collect::load_deal(host, agreement, owner, now).await?;
    Ok(match evidence::may_list(host, &deal, now).await? {
        MayList::Ids(ids) => Ok(ids),
        MayList::Refused(code) => Err(code),
    })
}

pub(crate) async fn publish_outcome<H: AppHost>(
    host: &H,
    input: PublishOutcomeInput,
) -> Reply<OutcomeOutput> {
    let now = clock::now_secs();
    let (principal, owner) = resolve_principal_and_owner(host, now).await?;
    let deal = collect::load_deal(host, &input.agreement, &owner, now).await?;
    deal.require_home()?;
    let prior = state::ready(host, &deal.agreement, OutcomeKind::Evidence).await?;
    let built = evidence::build(host, &deal, &input.not_received, now).await?;
    let draft = Draft::evidence(&deal, &built.payload, prior.as_ref())?;
    state::sign_and_queue(host, &deal, draft, prior, principal, built.left_out).await
}

pub(crate) async fn respond<H: AppHost>(host: &H, input: RespondInput) -> Reply<OutcomeOutput> {
    let now = clock::now_secs();
    let (principal, owner) = resolve_principal_and_owner(host, now).await?;
    let deal = collect::load_deal(host, &input.agreement, &owner, now).await?;
    deal.require_home()?;
    if input.target == Target::Opinion {
        return opinion::respond(host, &deal, &input, principal).await;
    }
    let prior = state::ready(host, &deal.agreement, OutcomeKind::Response).await?;
    let built = response::build(host, &deal, &input, now).await?;
    let draft = Draft::response(&deal, &built.payload, prior.as_ref())?;
    state::sign_and_queue(host, &deal, draft, prior, principal, built.left_out).await
}

pub(crate) async fn withdraw<H: AppHost>(host: &H, input: WithdrawInput) -> Reply<OutcomeOutput> {
    let now = clock::now_secs();
    let (principal, owner) = resolve_principal_and_owner(host, now).await?;
    let deal = collect::load_deal(host, &input.agreement, &owner, now).await?;
    deal.require_home()?;
    if input.target == Target::Opinion {
        return opinion::withdraw(host, &deal, input.label, principal).await;
    }
    // A withdrawal that arrives before its evidence record is refused for good,
    // and the record would then be public without it.
    state::ready(host, &deal.agreement, OutcomeKind::Evidence).await?;
    let prior = state::ready(host, &deal.agreement, OutcomeKind::Withdrawal).await?;
    sign_withdrawal(host, &deal, input.label, prior, principal).await
}

async fn sign_withdrawal<H: AppHost>(
    host: &H,
    deal: &collect::Deal,
    label: WithdrawalLabel,
    prior: Option<state::OutcomeRow>,
    principal: Principal,
) -> Reply<OutcomeOutput> {
    let payload = WithdrawalPayload {
        agreement: deal.agreement.clone(),
        subject_did: deal.other.clone(),
        target: Target::Evidence,
        label,
    };
    let draft = Draft::new(
        OutcomeKind::Withdrawal,
        (RECORD_WITHDRAWAL, WITHDRAWAL_VERSION),
        deal.other.clone(),
        &payload,
        None,
    )?;
    state::sign_and_queue(host, deal, draft, prior, principal, Vec::new()).await
}
