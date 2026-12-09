use syneroym_signed_record::{
    ANCHOR_FRESH_SECS, AnchorRevocations, RevocationReason, RevocationSet, RevocationStatus,
    RevokedKey,
};

use super::{DAY, DepositProofError, Fixture};

fn entry(key: &str, revoked_at: u64, effective_from: u64, reason: RevocationReason) -> RevokedKey {
    RevokedKey::new(key.to_string(), revoked_at, effective_from, reason).unwrap()
}

fn anchor(
    mut set: RevocationSet,
    master: &str,
    entries: Vec<RevokedKey>,
    signed_at: u64,
) -> RevocationSet {
    set.add_anchor(master, AnchorRevocations { entries, signed_at_secs: signed_at });
    set
}

#[test]
fn a_fresh_anchor_that_does_not_list_the_sender_key_is_good() {
    let f = Fixture::new();
    let now = f.stored_at + 100;
    let set = anchor(RevocationSet::new(now), &f.proof.sender, Vec::new(), now);
    let checked = f.check(&set, f.stored_at).unwrap();
    assert_eq!(checked.sender_key_status, RevocationStatus::Good);
}

#[test]
fn a_retired_sender_key_counts_before_its_effective_time() {
    let f = Fixture::new();
    let now = f.stored_at + 100;
    let key = f.opened().sender_instance_did().to_string();
    let after = entry(&key, f.sent_at + DAY, f.sent_at + 1, RevocationReason::Retired);
    let set = anchor(RevocationSet::new(now), &f.proof.sender, vec![after], now);
    assert_eq!(f.check(&set, f.stored_at).unwrap().sender_key_status, RevocationStatus::Good);

    let at = entry(&key, f.sent_at + DAY, f.sent_at, RevocationReason::Retired);
    let set = anchor(RevocationSet::new(now), &f.proof.sender, vec![at], now);
    assert_eq!(
        f.check(&set, f.stored_at),
        Err(DepositProofError::SenderKeyRetired { effective_from_secs: f.sent_at })
    );
}

#[test]
fn a_compromised_sender_key_needs_a_stored_time_before_it() {
    let f = Fixture::new();
    let now = f.stored_at + 100;
    let key = f.opened().sender_instance_did().to_string();
    let after = entry(&key, f.stored_at + DAY, f.stored_at + 1, RevocationReason::Compromised);
    let set = anchor(RevocationSet::new(now), &f.proof.sender, vec![after], now);
    assert_eq!(f.check(&set, f.stored_at).unwrap().sender_key_status, RevocationStatus::Good);

    let at = entry(&key, f.stored_at + DAY, f.stored_at, RevocationReason::Compromised);
    let set = anchor(RevocationSet::new(now), &f.proof.sender, vec![at], now);
    assert_eq!(
        f.check(&set, f.stored_at),
        Err(DepositProofError::SenderKeyCompromised { effective_from_secs: f.stored_at })
    );
}

#[test]
fn another_masters_anchor_has_no_effect_and_a_stale_one_is_unknown() {
    let f = Fixture::new();
    let now = f.stored_at + 100;
    let key = f.opened().sender_instance_did().to_string();
    let other_master = "did:key:zAnotherMaster";
    let listed = entry(&key, now, now, RevocationReason::Compromised);
    let set = anchor(RevocationSet::new(now), &f.proof.sender, Vec::new(), now);
    let set = anchor(set, other_master, vec![listed], now);
    assert_eq!(f.check(&set, f.stored_at).unwrap().sender_key_status, RevocationStatus::Good);

    let stale = now - ANCHOR_FRESH_SECS - 1;
    let set = anchor(RevocationSet::new(now), &f.proof.sender, Vec::new(), stale);
    assert_eq!(f.check(&set, f.stored_at).unwrap().sender_key_status, RevocationStatus::Unknown);
}

#[test]
fn a_final_receipt_key_is_checked_against_the_destination_master() {
    let f = Fixture::new();
    let now = f.stored_at + 100;
    let receipt_at = f.stored_at;
    let receipt = f.delivered_final(receipt_at);
    let proof = f.with_final(receipt);
    let key = f.receiver.cert.temporary_did.clone();
    let check = |set: &RevocationSet| {
        proof.check(f.receiver_mailbox(), f.call(), set, now).unwrap().final_outcome
    };

    let unlisted = anchor(RevocationSet::new(now), &f.proof.destination, Vec::new(), now);
    let outcome = check(&unlisted).unwrap();
    assert_eq!(outcome.key_status, RevocationStatus::Good);

    let stale = now - ANCHOR_FRESH_SECS - 1;
    let stale_set = anchor(RevocationSet::new(now), &f.proof.destination, Vec::new(), stale);
    assert_eq!(check(&stale_set).unwrap().key_status, RevocationStatus::Unknown);

    let retired_after = entry(&key, receipt_at + DAY, receipt_at + 1, RevocationReason::Retired);
    let set = anchor(RevocationSet::new(now), &f.proof.destination, vec![retired_after], now);
    assert_eq!(check(&set).unwrap().key_status, RevocationStatus::Good);

    let retired_at = entry(&key, receipt_at + DAY, receipt_at, RevocationReason::Retired);
    let set = anchor(RevocationSet::new(now), &f.proof.destination, vec![retired_at], now);
    assert!(check(&set).is_none(), "a retired key at the receipt time does not count");

    let compromised = entry(&key, receipt_at + DAY, receipt_at + 1, RevocationReason::Compromised);
    let set = anchor(RevocationSet::new(now), &f.proof.destination, vec![compromised], now);
    assert!(check(&set).is_none(), "a compromised key never counts");

    // The proof itself still passes when the final receipt is dropped.
    let checked = proof.check(f.receiver_mailbox(), f.call(), &set, now).unwrap();
    assert!(checked.final_outcome.is_none());
}
