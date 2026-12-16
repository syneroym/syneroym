use syneroym_identity::{Identity, substrate};
use syneroym_roym_core::{
    area::Area,
    membership::{
        IntentRef, MEMBERSHIP_CREDENTIAL_VERSION, MembershipCredentialPayload, MembershipEvidence,
        MembershipLabel, MembershipPair, MembershipScope, MembershipVerdict, REVOCATION_VERSION,
        RevocationPayload,
    },
    record::{RECORD_MEMBERSHIP_CREDENTIAL, RECORD_REVOCATION, RecordDraft},
};
use syneroym_signed_record::Envelope;

use super::helpers::{canned_pair, sign_record};
use crate::{Labeler, TrustedIssuer};

fn did(key: &Identity) -> String {
    substrate::derive_did_key(&key.public_key())
}

fn credential_evidence(
    issuer_key: &Identity,
    issuer_did: &str,
    member_did: &str,
    expires_at_secs: u64,
    issued_at_secs: u64,
) -> MembershipEvidence {
    let payload = MembershipCredentialPayload {
        synorg_name: "Guild".to_string(),
        member_did: member_did.to_string(),
        scope: MembershipScope { categories: vec!["services".to_string()], area: vec![] },
    };
    let draft = RecordDraft {
        version: MEMBERSHIP_CREDENTIAL_VERSION,
        record_type: RECORD_MEMBERSHIP_CREDENTIAL.to_string(),
        subject: member_did.to_string(),
        payload: serde_json::to_value(&payload).unwrap(),
        expires_at_secs: Some(expires_at_secs),
        supersedes: None,
    };
    MembershipEvidence {
        credentials: vec![sign_record(issuer_key, issuer_did, draft, issued_at_secs)],
        revocations: Vec::new(),
        decisions: Vec::new(),
    }
}

fn revoked_evidence(
    issuer_key: &Identity,
    issuer_did: &str,
    member_did: &str,
    credential: &MembershipEvidence,
    issued_at_secs: u64,
) -> MembershipEvidence {
    let credential_record_id =
        Envelope::from_json(&credential.credentials[0]).unwrap().record_id().unwrap();
    let payload = RevocationPayload {
        credential_record_id: credential_record_id.clone(),
        member_did: member_did.to_string(),
        reason: "left the guild".to_string(),
    };
    let draft = RecordDraft {
        version: REVOCATION_VERSION,
        record_type: RECORD_REVOCATION.to_string(),
        subject: credential_record_id,
        payload: serde_json::to_value(&payload).unwrap(),
        expires_at_secs: None,
        supersedes: None,
    };
    MembershipEvidence {
        credentials: credential.credentials.clone(),
        revocations: vec![sign_record(issuer_key, issuer_did, draft, issued_at_secs)],
        decisions: Vec::new(),
    }
}

fn trusted(issuer_did: &str) -> TrustedIssuer {
    TrustedIssuer { issuer_did: issuer_did.to_string(), label: "Guild".to_string() }
}

fn intent_ref<'a>(
    intent_id: &'a str,
    categories: Option<&'a [String]>,
    areas: Option<&'a [Area]>,
) -> IntentRef<'a> {
    IntentRef { intent_id, categories, areas }
}

fn single_source_labeler<'a>(
    pairs: &[MembershipPair],
    trusted_list: &'a [TrustedIssuer],
) -> Labeler<'a> {
    let mut labeler = Labeler::new(trusted_list);
    labeler.add_source("did:key:s1", pairs);
    labeler
}

fn label_in_source(
    labeler: &mut Labeler<'_>,
    member_did: &str,
    intent_id: &str,
    now: u64,
) -> MembershipLabel {
    labeler.label("did:key:s1", member_did, intent_ref(intent_id, None, None), now).label
}

#[test]
fn label_trusted_verdict_unknown_authority_and_no_credential() {
    let now = 1_000_000;
    let issuer_key = Identity::from_bytes(&[9; 32]);
    let issuer_did = did(&issuer_key);
    let member_did = did(&Identity::from_bytes(&[10; 32]));
    let evidence = credential_evidence(&issuer_key, &issuer_did, &member_did, now + 1000, now);
    let pairs = vec![canned_pair(&member_did, &issuer_did, evidence)];
    let trusted_list = vec![trusted(&issuer_did)];

    let mut labeler = single_source_labeler(&pairs, &trusted_list);
    let outcome = labeler.label("did:key:s1", &member_did, intent_ref("int_a", None, None), now);
    assert!(matches!(
        outcome.label,
        MembershipLabel::Verdict { ref issuer_did, verdict: MembershipVerdict::Valid { .. } }
        if issuer_did == &did(&issuer_key)
    ));
    let judged = outcome.judged.expect("judged pair");
    let pair = labeler.judged_pair("did:key:s1", judged).expect("pair reference");
    assert_eq!(pair.issuer_did, issuer_did);
    assert_eq!(labeler.pair_checks(), 1);

    let mut labeler = single_source_labeler(&pairs, &[]);
    let label = label_in_source(&mut labeler, &member_did, "int_a", now);
    assert_eq!(label, MembershipLabel::UnknownAuthority { issuer_did: issuer_did.clone() });
    assert_eq!(labeler.pair_checks(), 0, "an untrusted pair is never verified");
    assert_eq!(labeler.judge_calls(), 0);

    let mut labeler = single_source_labeler(&[], &trusted_list);
    let label = label_in_source(&mut labeler, &member_did, "int_a", now);
    assert_eq!(label, MembershipLabel::NoCredential);
}

#[test]
fn at_most_two_trusted_pairs_are_checked_and_stop_at_the_first_valid() {
    let now = 1_000_000;
    let member_did = did(&Identity::from_bytes(&[21; 32]));
    let keys: Vec<Identity> = (30..33).map(|seed| Identity::from_bytes(&[seed; 32])).collect();
    let dids: Vec<String> = keys.iter().map(did).collect();
    let expired = credential_evidence(&keys[0], &dids[0], &member_did, now - 10, now - 100);
    let valid_b = credential_evidence(&keys[1], &dids[1], &member_did, now + 1000, now);
    let valid_c = credential_evidence(&keys[2], &dids[2], &member_did, now + 1000, now);
    let pairs = vec![
        canned_pair(&member_did, &dids[0], expired),
        canned_pair(&member_did, &dids[1], valid_b),
        canned_pair(&member_did, &dids[2], valid_c),
    ];
    let trusted_list: Vec<TrustedIssuer> = dids.iter().map(|d| trusted(d)).collect();
    let mut labeler = single_source_labeler(&pairs, &trusted_list);
    let outcome = labeler.label("did:key:s1", &member_did, intent_ref("int_a", None, None), now);
    match outcome.label {
        MembershipLabel::Verdict {
            issuer_did,
            verdict: MembershipVerdict::Valid { issuer, .. },
        } => {
            assert_eq!(issuer_did, dids[1]);
            assert_eq!(issuer, dids[1]);
        }
        other => panic!("expected valid B, got {other:?}"),
    }
    assert_eq!(labeler.pair_checks(), 2);
    assert_eq!(labeler.judge_calls(), 2);
}

#[test]
fn the_first_trusted_verdict_is_the_label_when_none_is_valid() {
    let now = 1_000_000;
    let member_did = did(&Identity::from_bytes(&[22; 32]));
    let keys: Vec<Identity> = (40..43).map(|seed| Identity::from_bytes(&[seed; 32])).collect();
    let dids: Vec<String> = keys.iter().map(did).collect();
    let expired_a = credential_evidence(&keys[0], &dids[0], &member_did, now - 10, now - 100);
    let expired_b = credential_evidence(&keys[1], &dids[1], &member_did, now - 20, now - 100);
    let valid_c = credential_evidence(&keys[2], &dids[2], &member_did, now + 1000, now);
    let pairs = vec![
        canned_pair(&member_did, &dids[0], expired_a),
        canned_pair(&member_did, &dids[1], expired_b),
        canned_pair(&member_did, &dids[2], valid_c),
    ];
    let trusted_list: Vec<TrustedIssuer> = dids.iter().map(|d| trusted(d)).collect();
    let mut labeler = single_source_labeler(&pairs, &trusted_list);
    let label = label_in_source(&mut labeler, &member_did, "int_a", now);
    assert!(matches!(
        label,
        MembershipLabel::Verdict {
            ref issuer_did,
            verdict: MembershipVerdict::Expired { .. }
        } if issuer_did == &dids[0]
    ));
    assert_eq!(labeler.pair_checks(), 2, "the third trusted pair is not checked");
}

#[test]
fn seventy_pair_checks_are_the_cap_and_more_get_check_limit() {
    let now = 1_000_000;
    let issuer_key = Identity::from_bytes(&[50; 32]);
    let issuer_did = did(&issuer_key);
    let members: Vec<String> =
        (1..=71).map(|seed| did(&Identity::from_bytes(&[seed as u8; 32]))).collect();
    let pairs: Vec<_> = members
        .iter()
        .map(|member| {
            let evidence = credential_evidence(&issuer_key, &issuer_did, member, now + 1000, now);
            canned_pair(member, &issuer_did, evidence)
        })
        .collect();
    let trusted_list = vec![trusted(&issuer_did)];
    let mut labeler = single_source_labeler(&pairs, &trusted_list);
    for member in &members[..70] {
        let label = label_in_source(&mut labeler, member, "int_a", now);
        assert!(matches!(
            label,
            MembershipLabel::Verdict { verdict: MembershipVerdict::Valid { .. }, .. }
        ));
    }
    let label = label_in_source(&mut labeler, &members[70], "int_a", now);
    assert_eq!(
        label,
        MembershipLabel::Verdict {
            issuer_did: issuer_did.clone(),
            verdict: MembershipVerdict::Unknown { reason: "check-limit".to_string() },
        }
    );
    assert_eq!(labeler.pair_checks(), 70);
}

#[test]
fn two_pairs_for_one_member_one_trusted_the_trusted_one_decides_and_duplicates_count_once() {
    let now = 1_000_000;
    let trusted_key = Identity::from_bytes(&[60; 32]);
    let trusted_did = did(&trusted_key);
    let untrusted_key = Identity::from_bytes(&[61; 32]);
    let untrusted_did = did(&untrusted_key);
    let member_did = did(&Identity::from_bytes(&[62; 32]));
    let good = credential_evidence(&trusted_key, &trusted_did, &member_did, now + 1000, now);
    let other = credential_evidence(&untrusted_key, &untrusted_did, &member_did, now + 1000, now);
    let pairs = vec![
        canned_pair(&member_did, &trusted_did, good.clone()),
        canned_pair(&member_did, &trusted_did, good),
        canned_pair(&member_did, &untrusted_did, other),
    ];
    let trusted_list = vec![trusted(&trusted_did)];
    let mut labeler = single_source_labeler(&pairs, &trusted_list);
    let label = label_in_source(&mut labeler, &member_did, "int_a", now);
    assert!(matches!(
        label,
        MembershipLabel::Verdict { verdict: MembershipVerdict::Valid { .. }, .. }
    ));
    assert_eq!(labeler.pair_checks(), 1, "duplicate pairs count once");
}

#[test]
fn thirty_results_for_one_member_verify_the_pair_once_and_judge_each_result() {
    let now = 1_000_000;
    let issuer_key = Identity::from_bytes(&[70; 32]);
    let issuer_did = did(&issuer_key);
    let member_did = did(&Identity::from_bytes(&[71; 32]));
    let evidence = credential_evidence(&issuer_key, &issuer_did, &member_did, now + 1000, now);
    let pairs = vec![canned_pair(&member_did, &issuer_did, evidence)];
    let trusted_list = vec![trusted(&issuer_did)];
    let mut labeler = single_source_labeler(&pairs, &trusted_list);
    for i in 0..30 {
        let intent_id = format!("int_{i}");
        let label = label_in_source(&mut labeler, &member_did, &intent_id, now);
        assert!(matches!(
            label,
            MembershipLabel::Verdict { verdict: MembershipVerdict::Valid { .. }, .. }
        ));
    }
    assert_eq!(labeler.pair_checks(), 1);
    assert_eq!(labeler.judge_calls(), 30);
}

#[test]
fn one_pair_in_two_sources_is_verified_once_per_source_and_never_shared() {
    let now = 1_000_000;
    let issuer_key = Identity::from_bytes(&[80; 32]);
    let issuer_did = did(&issuer_key);
    let member_did = did(&Identity::from_bytes(&[81; 32]));
    let valid = credential_evidence(&issuer_key, &issuer_did, &member_did, now + 1000, now);
    let revoked = revoked_evidence(&issuer_key, &issuer_did, &member_did, &valid, now);
    let trusted_list = vec![trusted(&issuer_did)];

    for (sources, first_is_valid) in [
        ([("did:key:s0", valid.clone()), ("did:key:sA", revoked.clone())], true),
        ([("did:key:s0", revoked.clone()), ("did:key:sA", valid.clone())], false),
    ] {
        let mut labeler = Labeler::new(&trusted_list);
        for (source, evidence) in &sources {
            labeler.add_source(source, &[canned_pair(&member_did, &issuer_did, evidence.clone())]);
        }
        let first =
            labeler.label(sources[0].0, &member_did, intent_ref("int_a", None, None), now).label;
        let second =
            labeler.label(sources[1].0, &member_did, intent_ref("int_a", None, None), now).label;
        let is_valid = |label: &MembershipLabel| {
            matches!(
                label,
                MembershipLabel::Verdict { verdict: MembershipVerdict::Valid { .. }, .. }
            )
        };
        let is_revoked = |label: &MembershipLabel| {
            matches!(
                label,
                MembershipLabel::Verdict { verdict: MembershipVerdict::Revoked { .. }, .. }
            )
        };
        assert_eq!(is_valid(&first), first_is_valid, "{first:?}");
        assert_eq!(is_revoked(&first), !first_is_valid, "{first:?}");
        assert_eq!(is_valid(&second), !first_is_valid, "{second:?}");
        assert_eq!(is_revoked(&second), first_is_valid, "{second:?}");
        assert_eq!(labeler.pair_checks(), 2, "each source verifies its own pair once");
    }
}
