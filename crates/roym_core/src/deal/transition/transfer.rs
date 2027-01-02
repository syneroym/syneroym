//! The `eep-transfer` state table.

use crate::deal::transition::{CommitmentEvent, CommitmentState, EepOutcome, Step, is_final};

pub(super) fn step_eep_transfer(state: CommitmentState, event: CommitmentEvent) -> Step {
    if is_final(state) {
        return step_final(state, event);
    }
    match state {
        CommitmentState::Promised => step_promised(event),
        CommitmentState::Endorsed => step_endorsed(event),
        _ => Step::Refused,
    }
}

fn step_final(_state: CommitmentState, event: CommitmentEvent) -> Step {
    match event {
        CommitmentEvent::Endorsement
        | CommitmentEvent::EepVersion(_)
        | CommitmentEvent::Refusal { .. }
        | CommitmentEvent::AwaitedEnded
        | CommitmentEvent::TransfersEnded
        | CommitmentEvent::Tick
        | CommitmentEvent::OtherFailed => Step::NoChange,
        CommitmentEvent::Cancel
        | CommitmentEvent::GiverHalf
        | CommitmentEvent::ReceiverHalf
        | CommitmentEvent::PaymentRequest
        | CommitmentEvent::Failure => Step::Refused,
    }
}

fn step_promised(event: CommitmentEvent) -> Step {
    match event {
        CommitmentEvent::Endorsement => {
            Step::To { state: CommitmentState::Endorsed, reason: None, claimed: None }
        }
        CommitmentEvent::EepVersion(EepOutcome::Reissued) => {
            Step::To { state: CommitmentState::Reissued, reason: None, claimed: None }
        }
        CommitmentEvent::Refusal { reason } => {
            Step::To { state: CommitmentState::Refused, reason: Some(reason), claimed: None }
        }
        CommitmentEvent::AwaitedEnded => Step::To {
            state: CommitmentState::Cancelled,
            reason: Some("awaited-not-settled"),
            claimed: None,
        },
        CommitmentEvent::Tick => Step::To {
            state: CommitmentState::EndedUnconfirmed,
            reason: Some("not-endorsed"),
            claimed: None,
        },
        CommitmentEvent::Cancel => {
            Step::To { state: CommitmentState::Cancelled, reason: None, claimed: None }
        }
        CommitmentEvent::OtherFailed => Step::To {
            state: CommitmentState::Cancelled,
            reason: Some("other-commitment-failed"),
            claimed: None,
        },
        CommitmentEvent::TransfersEnded
        | CommitmentEvent::EepVersion(_)
        | CommitmentEvent::GiverHalf
        | CommitmentEvent::ReceiverHalf
        | CommitmentEvent::PaymentRequest
        | CommitmentEvent::Failure => Step::Refused,
    }
}

fn step_endorsed(event: CommitmentEvent) -> Step {
    match event {
        CommitmentEvent::Endorsement
        | CommitmentEvent::AwaitedEnded
        | CommitmentEvent::TransfersEnded
        | CommitmentEvent::OtherFailed => Step::NoChange,
        CommitmentEvent::EepVersion(EepOutcome::Reissued) => {
            Step::To { state: CommitmentState::Reissued, reason: None, claimed: None }
        }
        CommitmentEvent::Refusal { reason } => {
            Step::To { state: CommitmentState::Refused, reason: Some(reason), claimed: None }
        }
        CommitmentEvent::Tick => Step::To {
            state: CommitmentState::EndedUnconfirmed,
            reason: Some("no-answer-seen"),
            claimed: None,
        },
        CommitmentEvent::Cancel
        | CommitmentEvent::EepVersion(_)
        | CommitmentEvent::GiverHalf
        | CommitmentEvent::ReceiverHalf
        | CommitmentEvent::PaymentRequest
        | CommitmentEvent::Failure => Step::Refused,
    }
}
