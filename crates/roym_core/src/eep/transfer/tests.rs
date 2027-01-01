//! Unit tests for the transfer records and their time rules.

use super::*;

#[test]
fn refusal_reasons_split_into_allowed_and_not() {
    for reason in [
        RefusalReason::DoubleSpend,
        RefusalReason::EepClaimed,
        RefusalReason::EepExpired,
        RefusalReason::EepNotTransferable,
    ] {
        assert!(reason.is_allowed());
    }
    for reason in [RefusalReason::EndorsementEnded, RefusalReason::VersionUnknown] {
        assert!(!reason.is_allowed());
    }
}

#[test]
fn endorsement_end_is_the_earlier_of_life_and_track_cutoff() {
    let signed = 1_000_000;
    let thirty = signed + MAX_ENDORSEMENT_LIFE_SECS;
    let cut = thirty - 100;
    assert_eq!(endorsement_end(signed, cut + 7 * 24 * 60 * 60), Some(cut));
    assert_eq!(endorsement_end(signed, thirty + 7 * 24 * 60 * 60), Some(thirty));
    assert_eq!(endorsement_end(signed, signed + 7 * 24 * 60 * 60), None);
}

#[test]
fn reissued_expiry_adds_a_long_wait_or_an_overdue_request() {
    let expires = 10_000;
    assert_eq!(reissued_expiry(expires, 1_000, 1_000 + 3_600), expires);
    assert_eq!(reissued_expiry(expires, 1_000, 1_000 + 2 * 86_400), expires + 2 * 86_400);
    assert_eq!(reissued_expiry(expires, 5_000, 12_000), expires + 7_000);
    assert_eq!(
        reissued_expiry(expires, 1_000, 1_000 + 60 * 86_400),
        expires + MAX_ENDORSEMENT_LIFE_SECS
    );
}

#[test]
fn refusal_answers_naming_and_version_rules() {
    let base = EepReissueRefusalPayload {
        eep_id: "eep_1".into(),
        version: 1,
        eep_record: "rec_v".into(),
        issuer_did: "did:key:zI".into(),
        holder_did: "did:key:zA".into(),
        endorsement: Some("rec_end".into()),
        reason: RefusalReason::EndorsementEnded,
        used_by: None,
    };
    assert!(refusal_answers(&base, "rec_end"));
    assert!(!refusal_answers(&base, "rec_other"));
    let version_refusal = EepReissueRefusalPayload {
        endorsement: None,
        reason: RefusalReason::EepNotTransferable,
        ..base
    };
    assert!(refusal_answers(&version_refusal, "rec_end"));
}
