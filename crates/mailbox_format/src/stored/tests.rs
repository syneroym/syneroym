use sha2::{Digest, Sha256};
use syneroym_identity::{Identity, substrate};

use crate::{
    DepositId, OpenPolicy, Receipt, ReceiptError, RejectCode, StoredFacts, open,
    test_support::{CERT_LIFE_SECS, Member, seal_between},
};

struct Fixture {
    facts: StoredFacts,
    at_secs: u64,
    receipt: Receipt,
}

fn fixture() -> Fixture {
    let (sender, receiver) = (Member::new(CERT_LIFE_SECS), Member::new(CERT_LIFE_SECS));
    let (sealed, now) = seal_between(&sender, &receiver);
    let mailbox = Identity::generate().unwrap();
    let mailbox_did = substrate::derive_did_key(&mailbox.public_key());
    let facts = StoredFacts::for_deposit(&mailbox_did, &sender.service_id(), &sealed.deposit);
    let receipt = Receipt::sign_stored(&mailbox, &facts, now).unwrap();
    Fixture { facts, at_secs: now, receipt }
}

fn changed(facts: &StoredFacts, change: impl FnOnce(&mut StoredFacts)) -> StoredFacts {
    let mut copy = facts.clone();
    change(&mut copy);
    copy
}

#[test]
fn a_signed_stored_receipt_verifies_with_the_same_facts() {
    let f = fixture();
    assert_eq!(f.receipt.verify_stored(&f.facts), Ok(f.at_secs));
}

#[test]
fn every_changed_fact_gives_bad_signature() {
    let f = fixture();
    let other_did = substrate::derive_did_key(&Identity::generate().unwrap().public_key());
    let changes: [(&str, StoredFacts); 6] = [
        ("mailbox", changed(&f.facts, |v| v.mailbox = other_did.clone())),
        ("destination", changed(&f.facts, |v| v.destination = other_did.clone())),
        ("sender", changed(&f.facts, |v| v.sender = other_did.clone())),
        ("deposit id", changed(&f.facts, |v| v.deposit_id = DepositId::random().unwrap())),
        ("sealed hash", changed(&f.facts, |v| v.sealed_hash = [0u8; 32])),
        ("time-to-live", changed(&f.facts, |v| v.ttl_secs += 1)),
    ];
    for (name, facts) in changes {
        assert_eq!(f.receipt.verify_stored(&facts), Err(ReceiptError::BadSignature), "{name}");
    }
}

#[test]
fn a_changed_time_in_the_receipt_gives_bad_signature() {
    let f = fixture();
    let Receipt::Stored { proof, .. } = f.receipt else { panic!("not stored") };
    let changed = Receipt::Stored { at_secs: f.at_secs + 1, proof };
    assert_eq!(changed.verify_stored(&f.facts), Err(ReceiptError::BadSignature));
}

#[test]
fn an_unsigned_stored_receipt_and_other_states_are_refused() {
    let f = fixture();
    assert_eq!(
        Receipt::Stored { at_secs: f.at_secs, proof: None }.verify_stored(&f.facts),
        Err(ReceiptError::Unsigned)
    );
    let (sender, receiver) = (Member::new(CERT_LIFE_SECS), Member::new(CERT_LIFE_SECS));
    let (sealed, now) = seal_between(&sender, &receiver);
    let opened = open(
        &receiver.mailbox,
        &receiver.service_id(),
        &sealed.deposit.deposit_id,
        &sealed.deposit.sealed,
        OpenPolicy::default(),
        now,
    )
    .unwrap();
    let delivered = opened.sign_delivered(&receiver.instance, &receiver.cert, now).unwrap();
    for receipt in [
        Receipt::Expired { at_secs: f.at_secs },
        Receipt::Unknown,
        Receipt::unsigned_rejection(RejectCode::TooOld, f.at_secs),
        delivered,
    ] {
        assert_eq!(receipt.verify_stored(&f.facts), Err(ReceiptError::NotStored));
    }
}

#[test]
fn signing_with_another_key_than_the_mailbox_did_is_refused() {
    let f = fixture();
    let other = Identity::generate().unwrap();
    assert_eq!(
        Receipt::sign_stored(&other, &f.facts, f.at_secs),
        Err(ReceiptError::SignerMismatch)
    );
}

#[test]
fn an_unsigned_stored_receipt_serializes_as_before_and_a_signed_one_round_trips() {
    let unsigned = Receipt::Stored { at_secs: 5, proof: None };
    assert_eq!(serde_json::to_string(&unsigned).unwrap(), r#"{"state":"stored","at_secs":5}"#);

    let f = fixture();
    let json = serde_json::to_string(&f.receipt).unwrap();
    assert!(json.contains("\"proof\""));
    let parsed: Receipt = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed, f.receipt);
    assert_eq!(parsed.verify_stored(&f.facts), Ok(f.at_secs));
}

#[test]
fn the_facts_hash_the_raw_sealed_bytes_not_the_base64_text() {
    let (sender, receiver) = (Member::new(CERT_LIFE_SECS), Member::new(CERT_LIFE_SECS));
    let (sealed, _) = seal_between(&sender, &receiver);
    let facts = StoredFacts::for_deposit("did:key:zMailbox", &sender.service_id(), &sealed.deposit);
    assert_eq!(facts.sealed_hash, Sha256::digest(sealed.deposit.sealed.as_slice()).as_slice());
    let text_hash = Sha256::digest(String::from(sealed.deposit.sealed.clone()).as_bytes());
    assert_ne!(facts.sealed_hash, text_hash.as_slice());

    // The facts carry the rest of the deposit unchanged.
    assert_eq!(facts.destination, receiver.service_id());
    assert_eq!(facts.deposit_id, sealed.deposit.deposit_id);
    assert_eq!(facts.ttl_secs, sealed.deposit.ttl_secs);
}
