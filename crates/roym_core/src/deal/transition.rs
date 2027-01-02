//! Pure commitment state transition functions and track window calculations.

use serde::{Deserialize, Serialize};

use crate::{deal::CommitmentKind, transaction::TimeWindow};

mod ends;
mod transfer;

pub use ends::{commitment_track_end, leads_to_transfer};

#[cfg(test)]
mod tests;

pub const TRACK_WINDOW_SECS: u64 = 30 * 24 * 60 * 60; // 30 days
pub const RESOLUTION_WINDOW_SECS: u64 = 7 * 24 * 60 * 60;
pub const ISSUER_TICK_GRACE_SECS: u64 = 7 * 24 * 60 * 60;

/// States a commitment can take in the deal core.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CommitmentState {
    Promised,
    PaymentRequested,
    Claimed,
    Fulfilled,
    Acknowledged,
    /// An `eep-issue` was settled by a version 1 that matches it.
    Issued,
    /// An `eep-return` was settled by the closing version.
    Closed,
    /// An `eep-return` was settled by a reinstated version.
    Reinstated,
    /// An `eep-transfer` was endorsed by the old holder and now waits for the
    /// issuer.
    Endorsed,
    /// An `eep-transfer` was reissued by the issuer in the new holder's name.
    Reissued,
    /// An `eep-transfer` was refused by the issuer with one reason.
    Refused,
    EndedUnconfirmed,
    Failed,
    Cancelled,
}

/// What a version of the EEP did to its commitment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EepOutcome {
    Issued,
    Closed,
    Reinstated,
    Reissued,
}

/// Events that drive commitment transitions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommitmentEvent {
    GiverHalf,
    ReceiverHalf,
    PaymentRequest,
    Tick,
    Cancel,
    Failure,
    OtherFailed,
    /// A version that matches the commitment reached its writer.
    EepVersion(EepOutcome),
    /// The old holder signed the endorsement of the locked version.
    Endorsement,
    /// The issuer signed a refusal with this reason.
    Refusal {
        reason: &'static str,
    },
    /// A commitment named in `after` ended and was not settled.
    AwaitedEnded,
    /// Every `eep-transfer` named in `after` ended and none was reissued.
    TransfersEnded,
}

/// The result of applying an event to a commitment state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    To { state: CommitmentState, reason: Option<&'static str>, claimed: Option<bool> },
    NoChange,
    Refused,
}

/// Returns whether `state` is a final state that cannot transition further.
pub fn is_final(state: CommitmentState) -> bool {
    matches!(
        state,
        CommitmentState::Fulfilled
            | CommitmentState::Acknowledged
            | CommitmentState::Issued
            | CommitmentState::Closed
            | CommitmentState::Reinstated
            | CommitmentState::Reissued
            | CommitmentState::Refused
            | CommitmentState::EndedUnconfirmed
            | CommitmentState::Failed
            | CommitmentState::Cancelled
    )
}

/// Computes the track end timestamp for a commitment with its own window.
pub fn track_end(window: Option<&TimeWindow>, agreed_at_secs: u64) -> u64 {
    window
        .map_or(agreed_at_secs, |w| w.latest_secs.max(agreed_at_secs))
        .saturating_add(TRACK_WINDOW_SECS)
}

/// Whether `state` is a settled final state for a commitment of `kind`.
#[must_use]
pub fn is_settled(kind: CommitmentKind, state: CommitmentState) -> bool {
    match kind {
        CommitmentKind::EepTransfer => state == CommitmentState::Reissued,
        CommitmentKind::EepIssue => state == CommitmentState::Issued,
        CommitmentKind::EepReturn => {
            matches!(state, CommitmentState::Closed | CommitmentState::Reinstated)
        }
        CommitmentKind::Fulfilment => state == CommitmentState::Fulfilled,
        CommitmentKind::Currency => state == CommitmentState::Acknowledged,
    }
}

/// Applies an event to a commitment's state according to the kind's transition
/// table.
pub fn step(kind: CommitmentKind, state: CommitmentState, event: CommitmentEvent) -> Step {
    match kind {
        CommitmentKind::Fulfilment => step_fulfilment(state, event),
        CommitmentKind::Currency => step_currency(state, event),
        CommitmentKind::EepIssue => step_eep_issue(state, event),
        CommitmentKind::EepReturn => step_eep_return(state, event),
        CommitmentKind::EepTransfer => transfer::step_eep_transfer(state, event),
    }
}

fn step_fulfilment(state: CommitmentState, event: CommitmentEvent) -> Step {
    if is_final(state) {
        return step_fulfilment_final(event);
    }
    match state {
        CommitmentState::Promised => step_fulfilment_promised(event),
        CommitmentState::Claimed => step_fulfilment_claimed(event),
        _ => Step::Refused,
    }
}

fn step_fulfilment_final(event: CommitmentEvent) -> Step {
    match event {
        CommitmentEvent::GiverHalf
        | CommitmentEvent::ReceiverHalf
        | CommitmentEvent::Tick
        | CommitmentEvent::OtherFailed
        | CommitmentEvent::TransfersEnded => Step::NoChange,
        CommitmentEvent::Cancel
        | CommitmentEvent::Failure
        | CommitmentEvent::PaymentRequest
        | CommitmentEvent::EepVersion(_)
        | CommitmentEvent::Endorsement
        | CommitmentEvent::Refusal { .. }
        | CommitmentEvent::AwaitedEnded => Step::Refused,
    }
}

fn step_fulfilment_promised(event: CommitmentEvent) -> Step {
    match event {
        CommitmentEvent::GiverHalf => {
            Step::To { state: CommitmentState::Claimed, reason: None, claimed: None }
        }
        CommitmentEvent::ReceiverHalf => {
            Step::To { state: CommitmentState::Fulfilled, reason: None, claimed: None }
        }
        CommitmentEvent::Tick => Step::To {
            state: CommitmentState::EndedUnconfirmed,
            reason: None,
            claimed: Some(false),
        },
        CommitmentEvent::Cancel => {
            Step::To { state: CommitmentState::Cancelled, reason: None, claimed: None }
        }
        CommitmentEvent::Failure => Step::To {
            state: CommitmentState::Failed,
            reason: Some("reservation-lost"),
            claimed: None,
        },
        CommitmentEvent::OtherFailed => Step::To {
            state: CommitmentState::Cancelled,
            reason: Some("other-commitment-failed"),
            claimed: None,
        },
        CommitmentEvent::TransfersEnded => Step::To {
            state: CommitmentState::Cancelled,
            reason: Some("transfer-not-done"),
            claimed: None,
        },
        CommitmentEvent::AwaitedEnded => Step::To {
            state: CommitmentState::Cancelled,
            reason: Some("awaited-not-settled"),
            claimed: None,
        },
        CommitmentEvent::PaymentRequest
        | CommitmentEvent::EepVersion(_)
        | CommitmentEvent::Endorsement
        | CommitmentEvent::Refusal { .. } => Step::Refused,
    }
}

fn step_fulfilment_claimed(event: CommitmentEvent) -> Step {
    match event {
        CommitmentEvent::GiverHalf
        | CommitmentEvent::OtherFailed
        | CommitmentEvent::TransfersEnded
        | CommitmentEvent::AwaitedEnded => Step::NoChange,
        CommitmentEvent::ReceiverHalf => {
            Step::To { state: CommitmentState::Fulfilled, reason: None, claimed: None }
        }
        CommitmentEvent::Tick => {
            Step::To { state: CommitmentState::EndedUnconfirmed, reason: None, claimed: Some(true) }
        }
        CommitmentEvent::Cancel
        | CommitmentEvent::Failure
        | CommitmentEvent::PaymentRequest
        | CommitmentEvent::EepVersion(_)
        | CommitmentEvent::Endorsement
        | CommitmentEvent::Refusal { .. } => Step::Refused,
    }
}

fn step_currency(state: CommitmentState, event: CommitmentEvent) -> Step {
    if is_final(state) {
        return step_currency_final(event);
    }
    match state {
        CommitmentState::Promised => step_currency_promised(event),
        CommitmentState::PaymentRequested => step_currency_payment_requested(event),
        CommitmentState::Claimed => step_currency_claimed(event),
        _ => Step::Refused,
    }
}

fn step_currency_final(event: CommitmentEvent) -> Step {
    match event {
        CommitmentEvent::PaymentRequest
        | CommitmentEvent::GiverHalf
        | CommitmentEvent::ReceiverHalf
        | CommitmentEvent::Tick
        | CommitmentEvent::OtherFailed
        | CommitmentEvent::TransfersEnded => Step::NoChange,
        CommitmentEvent::Cancel
        | CommitmentEvent::Failure
        | CommitmentEvent::EepVersion(_)
        | CommitmentEvent::Endorsement
        | CommitmentEvent::Refusal { .. }
        | CommitmentEvent::AwaitedEnded => Step::Refused,
    }
}

fn step_currency_promised(event: CommitmentEvent) -> Step {
    match event {
        CommitmentEvent::PaymentRequest => {
            Step::To { state: CommitmentState::PaymentRequested, reason: None, claimed: None }
        }
        CommitmentEvent::GiverHalf => {
            Step::To { state: CommitmentState::Claimed, reason: None, claimed: None }
        }
        CommitmentEvent::ReceiverHalf => {
            Step::To { state: CommitmentState::Acknowledged, reason: None, claimed: None }
        }
        CommitmentEvent::Tick => Step::To {
            state: CommitmentState::EndedUnconfirmed,
            reason: None,
            claimed: Some(false),
        },
        CommitmentEvent::Cancel => {
            Step::To { state: CommitmentState::Cancelled, reason: None, claimed: None }
        }
        CommitmentEvent::OtherFailed => Step::To {
            state: CommitmentState::Cancelled,
            reason: Some("other-commitment-failed"),
            claimed: None,
        },
        CommitmentEvent::TransfersEnded => Step::To {
            state: CommitmentState::Cancelled,
            reason: Some("transfer-not-done"),
            claimed: None,
        },
        CommitmentEvent::AwaitedEnded => Step::To {
            state: CommitmentState::Cancelled,
            reason: Some("awaited-not-settled"),
            claimed: None,
        },
        CommitmentEvent::Failure
        | CommitmentEvent::EepVersion(_)
        | CommitmentEvent::Endorsement
        | CommitmentEvent::Refusal { .. } => Step::Refused,
    }
}

fn step_currency_payment_requested(event: CommitmentEvent) -> Step {
    match event {
        CommitmentEvent::PaymentRequest => Step::NoChange,
        CommitmentEvent::GiverHalf => {
            Step::To { state: CommitmentState::Claimed, reason: None, claimed: None }
        }
        CommitmentEvent::ReceiverHalf => {
            Step::To { state: CommitmentState::Acknowledged, reason: None, claimed: None }
        }
        CommitmentEvent::Tick => Step::To {
            state: CommitmentState::EndedUnconfirmed,
            reason: None,
            claimed: Some(false),
        },
        CommitmentEvent::Cancel => {
            Step::To { state: CommitmentState::Cancelled, reason: None, claimed: None }
        }
        CommitmentEvent::OtherFailed => Step::To {
            state: CommitmentState::Cancelled,
            reason: Some("other-commitment-failed"),
            claimed: None,
        },
        CommitmentEvent::TransfersEnded => Step::To {
            state: CommitmentState::Cancelled,
            reason: Some("transfer-not-done"),
            claimed: None,
        },
        CommitmentEvent::AwaitedEnded => Step::To {
            state: CommitmentState::Cancelled,
            reason: Some("awaited-not-settled"),
            claimed: None,
        },
        CommitmentEvent::Failure
        | CommitmentEvent::EepVersion(_)
        | CommitmentEvent::Endorsement
        | CommitmentEvent::Refusal { .. } => Step::Refused,
    }
}

fn step_currency_claimed(event: CommitmentEvent) -> Step {
    match event {
        CommitmentEvent::PaymentRequest
        | CommitmentEvent::GiverHalf
        | CommitmentEvent::OtherFailed
        | CommitmentEvent::TransfersEnded
        | CommitmentEvent::AwaitedEnded => Step::NoChange,
        CommitmentEvent::ReceiverHalf => {
            Step::To { state: CommitmentState::Acknowledged, reason: None, claimed: None }
        }
        CommitmentEvent::Tick => {
            Step::To { state: CommitmentState::EndedUnconfirmed, reason: None, claimed: Some(true) }
        }
        CommitmentEvent::Cancel
        | CommitmentEvent::Failure
        | CommitmentEvent::EepVersion(_)
        | CommitmentEvent::Endorsement
        | CommitmentEvent::Refusal { .. } => Step::Refused,
    }
}

/// One commitment kind's table, one small function per state, so the
/// `match` reads as a table of contents.
fn step_eep_issue(state: CommitmentState, event: CommitmentEvent) -> Step {
    if is_final(state) {
        return step_eep_final(event);
    }
    match state {
        CommitmentState::Promised => step_eep_issue_promised(event),
        _ => Step::Refused,
    }
}

fn step_eep_issue_promised(event: CommitmentEvent) -> Step {
    match event {
        CommitmentEvent::EepVersion(EepOutcome::Issued) => {
            Step::To { state: CommitmentState::Issued, reason: None, claimed: None }
        }
        CommitmentEvent::Tick => {
            Step::To { state: CommitmentState::EndedUnconfirmed, reason: None, claimed: None }
        }
        CommitmentEvent::Cancel => {
            Step::To { state: CommitmentState::Cancelled, reason: None, claimed: None }
        }
        CommitmentEvent::OtherFailed => Step::To {
            state: CommitmentState::Cancelled,
            reason: Some("other-commitment-failed"),
            claimed: None,
        },
        CommitmentEvent::EepVersion(_)
        | CommitmentEvent::GiverHalf
        | CommitmentEvent::ReceiverHalf
        | CommitmentEvent::PaymentRequest
        | CommitmentEvent::Failure
        | CommitmentEvent::Endorsement
        | CommitmentEvent::Refusal { .. }
        | CommitmentEvent::AwaitedEnded
        | CommitmentEvent::TransfersEnded => Step::Refused,
    }
}

fn step_eep_return(state: CommitmentState, event: CommitmentEvent) -> Step {
    if is_final(state) {
        return step_eep_final(event);
    }
    match state {
        CommitmentState::Promised => step_eep_return_promised(event),
        _ => Step::Refused,
    }
}

fn step_eep_return_promised(event: CommitmentEvent) -> Step {
    match event {
        CommitmentEvent::EepVersion(EepOutcome::Closed) => {
            Step::To { state: CommitmentState::Closed, reason: None, claimed: None }
        }
        CommitmentEvent::EepVersion(EepOutcome::Reinstated) => {
            Step::To { state: CommitmentState::Reinstated, reason: None, claimed: None }
        }
        CommitmentEvent::Tick => {
            Step::To { state: CommitmentState::EndedUnconfirmed, reason: None, claimed: None }
        }
        CommitmentEvent::Cancel => {
            Step::To { state: CommitmentState::Cancelled, reason: None, claimed: None }
        }
        CommitmentEvent::Failure => {
            Step::To { state: CommitmentState::Failed, reason: Some("eep-claimed"), claimed: None }
        }
        CommitmentEvent::OtherFailed => Step::To {
            state: CommitmentState::Cancelled,
            reason: Some("other-commitment-failed"),
            claimed: None,
        },
        CommitmentEvent::EepVersion(_)
        | CommitmentEvent::GiverHalf
        | CommitmentEvent::ReceiverHalf
        | CommitmentEvent::PaymentRequest
        | CommitmentEvent::Endorsement
        | CommitmentEvent::Refusal { .. }
        | CommitmentEvent::AwaitedEnded
        | CommitmentEvent::TransfersEnded => Step::Refused,
    }
}

/// Both EEP kinds end the same way: a final commitment keeps the version as
/// evidence, and every event that would move it is refused.
fn step_eep_final(event: CommitmentEvent) -> Step {
    match event {
        CommitmentEvent::EepVersion(_)
        | CommitmentEvent::Tick
        | CommitmentEvent::OtherFailed
        | CommitmentEvent::TransfersEnded => Step::NoChange,
        CommitmentEvent::GiverHalf
        | CommitmentEvent::ReceiverHalf
        | CommitmentEvent::PaymentRequest
        | CommitmentEvent::Cancel
        | CommitmentEvent::Failure
        | CommitmentEvent::Endorsement
        | CommitmentEvent::Refusal { .. }
        | CommitmentEvent::AwaitedEnded => Step::Refused,
    }
}
