use syneroym_identity::{Identity, substrate};
use syneroym_signed_record::{EmptyRevocations, RevocationSource};

use super::{DAY, Fixture, build_proof};
use crate::{
    CheckedDeposit, DepositProof, DepositProofError, ExpectedCall, ReceiverMailbox, RejectCode,
    error::OpenError,
    test_support::{CERT_LIFE_SECS, Member, content},
};

#[test]
fn a_stored_time_outside_the_bounds_is_refused() {
    let f = Fixture::new();

    let result = f.check(&EmptyRevocations, f.stored_at - DAY - 1);
    assert_eq!(result, Err(DepositProofError::StoredInFuture));

    let receiver = f.receiver_mailbox_at(f.stored_at - 10, f.stored_at - 1);
    let result = f.proof.check(receiver, f.call(), &EmptyRevocations, f.stored_at);
    assert_eq!(result, Err(DepositProofError::OutsideRecord { at_secs: f.stored_at }));

    let receiver = f.receiver_mailbox_at(f.stored_at + DAY + 1, f.stored_at + DAY);
    let result = f.proof.check(receiver, f.call(), &EmptyRevocations, f.stored_at);
    assert_eq!(result, Err(DepositProofError::OutsideRecord { at_secs: f.stored_at }));
}

#[test]
fn a_stored_time_at_each_bound_still_passes() {
    let f = Fixture::new();

    // Exactly 24 hours ahead of the verifier's clock.
    let checked = f.check(&EmptyRevocations, f.stored_at - DAY).unwrap();
    assert_eq!(checked.stored_at_secs, f.stored_at);

    // Exactly at the record's `not_after`.
    let receiver = f.receiver_mailbox_at(f.stored_at - 10, f.stored_at);
    assert!(f.proof.check(receiver, f.call(), &EmptyRevocations, f.stored_at).is_ok());

    // Exactly 24 hours after the stored time, the record's signed time may sit.
    let receiver = f.receiver_mailbox_at(f.stored_at + DAY, f.stored_at + DAY);
    assert!(f.proof.check(receiver, f.call(), &EmptyRevocations, f.stored_at).is_ok());
}

#[test]
fn the_open_check_runs_at_the_stored_time() {
    // A certificate that is not valid at its send time.
    let sender = Member::new(CERT_LIFE_SECS);
    let receiver = Member::new(CERT_LIFE_SECS);
    let mailbox = Identity::generate().unwrap();
    let mailbox_did = substrate::derive_did_key(&mailbox.public_key());
    let content = content();
    let destination = receiver.service_id();
    let sent_at = sender.cert.expires_at_secs;
    let proof = build_proof(
        &content,
        receiver.recipient(&destination),
        sender.sender(),
        &sender.service_id(),
        &mailbox,
        &mailbox_did,
        sent_at,
        sent_at,
    );
    let result = check_with(&proof, &receiver, &mailbox_did, sent_at, sent_at, &EmptyRevocations);
    let code = refused_code(result, sent_at);
    assert_eq!(code, RejectCode::BadCertificate);
}

#[test]
fn an_old_or_future_send_time_is_refused_at_the_stored_time() {
    let sender = Member::new(30 * DAY);
    let receiver = Member::new(CERT_LIFE_SECS);
    let mailbox = Identity::generate().unwrap();
    let mailbox_did = substrate::derive_did_key(&mailbox.public_key());
    let content = content();
    let destination = receiver.service_id();
    let sent_at = sender.cert.issued_at_secs + 10;

    let stored_at = sent_at + 7 * DAY + DAY + 1;
    let proof = build_proof(
        &content,
        receiver.recipient(&destination),
        sender.sender(),
        &sender.service_id(),
        &mailbox,
        &mailbox_did,
        sent_at,
        stored_at,
    );
    let result =
        check_with(&proof, &receiver, &mailbox_did, stored_at, stored_at, &EmptyRevocations);
    assert_eq!(refused_code(result, stored_at), RejectCode::TooOld);

    let stored_at = sent_at + 10;
    let future_sent = stored_at + DAY + 1;
    let proof = build_proof(
        &content,
        receiver.recipient(&destination),
        sender.sender(),
        &sender.service_id(),
        &mailbox,
        &mailbox_did,
        future_sent,
        stored_at,
    );
    let result =
        check_with(&proof, &receiver, &mailbox_did, stored_at, stored_at, &EmptyRevocations);
    assert_eq!(refused_code(result, stored_at), RejectCode::FromFuture);
}

pub(super) fn check_with(
    proof: &DepositProof,
    receiver: &Member,
    mailbox_did: &str,
    stored_at: u64,
    now: u64,
    revocations: &dyn RevocationSource,
) -> Result<CheckedDeposit, DepositProofError> {
    proof.check(
        ReceiverMailbox {
            destination: &proof.destination,
            mailbox: mailbox_did,
            key: &receiver.mailbox_public,
            signed_at_secs: stored_at.saturating_sub(10),
            not_after_secs: stored_at + DAY,
        },
        ExpectedCall { interface: "conversation", method: "deliver" },
        revocations,
        now,
    )
}

fn refused_code(result: Result<CheckedDeposit, DepositProofError>, stored_at: u64) -> RejectCode {
    match result {
        Err(DepositProofError::Message(OpenError::Refused(refused))) => refused.code,
        other => panic!("expected a refused message at {stored_at}, got {other:?}"),
    }
}
