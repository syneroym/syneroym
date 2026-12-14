use serde_json::json;
use syneroym_identity::{Identity, substrate};

use crate::{
    envelope::{Envelope, RecordDraft},
    revocation::{
        ANCHOR_FRESH_SECS, AnchorRevocations, Countersign, KeyCheck, RevocationReason,
        RevocationSet, RevocationSource, RevokedKey, RevokedKeyError,
    },
    verify::{RevocationStatus, VerifiedRecord, VerifyError, VerifyOptions, verify},
};

fn identity() -> (Identity, String) {
    let key = Identity::generate().unwrap();
    let did = substrate::derive_did_key(&key.public_key());
    (key, did)
}

fn signed_record(key: &Identity, issuer: &str, issued_at_secs: u64) -> Envelope {
    let draft = RecordDraft {
        version: 1,
        record_type: "test".to_string(),
        subject: "subject".to_string(),
        payload: json!({"value": 1}),
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut env, bytes) =
        Envelope::unsigned(draft, issuer.to_string(), None, issued_at_secs).unwrap();
    env.attach_signature(z32::encode(&key.sign(&bytes).to_bytes())).unwrap();
    env
}

fn anchor(entries: Vec<RevokedKey>, signed_at_secs: u64) -> AnchorRevocations {
    AnchorRevocations { entries, signed_at_secs }
}

fn clean_anchor(now_secs: u64) -> AnchorRevocations {
    anchor(vec![], now_secs)
}

fn verified_clean_record(
    key: &Identity,
    did: &str,
    issued_at_secs: u64,
    now_secs: u64,
) -> VerifiedRecord {
    let env = signed_record(key, did, issued_at_secs);
    let mut set = RevocationSet::new(now_secs);
    set.add_anchor(did, clean_anchor(now_secs));
    verify(&env, &VerifyOptions::new(now_secs).with_revocations(&set)).unwrap()
}

fn countersign(key: &Identity, did: &str, at_secs: u64, names: &str) -> Countersign {
    let verified = verified_clean_record(key, did, at_secs, at_secs + 10_000);
    Countersign::from_verified(&verified, names).expect("clean record gives a countersign")
}

fn retired(key: &str, effective_from_secs: u64) -> RevokedKey {
    RevokedKey::new(key.to_string(), 2_000, effective_from_secs, RevocationReason::Retired).unwrap()
}

fn compromised(key: &str, effective_from_secs: u64) -> RevokedKey {
    RevokedKey::new(key.to_string(), 2_000, effective_from_secs, RevocationReason::Compromised)
        .unwrap()
}

#[test]
fn a_revoked_key_entry_refuses_a_time_after_it_was_written() {
    assert!(matches!(
        RevokedKey::new("did:key:k".into(), 1_000, 1_001, RevocationReason::Retired),
        Err(RevokedKeyError::EffectiveAfterRevoked { .. })
    ));
    assert!(
        RevokedKey::new("did:key:k".into(), 1_000, 1_000, RevocationReason::Compromised).is_ok()
    );
}

#[test]
fn a_revoked_key_entry_round_trips_in_its_array_form() {
    let retired = revoked_entry(RevocationReason::Retired);
    let compromised = revoked_entry(RevocationReason::Compromised);
    for entry in [retired, compromised] {
        let json = serde_json::to_string(&entry).unwrap();
        let parsed: RevokedKey = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, entry);
    }
    assert_eq!(
        serde_json::to_string(&revoked_entry(RevocationReason::Compromised)).unwrap(),
        r#"["did:key:abc",2000,1500,"compromised"]"#
    );
}

fn revoked_entry(reason: RevocationReason) -> RevokedKey {
    RevokedKey {
        key: "did:key:abc".to_string(),
        revoked_at_secs: 2_000,
        effective_from_secs: 1_500,
        reason,
    }
}

#[test]
fn a_leniently_parsed_entry_uses_the_smaller_time_and_an_unknown_reason_fails() {
    let parsed: RevokedKey =
        serde_json::from_str(r#"["did:key:abc",2000,3000,"retired"]"#).unwrap();
    assert_eq!(parsed.effective_from(), 2_000);

    assert!(serde_json::from_str::<RevokedKey>(r#"["did:key:abc",2000,2000,"lost"]"#).is_err());
}

#[test]
fn a_source_names_the_master_and_returns_the_strictest_entry() {
    let now = 10_000_000;
    let key = "did:key:k".to_string();
    let other = "did:key:other".to_string();

    let mut set = RevocationSet::new(now);
    set.add_anchor("did:key:master", anchor(vec![retired(&key, 1_000)], now));
    assert!(matches!(
        set.check_key("did:key:master", &key),
        KeyCheck::Listed(entry) if entry.reason == RevocationReason::Retired
    ));

    let mut old = RevocationSet::new(now);
    old.add_anchor("did:key:master", anchor(vec![retired(&key, 1_000)], now - 30 * 86_400));
    assert!(matches!(old.check_key("did:key:master", &key), KeyCheck::Listed(_)));

    let mut fresh = RevocationSet::new(now);
    fresh.add_anchor("did:key:master", anchor(vec![], now));
    assert_eq!(fresh.check_key("did:key:master", &key), KeyCheck::NotListed);

    let mut stale = RevocationSet::new(now);
    stale.add_anchor("did:key:master", anchor(vec![], now - ANCHOR_FRESH_SECS - 1));
    assert_eq!(stale.check_key("did:key:master", &key), KeyCheck::Unknown);

    assert_eq!(fresh.check_key("did:key:absent", &key), KeyCheck::Unknown);

    let mut elsewhere = RevocationSet::new(now);
    elsewhere.add_anchor("did:key:master", anchor(vec![], now));
    elsewhere.add_anchor(&other, anchor(vec![compromised(&key, 1_000)], now));
    assert_eq!(elsewhere.check_key("did:key:master", &key), KeyCheck::NotListed);

    let mut duplicated = RevocationSet::new(now);
    duplicated.add_anchor(
        "did:key:master",
        anchor(vec![retired(&key, 500), compromised(&key, 1_500)], now),
    );
    assert!(matches!(
        duplicated.check_key("did:key:master", &key),
        KeyCheck::Listed(entry)
            if entry.reason == RevocationReason::Compromised && entry.effective_from() == 1_500
    ));

    let mut two_retired = RevocationSet::new(now);
    two_retired
        .add_anchor("did:key:master", anchor(vec![retired(&key, 1_500), retired(&key, 500)], now));
    assert!(matches!(
        two_retired.check_key("did:key:master", &key),
        KeyCheck::Listed(entry) if entry.effective_from() == 500
    ));
}

#[test]
fn a_retired_key_checks_the_signer_written_time_against_the_effective_time() {
    let now = 5_000;
    let (key, did) = identity();
    let mut set = RevocationSet::new(now);
    set.add_anchor(&did, anchor(vec![retired(&did, 1_000)], now));
    let env = signed_record(&key, &did, 999);
    let opts = VerifyOptions::new(now).with_revocations(&set);
    assert_eq!(verify(&env, &opts).unwrap().revocation_status, RevocationStatus::Good);

    for at in [1_000, 1_001] {
        let env = signed_record(&key, &did, at);
        assert!(matches!(
            verify(&env, &opts),
            Err(VerifyError::KeyRetired { effective_from_secs: 1_000, .. })
        ));
    }

    let (other_key, other_did) = identity();
    let env = signed_record(&key, &did, 1_000);
    let record_id = env.record_id().unwrap();
    let counter = countersign(&other_key, &other_did, 999, &record_id);
    let countersigns = [counter];
    let opts = VerifyOptions::new(now).with_revocations(&set).with_countersigns(&countersigns);
    assert!(matches!(
        verify(&env, &opts),
        Err(VerifyError::KeyRetired { effective_from_secs: 1_000, .. })
    ));
}

#[test]
fn a_compromised_key_needs_a_countersign_dated_before_the_effective_time() {
    let now = 5_000;
    let (key, did) = identity();
    let mut set = RevocationSet::new(now);
    set.add_anchor(&did, anchor(vec![compromised(&did, 1_000)], now));
    let (other_key, other_did) = identity();
    let env = signed_record(&key, &did, 500);
    let record_id = env.record_id().unwrap();

    let saving = countersign(&other_key, &other_did, 999, &record_id);
    let countersigns = [saving];
    let opts = VerifyOptions::new(now).with_revocations(&set).with_countersigns(&countersigns);
    let saved = verify(&env, &opts).unwrap();
    assert_eq!(saved.revocation_status, RevocationStatus::Good);
    assert!(saved.countersigned_by.is_some());

    for at in [1_000, 1_001] {
        let late = countersign(&other_key, &other_did, at, &record_id);
        let countersigns = [late];
        let opts = VerifyOptions::new(now).with_revocations(&set).with_countersigns(&countersigns);
        assert!(matches!(
            verify(&env, &opts),
            Err(VerifyError::KeyCompromised { effective_from_secs: 1_000, .. })
        ));
    }

    let same_master = countersign(&key, &did, 999, &record_id);
    let countersigns = [same_master];
    let opts = VerifyOptions::new(now).with_revocations(&set).with_countersigns(&countersigns);
    assert!(matches!(verify(&env, &opts), Err(VerifyError::KeyCompromised { .. })));

    let other_record = countersign(&other_key, &other_did, 999, "rec:other");
    let countersigns = [other_record];
    let opts = VerifyOptions::new(now).with_revocations(&set).with_countersigns(&countersigns);
    assert!(matches!(verify(&env, &opts), Err(VerifyError::KeyCompromised { .. })));

    let opts = VerifyOptions::new(now).with_revocations(&set);
    assert!(matches!(verify(&env, &opts), Err(VerifyError::KeyCompromised { .. })));
}

#[test]
fn a_countersign_cannot_be_built_from_a_saved_or_unchecked_record() {
    let now = 5_000;
    let (key, did) = identity();
    let saved = verified_clean_record(&key, &did, 500, now);
    let mut saved = saved;
    saved.countersigned_by = Some("rec:saved".to_string());
    assert!(Countersign::from_verified(&saved, "rec:x").is_none());

    let mut unchecked = saved.clone();
    unchecked.countersigned_by = None;
    unchecked.revocation_status = RevocationStatus::Unknown;
    assert!(Countersign::from_verified(&unchecked, "rec:x").is_none());
}

#[test]
fn a_countersign_whose_own_key_is_compromised_does_not_verify() {
    let now = 5_000;
    let (key, did) = identity();
    let mut set = RevocationSet::new(now);
    set.add_anchor(&did, anchor(vec![compromised(&did, 1_000)], now));
    let env = signed_record(&key, &did, 500);
    let opts = VerifyOptions::new(now).with_revocations(&set);
    assert!(matches!(verify(&env, &opts), Err(VerifyError::KeyCompromised { .. })));
}

#[test]
fn deposit_countersign_saves_only_before_effective_time_when_witness_is_good_and_other() {
    let now = 5_000;
    let (key, did) = identity();
    let (_, witness) = identity();
    let mut set = RevocationSet::new(now);
    set.add_anchor(&did, anchor(vec![compromised(&did, 1_000)], now));

    let env = signed_record(&key, &did, 500);
    let record_id = env.record_id().unwrap();

    assert!(Countersign::from_deposit(&record_id, &witness, 999, "sha256:proof", false).is_none());

    let saving =
        Countersign::from_deposit(&record_id, &witness, 999, "sha256:proof", true).unwrap();
    let countersigns = [saving];
    let opts = VerifyOptions::new(now).with_revocations(&set).with_countersigns(&countersigns);
    let saved = verify(&env, &opts).unwrap();
    assert_eq!(saved.revocation_status, RevocationStatus::Good);
    assert_eq!(saved.countersigned_by.as_deref(), Some("sha256:proof"));

    for at in [1_000, 1_001] {
        let late =
            Countersign::from_deposit(&record_id, &witness, at, "sha256:late", true).unwrap();
        let countersigns = [late];
        let opts = VerifyOptions::new(now).with_revocations(&set).with_countersigns(&countersigns);
        assert!(matches!(
            verify(&env, &opts),
            Err(VerifyError::KeyCompromised { effective_from_secs: 1_000, .. })
        ));
    }

    let same_master =
        Countersign::from_deposit(&record_id, &did, 999, "sha256:self", true).unwrap();
    let countersigns = [same_master];
    let opts = VerifyOptions::new(now).with_revocations(&set).with_countersigns(&countersigns);
    assert!(matches!(verify(&env, &opts), Err(VerifyError::KeyCompromised { .. })));
}
