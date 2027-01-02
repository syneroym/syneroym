//! The issuer's result for one claimed `eep-return`.

use crate::{
    deal::{
        CommitmentKind, DealTerms,
        transition::{self, CommitmentState},
    },
    progress::CommitmentProgress,
    transaction::DealRole,
};

/// What the issuer does with a returned version once G is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolution {
    /// G holds a commitment that is not final yet; the issuer waits.
    NotYet,
    /// G holds a failed or cancelled commitment; the claim is released and
    /// the return needs no version.
    NotReached,
    /// The issuer signs a closing version.
    Close,
    /// The issuer signs a reinstated version.
    Reinstate,
}

/// The issuer's result for one `eep-return`, from the states of G, the
/// commitments the issuer gives other than `eep-return` commitments.
///
/// `last_resort` is true when the issuer resolves from its own view because
/// the writer's snapshots stopped. A commitment that is not final then counts
/// as `ended-unconfirmed`, and `own_half_signed` answers whether the issuer
/// itself signed a giver's half for it.
pub fn resolve(
    terms: &DealTerms,
    issuer: DealRole,
    progress: &[CommitmentProgress],
    last_resort: bool,
    own_half_signed: impl Fn(&str) -> bool,
) -> Resolution {
    let mut not_final = false;
    let mut not_claimed = false;
    for c in terms
        .commitments
        .iter()
        .filter(|c| c.giver == issuer && c.kind != CommitmentKind::EepReturn)
    {
        let found = progress.iter().find(|p| p.commitment_id == c.commitment_id);
        let state = found.map(|p| p.state);
        if state.is_some_and(|s| {
            matches!(
                s,
                CommitmentState::Failed | CommitmentState::Cancelled | CommitmentState::Refused
            )
        }) {
            return Resolution::NotReached;
        }
        let final_now = state.is_some_and(transition::is_final);
        if !final_now {
            not_final = true;
        }
        if is_not_claimed(c.kind, &c.commitment_id, found, final_now, last_resort, &own_half_signed)
        {
            not_claimed = true;
        }
    }

    if not_final && !last_resort {
        return Resolution::NotYet;
    }
    if not_claimed { Resolution::Reinstate } else { Resolution::Close }
}

/// Whether one issuer-given commitment counts as `ended-unconfirmed` and not
/// claimed. In the last resort a commitment that is not final counts as
/// `ended-unconfirmed`.
fn is_not_claimed(
    kind: CommitmentKind,
    commitment_id: &str,
    progress: Option<&CommitmentProgress>,
    final_now: bool,
    last_resort: bool,
    own_half_signed: &impl Fn(&str) -> bool,
) -> bool {
    let state = progress.map(|p| p.state);
    if last_resort {
        if final_now && state != Some(CommitmentState::EndedUnconfirmed) {
            return false;
        }
        return match kind {
            CommitmentKind::EepIssue | CommitmentKind::EepTransfer => true,
            CommitmentKind::Fulfilment | CommitmentKind::Currency => {
                !own_half_signed(commitment_id)
            }
            CommitmentKind::EepReturn => false,
        };
    }
    if state != Some(CommitmentState::EndedUnconfirmed) {
        return false;
    }
    match kind {
        CommitmentKind::EepIssue | CommitmentKind::EepTransfer => true,
        CommitmentKind::Fulfilment | CommitmentKind::Currency => {
            progress.and_then(|p| p.claimed) == Some(false)
        }
        CommitmentKind::EepReturn => false,
    }
}

#[cfg(test)]
mod tests;
