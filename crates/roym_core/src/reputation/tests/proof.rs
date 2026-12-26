use super::*;
use crate::{
    commitment_failure::FailureReason,
    presentation::FailureView,
    reputation::proof::{
        ProofError, check_proof, fault_of, final_snapshot_at_secs, formed_at_secs,
    },
};

fn failure(commitment_id: &str, issuer: &str, reason: FailureReason) -> FailureView {
    FailureView {
        record_id: "rec_failure".to_string(),
        issuer: issuer.to_string(),
        commitment_id: commitment_id.to_string(),
        reason,
        issued_at_secs: 2_900,
    }
}

#[test]
fn both_halves_prove_the_deal_with_or_without_a_snapshot() {
    assert_eq!(check_proof(&formed_view()), Ok(()));
    assert_eq!(check_proof(&view_with_snapshot(CommitmentState::Promised)), Ok(()));
    assert_eq!(formed_at_secs(&formed_view()), Some(FORMED_AT));
}

#[test]
fn each_fault_has_its_own_code() {
    type Change = fn(&mut PresentationView);
    let cases: [(Change, ProofError); 5] = [
        (|v| v.deal.quote_checked = true, ProofError::QuoteNotAllowed),
        (|v| v.records.truncate(1), ProofError::AgreementNotProved),
        (|v| v.writer = WriterCheck::NotChecked, ProofError::SnapshotNotWriter),
        (|v| v.commitments[1].state = None, ProofError::SnapshotIncomplete),
        (
            |v| v.snapshot.as_mut().unwrap().state = AgreementState::NotFormed,
            ProofError::AgreementNotProved,
        ),
    ];

    for (change, expected) in cases {
        let mut view = view_with_snapshot(CommitmentState::Promised);
        change(&mut view);
        assert_eq!(check_proof(&view), Err(expected), "{}", expected.code());
    }
}

#[test]
fn a_quote_is_refused_before_a_missing_half_and_a_half_before_the_snapshot() {
    let mut view = view_with_snapshot(CommitmentState::Promised);
    view.records.truncate(1);
    view.writer = WriterCheck::NotChecked;
    assert_eq!(check_proof(&view), Err(ProofError::AgreementNotProved));

    view.deal.quote_checked = true;
    assert_eq!(check_proof(&view), Err(ProofError::QuoteNotAllowed));
}

#[test]
fn a_snapshot_is_final_only_when_the_writer_signed_it_and_nothing_is_open() {
    let done = view_with_snapshot(CommitmentState::Closed);
    assert_eq!(final_snapshot_at_secs(&done), Some(3_000));
    assert_eq!(final_snapshot_at_secs(&formed_view()), None);

    let mut open = done.clone();
    open.commitments[1].state = Some(CommitmentState::Promised);
    assert_eq!(final_snapshot_at_secs(&open), None);

    let mut other_signer = done;
    other_signer.writer = WriterCheck::NotChecked;
    assert_eq!(final_snapshot_at_secs(&other_signer), None);
}

#[test]
fn a_failure_counts_against_the_signer_of_its_record() {
    // A lost reservation is signed by the giver.
    let mut lost = view_with_snapshot(CommitmentState::Failed);
    lost.failures.push(failure("c1", AUTHOR, FailureReason::ReservationLost));
    assert_eq!(fault_of(&lost, "c1"), Some(AUTHOR));

    // A claimed EEP is signed by its issuer, who receives the return.
    let mut claimed = view_with_snapshot(CommitmentState::Failed);
    claimed.commitments[1].kind = CommitmentKind::EepReturn;
    claimed.failures.push(failure("c2", AUTHOR, FailureReason::EepClaimed));
    assert_eq!(fault_of(&claimed, "c2"), Some(AUTHOR));

    // With no snapshot, the record alone names the party.
    let mut alone = formed_view();
    alone.failures.push(failure("c1", AUTHOR, FailureReason::ReservationLost));
    assert_eq!(fault_of(&alone, "c1"), Some(AUTHOR));
}

#[test]
fn a_failure_names_nobody_without_a_record_or_against_the_snapshot() {
    assert_eq!(fault_of(&view_with_snapshot(CommitmentState::Failed), "c1"), None);

    let mut other_state = view_with_snapshot(CommitmentState::Fulfilled);
    other_state.failures.push(failure("c1", AUTHOR, FailureReason::ReservationLost));
    assert_eq!(fault_of(&other_state, "c1"), None);
}
