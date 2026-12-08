use super::super::*;
use crate::test_support::{CERT_LIFE_SECS, Member, TTL_SECS, content, seal_between};

const DAY: u64 = 24 * 3600;

fn plaintext_of(receiver: &Member, sealed: &Sealed) -> Plaintext {
    let bytes =
        crypto::open_with(receiver.mailbox.seed(), sealed.deposit.sealed.as_slice()).unwrap();
    Plaintext::from_bytes(bytes).unwrap()
}

/// The code of a message the open check refused.
fn refused_code(result: Result<OpenedMessage, OpenError>) -> RejectCode {
    match result {
        Err(OpenError::Refused(refused)) => refused.code,
        other => panic!("expected a refused message, got {other:?}"),
    }
}

#[test]
fn a_normal_seal_verifies_to_the_same_opened_message() {
    let (sender, receiver) = (Member::new(CERT_LIFE_SECS), Member::new(CERT_LIFE_SECS));
    let (sealed, now) = seal_between(&sender, &receiver);
    let destination = receiver.service_id();
    let plaintext = plaintext_of(&receiver, &sealed);

    let verified =
        verify_message(&plaintext, &destination, &sealed.deposit.deposit_id, now).unwrap();
    let opened = open(
        &receiver.mailbox,
        &destination,
        &sealed.deposit.deposit_id,
        &sealed.deposit.sealed,
        OpenPolicy::default(),
        now,
    )
    .unwrap();
    assert_eq!(verified, opened);
    assert_eq!(verified.content, content());
    assert_eq!(verified.sender_master_did(), sender.service_id());
}

#[test]
fn another_destination_or_deposit_id_gives_bad_signature() {
    let (sender, receiver, other) =
        (Member::new(CERT_LIFE_SECS), Member::new(CERT_LIFE_SECS), Member::new(CERT_LIFE_SECS));
    let (sealed, now) = seal_between(&sender, &receiver);
    let plaintext = plaintext_of(&receiver, &sealed);

    let destination = receiver.service_id();
    assert_eq!(
        verify_message(&plaintext, &other.service_id(), &sealed.deposit.deposit_id, now),
        Err(OpenError::BadSignature)
    );
    let other_id = DepositId::random().unwrap();
    assert_eq!(
        verify_message(&plaintext, &destination, &other_id, now),
        Err(OpenError::BadSignature)
    );
}

#[test]
fn an_old_or_future_send_time_is_refused() {
    let (sender, receiver) = (Member::new(CERT_LIFE_SECS), Member::new(CERT_LIFE_SECS));
    let (sealed, sent_at) = seal_between(&sender, &receiver);
    let destination = receiver.service_id();
    let plaintext = plaintext_of(&receiver, &sealed);
    let limit = 7 * DAY + DAY;

    assert!(
        verify_message(&plaintext, &destination, &sealed.deposit.deposit_id, sent_at + limit)
            .is_ok()
    );
    let too_old =
        verify_message(&plaintext, &destination, &sealed.deposit.deposit_id, sent_at + limit + 1);
    assert_eq!(refused_code(too_old), RejectCode::TooOld);

    let from_future =
        verify_message(&plaintext, &destination, &sealed.deposit.deposit_id, sent_at - DAY - 1);
    assert_eq!(refused_code(from_future), RejectCode::FromFuture);
}

#[test]
fn a_certificate_not_valid_at_the_send_time_is_refused() {
    let (sender, receiver) = (Member::new(CERT_LIFE_SECS), Member::new(CERT_LIFE_SECS));
    let sent_at = sender.cert.expires_at_secs;
    let destination = receiver.service_id();
    let sealed = seal_unchecked(
        &content(),
        receiver.recipient(&destination),
        sender.sender(),
        DepositId::random().unwrap(),
        TTL_SECS,
        sent_at,
    )
    .unwrap();
    let plaintext = plaintext_of(&receiver, &sealed);

    let result = verify_message(&plaintext, &destination, &sealed.deposit.deposit_id, sent_at);
    assert_eq!(refused_code(result), RejectCode::BadCertificate);
}

#[test]
fn bytes_that_are_not_a_sealed_content_are_malformed() {
    let (sender, receiver) = (Member::new(CERT_LIFE_SECS), Member::new(CERT_LIFE_SECS));
    let (sealed, now) = seal_between(&sender, &receiver);
    let plaintext = Plaintext::from_bytes(b"not a sealed content".to_vec()).unwrap();
    let result =
        verify_message(&plaintext, &receiver.service_id(), &sealed.deposit.deposit_id, now);
    assert!(matches!(result, Err(OpenError::Malformed(_))));
}

#[test]
fn the_same_plaintext_verifies_at_a_time_inside_the_queue_limit() {
    // A message that waited in the mailbox is still checked against its own
    // send time, not the time the verifier runs.
    let (sender, receiver) = (Member::new(CERT_LIFE_SECS), Member::new(CERT_LIFE_SECS));
    let (sealed, now) = seal_between(&sender, &receiver);
    let plaintext = plaintext_of(&receiver, &sealed);
    let stored_at = now + 6 * DAY;
    assert!(
        verify_message(&plaintext, &receiver.service_id(), &sealed.deposit.deposit_id, stored_at)
            .is_ok()
    );
}
