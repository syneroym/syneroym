use syneroym_identity::{Identity, substrate};
use syneroym_roym_core::{
    membership::{
        MEMBERSHIP_CREDENTIAL_VERSION, MembershipCredentialPayload, MembershipEvidence,
        MembershipLabel, MembershipScope, MembershipVerdict,
    },
    record::{RECORD_MEMBERSHIP_CREDENTIAL, RecordDraft},
};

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

fn trusted(issuer_did: &str) -> TrustedIssuer {
    TrustedIssuer { issuer_did: issuer_did.to_string(), label: "Guild".to_string() }
}

fn intent_ref<'a>(
    intent_id: &'a str,
    categories: Option<&'a [String]>,
    areas: Option<&'a [syneroym_roym_core::area::Area]>,
) -> syneroym_roym_core::membership::IntentRef<'a> {
    syneroym_roym_core::membership::IntentRef { intent_id, categories, areas }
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

    let mut labeler = Labeler::new(&pairs, &trusted_list);
    let outcome = labeler.label_with_pair(&member_did, intent_ref("int_a", None, None), now);
    assert!(matches!(outcome.label, MembershipLabel::Verdict(MembershipVerdict::Valid { .. })));
    assert_eq!(outcome.judged.expect("judged pair").issuer_did, issuer_did);
    assert_eq!(labeler.pair_checks(), 1);

    let mut labeler = Labeler::new(&pairs, &[]);
    let label = labeler.label(&member_did, intent_ref("int_a", None, None), now);
    assert_eq!(label, MembershipLabel::UnknownAuthority { issuer_did: issuer_did.clone() });
    assert_eq!(labeler.pair_checks(), 0, "an untrusted pair is never verified");
    assert_eq!(labeler.judge_calls(), 0);

    let mut labeler = Labeler::new(&[], &trusted_list);
    let label = labeler.label(&member_did, intent_ref("int_a", None, None), now);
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
    let mut labeler = Labeler::new(&pairs, &trusted_list);
    let outcome = labeler.label_with_pair(&member_did, intent_ref("int_a", None, None), now);
    match outcome.label {
        MembershipLabel::Verdict(MembershipVerdict::Valid { issuer, .. }) => {
            assert_eq!(issuer, dids[1])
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
    let mut labeler = Labeler::new(&pairs, &trusted_list);
    let label = labeler.label(&member_did, intent_ref("int_a", None, None), now);
    assert!(matches!(label, MembershipLabel::Verdict(MembershipVerdict::Expired { .. })));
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
    let mut labeler = Labeler::new(&pairs, &trusted_list);
    for member in &members[..70] {
        let label = labeler.label(member, intent_ref("int_a", None, None), now);
        assert!(matches!(label, MembershipLabel::Verdict(MembershipVerdict::Valid { .. })));
    }
    let label = labeler.label(&members[70], intent_ref("int_a", None, None), now);
    assert_eq!(
        label,
        MembershipLabel::Verdict(MembershipVerdict::Unknown { reason: "check-limit".to_string() })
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
    let mut labeler = Labeler::new(&pairs, &trusted_list);
    let label = labeler.label(&member_did, intent_ref("int_a", None, None), now);
    assert!(matches!(label, MembershipLabel::Verdict(MembershipVerdict::Valid { .. })));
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
    let mut labeler = Labeler::new(&pairs, &trusted_list);
    for i in 0..30 {
        let intent_id = format!("int_{i}");
        let label = labeler.label(&member_did, intent_ref(&intent_id, None, None), now);
        assert!(matches!(label, MembershipLabel::Verdict(MembershipVerdict::Valid { .. })));
    }
    assert_eq!(labeler.pair_checks(), 1);
    assert_eq!(labeler.judge_calls(), 30);
}
