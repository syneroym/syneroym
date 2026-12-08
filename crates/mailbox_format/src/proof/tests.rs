use syneroym_identity::{
    DelegationCertificate, Identity, delegation::SCOPE_SERVICE_INSTANCE, substrate,
};
use syneroym_signed_record::{EmptyRevocations, RevocationSource, RevocationStatus};

use crate::{
    CheckedDeposit, DEPOSIT_PROOF_VERSION, Deposit, DepositId, DepositProof, DepositProofError,
    ExpectedCall, MAX_CLOCK_SKEW_SECS, MessageContent, OpenPolicy, OpenedMessage, Plaintext,
    Receipt, ReceiptError, ReceiverMailbox, Recipient, RejectCode, SealSeed, SealedBytes, Sender,
    SignedOutcome, StoredFacts, crypto,
    error::OpenError,
    message::{seal_seeded_with, verify_message},
    open,
    seed::MAX_PLAINTEXT_BYTES,
    test_support::{CERT_LIFE_SECS, Member, TTL_SECS, common_now, content, seal_between},
};

mod revocation;

const DAY: u64 = 24 * 3600;

/// Builds a proof for `content`, sealed with `seed` at `sent_at`, and signed
/// by `mailbox` as stored at `stored_at`. `sender_master` is the depositor
/// the mailbox checked, which may differ from the certificate's master in a
/// test that wants a message from another master.
#[expect(clippy::too_many_arguments, reason = "a fixture builder that mirrors the proof's inputs")]
fn build_proof(
    content: &MessageContent,
    recipient: Recipient<'_>,
    sender: Sender<'_>,
    sender_master: &str,
    mailbox: &Identity,
    mailbox_did: &str,
    sent_at: u64,
    stored_at: u64,
) -> DepositProof {
    let deposit_id = DepositId::random().unwrap();
    let seed = SealSeed::from_bytes([5u8; 32]);
    let sealed =
        seal_seeded_with(content, recipient, sender, deposit_id, seed.clone(), TTL_SECS, sent_at)
            .unwrap();
    let facts = StoredFacts::for_deposit(mailbox_did, sender_master, &sealed.sealed.deposit);
    let stored_receipt = Receipt::sign_stored(mailbox, &facts, stored_at).unwrap();
    DepositProof {
        proof_version: DEPOSIT_PROOF_VERSION,
        receiver_record: "{}".to_string(),
        destination: sealed.sealed.deposit.destination.clone(),
        sender: sender_master.to_string(),
        deposit_id,
        ttl_secs: TTL_SECS,
        seal_seed: seed,
        plaintext: sealed.plaintext,
        stored_receipt,
        final_receipt: None,
    }
}

pub(super) struct Fixture {
    pub sender: Member,
    pub receiver: Member,
    pub mailbox: Identity,
    pub mailbox_did: String,
    pub content: MessageContent,
    pub proof: DepositProof,
    pub facts: StoredFacts,
    pub sent_at: u64,
    pub stored_at: u64,
}

impl Fixture {
    pub(super) fn new() -> Self {
        let sender = Member::new(CERT_LIFE_SECS);
        let receiver = Member::new(CERT_LIFE_SECS);
        let mailbox = Identity::generate().unwrap();
        let mailbox_did = substrate::derive_did_key(&mailbox.public_key());
        let content = content();
        let sent_at = common_now(&[&sender, &receiver]);
        let stored_at = sent_at + 10;
        let destination = receiver.service_id();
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
        let sealed = crypto::seal_to_seeded(
            receiver.mailbox_public.as_bytes(),
            proof.plaintext.as_slice(),
            &proof.seal_seed,
        )
        .unwrap();
        let deposit = Deposit {
            destination: proof.destination.clone(),
            deposit_id: proof.deposit_id,
            ttl_secs: proof.ttl_secs,
            sealed: SealedBytes::new(sealed),
        };
        let facts = StoredFacts::for_deposit(&mailbox_did, &proof.sender, &deposit);
        Self { sender, receiver, mailbox, mailbox_did, content, proof, facts, sent_at, stored_at }
    }

    pub(super) fn receiver_mailbox(&self) -> ReceiverMailbox<'_> {
        self.receiver_mailbox_at(self.stored_at.saturating_sub(10), self.stored_at + DAY)
    }

    pub(super) fn receiver_mailbox_at(
        &self,
        signed_at_secs: u64,
        not_after_secs: u64,
    ) -> ReceiverMailbox<'_> {
        ReceiverMailbox {
            destination: &self.proof.destination,
            mailbox: &self.mailbox_did,
            key: &self.receiver.mailbox_public,
            signed_at_secs,
            not_after_secs,
        }
    }

    pub(super) fn call(&self) -> ExpectedCall<'_> {
        ExpectedCall { interface: &self.content.interface, method: &self.content.method }
    }

    pub(super) fn check(
        &self,
        revocations: &dyn RevocationSource,
        now_secs: u64,
    ) -> Result<CheckedDeposit, DepositProofError> {
        self.proof.check(self.receiver_mailbox(), self.call(), revocations, now_secs)
    }

    pub(super) fn opened(&self) -> OpenedMessage {
        verify_message(
            &self.proof.plaintext,
            &self.proof.destination,
            &self.proof.deposit_id,
            self.stored_at,
        )
        .unwrap()
    }

    pub(super) fn delivered_final(&self, at_secs: u64) -> Receipt {
        self.opened().sign_delivered(&self.receiver.instance, &self.receiver.cert, at_secs).unwrap()
    }

    pub(super) fn with_final(&self, receipt: Receipt) -> DepositProof {
        let mut proof = self.proof.clone();
        proof.final_receipt = Some(receipt);
        proof
    }
}

#[test]
fn a_valid_proof_passes_with_an_unknown_sender_status() {
    let f = Fixture::new();
    let checked = f.check(&EmptyRevocations, f.stored_at).unwrap();
    assert_eq!(checked.sender_key_status, RevocationStatus::Unknown);
    assert_eq!(checked.stored_at_secs, f.stored_at);
    assert_eq!(checked.message.deposit_id, f.proof.deposit_id);
    assert_eq!(checked.message.sender_master_did(), f.proof.sender);
    assert!(checked.final_outcome.is_none());
}

#[test]
fn one_changed_fact_gives_not_stored() {
    let f = Fixture::new();
    let not_stored = |proof: DepositProof, receiver: ReceiverMailbox<'_>| {
        let result = proof.check(receiver, f.call(), &EmptyRevocations, f.stored_at);
        assert_eq!(result, Err(DepositProofError::NotStored(ReceiptError::BadSignature)));
    };

    let mut p = f.proof.clone();
    p.plaintext = Plaintext::from_bytes(b"another plaintext".to_vec()).unwrap();
    not_stored(p, f.receiver_mailbox());

    let mut p = f.proof.clone();
    p.seal_seed = SealSeed::from_bytes([6u8; 32]);
    not_stored(p, f.receiver_mailbox());

    let mut p = f.proof.clone();
    let changed_destination =
        substrate::derive_did_key(&Identity::generate().unwrap().public_key());
    p.destination = changed_destination.clone();
    let receiver = ReceiverMailbox { destination: &changed_destination, ..f.receiver_mailbox() };
    not_stored(p, receiver);

    let mut p = f.proof.clone();
    p.sender = substrate::derive_did_key(&Identity::generate().unwrap().public_key());
    not_stored(p, f.receiver_mailbox());

    let mut p = f.proof.clone();
    p.deposit_id = DepositId::random().unwrap();
    not_stored(p, f.receiver_mailbox());

    let mut p = f.proof.clone();
    p.ttl_secs += 1;
    not_stored(p, f.receiver_mailbox());

    let mut p = f.proof.clone();
    let Receipt::Stored { proof, .. } = p.stored_receipt else { panic!("not stored") };
    p.stored_receipt = Receipt::Stored { at_secs: f.stored_at + 1, proof };
    not_stored(p, f.receiver_mailbox());
}

#[test]
fn the_stored_receipt_must_be_a_signed_stored() {
    let f = Fixture::new();
    for receipt in [
        Receipt::Expired { at_secs: f.stored_at },
        Receipt::Unknown,
        f.delivered_final(f.stored_at),
    ] {
        let mut p = f.proof.clone();
        p.stored_receipt = receipt;
        let result = p.check(f.receiver_mailbox(), f.call(), &EmptyRevocations, f.stored_at);
        assert_eq!(result, Err(DepositProofError::NotStored(ReceiptError::NotStored)));
    }

    let mut p = f.proof.clone();
    p.stored_receipt = Receipt::Stored { at_secs: f.stored_at, proof: None };
    let result = p.check(f.receiver_mailbox(), f.call(), &EmptyRevocations, f.stored_at);
    assert_eq!(result, Err(DepositProofError::NotStored(ReceiptError::Unsigned)));
}

#[test]
fn another_mailbox_key_mailbox_or_record_destination_is_refused() {
    let f = Fixture::new();
    let other = Member::new(CERT_LIFE_SECS);

    let other_did = other.service_id();
    let receiver = ReceiverMailbox { destination: &other_did, ..f.receiver_mailbox() };
    let result = f.proof.check(receiver, f.call(), &EmptyRevocations, f.stored_at);
    assert_eq!(result, Err(DepositProofError::WrongDestination));

    let receiver = ReceiverMailbox { key: &other.mailbox_public, ..f.receiver_mailbox() };
    let result = f.proof.check(receiver, f.call(), &EmptyRevocations, f.stored_at);
    assert_eq!(result, Err(DepositProofError::NotStored(ReceiptError::BadSignature)));

    let receiver = ReceiverMailbox { mailbox: "did:key:zOther", ..f.receiver_mailbox() };
    let result = f.proof.check(receiver, f.call(), &EmptyRevocations, f.stored_at);
    assert_eq!(result, Err(DepositProofError::NotStored(ReceiptError::BadSignature)));
}

#[test]
fn an_unsupported_version_and_an_unknown_json_field_are_refused() {
    let f = Fixture::new();
    let mut p = f.proof.clone();
    p.proof_version = 2;
    assert_eq!(
        p.check(f.receiver_mailbox(), f.call(), &EmptyRevocations, f.stored_at),
        Err(DepositProofError::UnsupportedVersion(2))
    );

    let mut value = serde_json::to_value(&f.proof).unwrap();
    assert!(serde_json::from_value::<DepositProof>(value.clone()).is_ok());
    value["added_by_a_newer_version"] = serde_json::json!(1);
    assert!(serde_json::from_value::<DepositProof>(value).is_err());
}

#[test]
fn a_proof_with_the_largest_plaintext_verifies() {
    let sender = Member::new(CERT_LIFE_SECS);
    let receiver = Member::new(CERT_LIFE_SECS);
    let mailbox = Identity::generate().unwrap();
    let mailbox_did = substrate::derive_did_key(&mailbox.public_key());
    let sent_at = common_now(&[&sender, &receiver]);
    let stored_at = sent_at + 10;
    let destination = receiver.service_id();
    let seed = SealSeed::from_bytes([5u8; 32]);

    let base = MessageContent { idempotency_key: String::new(), ..content() };
    let sealed = seal_seeded_with(
        &base,
        receiver.recipient(&destination),
        sender.sender(),
        DepositId::random().unwrap(),
        seed.clone(),
        TTL_SECS,
        sent_at,
    )
    .unwrap();
    let need = MAX_PLAINTEXT_BYTES - sealed.plaintext.len();
    let big = MessageContent { idempotency_key: "x".repeat(need), ..content() };
    let sealed = seal_seeded_with(
        &big,
        receiver.recipient(&destination),
        sender.sender(),
        DepositId::random().unwrap(),
        seed.clone(),
        TTL_SECS,
        sent_at,
    )
    .unwrap();
    assert_eq!(sealed.plaintext.len(), MAX_PLAINTEXT_BYTES);

    let facts =
        StoredFacts::for_deposit(&mailbox_did, &sender.service_id(), &sealed.sealed.deposit);
    let proof = DepositProof {
        proof_version: DEPOSIT_PROOF_VERSION,
        receiver_record: "{}".to_string(),
        destination,
        sender: sender.service_id(),
        deposit_id: sealed.sealed.deposit.deposit_id,
        ttl_secs: TTL_SECS,
        seal_seed: seed,
        plaintext: sealed.plaintext,
        stored_receipt: Receipt::sign_stored(&mailbox, &facts, stored_at).unwrap(),
        final_receipt: None,
    };
    let receiver = ReceiverMailbox {
        destination: &proof.destination,
        mailbox: &mailbox_did,
        key: &receiver.mailbox_public,
        signed_at_secs: stored_at - 10,
        not_after_secs: stored_at + DAY,
    };
    let call = ExpectedCall { interface: &big.interface, method: &big.method };
    assert!(proof.check(receiver, call, &EmptyRevocations, stored_at).is_ok());
}

#[test]
fn two_receipts_for_the_same_facts_with_different_times_each_verify() {
    let f = Fixture::new();
    let second = Receipt::sign_stored(&f.mailbox, &f.facts, f.stored_at + 1).unwrap();
    let mut p = f.proof.clone();
    p.stored_receipt = second;
    assert!(p.check(f.receiver_mailbox(), f.call(), &EmptyRevocations, f.stored_at + 1).is_ok());
    assert!(f.check(&EmptyRevocations, f.stored_at).is_ok());
}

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

fn check_with(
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

#[test]
fn another_call_or_another_sender_is_refused() {
    let f = Fixture::new();
    for call in [
        ExpectedCall { interface: "other", method: "deliver" },
        ExpectedCall { interface: "conversation", method: "other" },
    ] {
        let result = f.proof.check(f.receiver_mailbox(), call, &EmptyRevocations, f.stored_at);
        assert!(matches!(result, Err(DepositProofError::WrongCall { .. })));
    }

    // The message's certificate names another master than the proof's
    // sender, so the statement the mailbox signed and the message disagree.
    let other = Member::new(CERT_LIFE_SECS);
    let swapped = DelegationCertificate::issue(
        &other.master,
        f.sender.instance.public_key(),
        CERT_LIFE_SECS,
        SCOPE_SERVICE_INSTANCE.to_string(),
    )
    .unwrap();
    let destination = f.receiver.service_id();
    let proof = build_proof(
        &f.content,
        f.receiver.recipient(&destination),
        Sender { instance: &f.sender.instance, certificate: &swapped },
        &f.proof.sender,
        &f.mailbox,
        &f.mailbox_did,
        f.sent_at,
        f.stored_at,
    );
    let result = check_with(
        &proof,
        &f.receiver,
        &f.mailbox_did,
        f.stored_at,
        f.stored_at,
        &EmptyRevocations,
    );
    assert_eq!(result, Err(DepositProofError::WrongSender));
}

#[test]
fn a_final_receipt_is_reported_and_a_bad_one_is_ignored() {
    let f = Fixture::new();
    let delivered = f.delivered_final(f.stored_at);
    let proof = f.with_final(delivered.clone());
    let checked =
        proof.check(f.receiver_mailbox(), f.call(), &EmptyRevocations, f.stored_at).unwrap();
    let final_outcome = checked.final_outcome.unwrap();
    assert_eq!(final_outcome.outcome, SignedOutcome::Delivered);
    assert_eq!(final_outcome.key_status, RevocationStatus::Unknown);

    let signed_rejected = f
        .opened()
        .sign_rejection(&f.receiver.instance, &f.receiver.cert, RejectCode::Revoked, f.stored_at)
        .unwrap();
    let checked = f
        .with_final(signed_rejected)
        .check(f.receiver_mailbox(), f.call(), &EmptyRevocations, f.stored_at)
        .unwrap();
    assert_eq!(
        checked.final_outcome.unwrap().outcome,
        SignedOutcome::Rejected(RejectCode::Revoked)
    );

    // A delivered receipt for another message, and an unsigned rejection,
    // do not count; the proof itself still passes.
    let (other_sender, other_receiver) = (Member::new(CERT_LIFE_SECS), Member::new(CERT_LIFE_SECS));
    let (other_sealed, _) = seal_between(&other_sender, &other_receiver);
    let other_opened = open(
        &other_receiver.mailbox,
        &other_receiver.service_id(),
        &other_sealed.deposit.deposit_id,
        &other_sealed.deposit.sealed,
        OpenPolicy::default(),
        other_receiver.at(),
    )
    .unwrap();
    let wrong_message = other_opened
        .sign_delivered(&other_receiver.instance, &other_receiver.cert, f.stored_at)
        .unwrap();
    let unsigned = Receipt::unsigned_rejection(RejectCode::CallFailed, f.stored_at);
    for receipt in [wrong_message, unsigned] {
        let checked = f
            .with_final(receipt)
            .check(f.receiver_mailbox(), f.call(), &EmptyRevocations, f.stored_at)
            .unwrap();
        assert!(checked.final_outcome.is_none());
    }
}

#[test]
fn a_future_stored_time_is_refused_even_by_the_skew() {
    let f = Fixture::new();
    let now = f.stored_at - MAX_CLOCK_SKEW_SECS - 1;
    assert_eq!(f.check(&EmptyRevocations, now), Err(DepositProofError::StoredInFuture));
}
