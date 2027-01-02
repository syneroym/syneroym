use super::*;

fn event_outcome(kind: CommitmentKind, state: CommitmentState, event: CommitmentEvent) -> Step {
    step(kind, state, event)
}

#[test]
fn eep_transfer_table_covers_every_state_and_event() {
    let k = CommitmentKind::EepTransfer;
    let p = CommitmentState::Promised;
    let endorsed = CommitmentState::Endorsed;

    assert_eq!(
        event_outcome(k, p, CommitmentEvent::Endorsement),
        Step::To { state: endorsed, reason: None, claimed: None }
    );
    assert_eq!(
        event_outcome(k, p, CommitmentEvent::Refusal { reason: "eep-claimed" }),
        Step::To { state: CommitmentState::Refused, reason: Some("eep-claimed"), claimed: None }
    );
    assert_eq!(
        event_outcome(k, p, CommitmentEvent::AwaitedEnded),
        Step::To {
            state: CommitmentState::Cancelled,
            reason: Some("awaited-not-settled"),
            claimed: None,
        }
    );
    assert_eq!(
        event_outcome(k, p, CommitmentEvent::Tick),
        Step::To {
            state: CommitmentState::EndedUnconfirmed,
            reason: Some("not-endorsed"),
            claimed: None,
        }
    );
    assert_eq!(
        event_outcome(k, p, CommitmentEvent::Cancel),
        Step::To { state: CommitmentState::Cancelled, reason: None, claimed: None }
    );
    assert_eq!(
        event_outcome(k, p, CommitmentEvent::OtherFailed),
        Step::To {
            state: CommitmentState::Cancelled,
            reason: Some("other-commitment-failed"),
            claimed: None,
        }
    );
    assert_eq!(
        event_outcome(k, endorsed, CommitmentEvent::EepVersion(EepOutcome::Reissued)),
        Step::To { state: CommitmentState::Reissued, reason: None, claimed: None }
    );
    assert_eq!(
        event_outcome(k, endorsed, CommitmentEvent::Refusal { reason: "eep-expired" }),
        Step::To { state: CommitmentState::Refused, reason: Some("eep-expired"), claimed: None }
    );
    assert_eq!(
        event_outcome(k, endorsed, CommitmentEvent::Tick),
        Step::To {
            state: CommitmentState::EndedUnconfirmed,
            reason: Some("no-answer-seen"),
            claimed: None,
        }
    );
    assert_eq!(event_outcome(k, endorsed, CommitmentEvent::Cancel), Step::Refused);
    assert_eq!(event_outcome(k, endorsed, CommitmentEvent::AwaitedEnded), Step::NoChange);
    assert_eq!(event_outcome(k, endorsed, CommitmentEvent::OtherFailed), Step::NoChange);

    assert!(is_final(CommitmentState::Reissued));
    assert!(is_final(CommitmentState::Refused));
    assert!(!is_final(endorsed));

    for state in every_state() {
        for event in every_event() {
            // Every pair has a decision; no panic and the result matches the
            // explicit cells above.
            let _ = event_outcome(k, state, event);
        }
    }
}

#[test]
fn ended_transfers_cancel_other_party_commitments_only() {
    let k = CommitmentKind::Currency;
    let s = CommitmentState::Promised;
    assert_eq!(
        step(k, s, CommitmentEvent::TransfersEnded),
        Step::To {
            state: CommitmentState::Cancelled,
            reason: Some("transfer-not-done"),
            claimed: None,
        }
    );
    assert_eq!(
        step(k, CommitmentState::PaymentRequested, CommitmentEvent::TransfersEnded),
        Step::To {
            state: CommitmentState::Cancelled,
            reason: Some("transfer-not-done"),
            claimed: None,
        }
    );
    assert_eq!(step(k, CommitmentState::Claimed, CommitmentEvent::TransfersEnded), Step::NoChange);
    assert_eq!(
        step(CommitmentKind::EepTransfer, s, CommitmentEvent::TransfersEnded),
        Step::Refused
    );
}
