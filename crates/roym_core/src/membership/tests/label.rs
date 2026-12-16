use super::*;

#[test]
fn membership_label_json_shape() {
    let valid = MembershipLabel::Verdict {
        issuer_did: "did:key:zI".to_string(),
        verdict: MembershipVerdict::Valid {
            credential_record_id: "rec_a".to_string(),
            issuer: "did:key:zIssuer".to_string(),
            synorg_name: "Guild".to_string(),
            scope: MembershipScope { categories: vec!["cycling".to_string()], area: vec![] },
            expires_at_secs: 2_000,
            revocations_checked_as_of_secs: 1_000,
        },
    };
    let val = serde_json::to_value(&valid).unwrap();
    assert_eq!(val["kind"], "verdict");
    assert_eq!(val["issuer_did"], "did:key:zI");
    assert_eq!(val["state"], "valid");
    let back: MembershipLabel = serde_json::from_value(val).unwrap();
    assert_eq!(back, valid);

    let unknown = MembershipLabel::UnknownAuthority { issuer_did: "did:key:zI".to_string() };
    let val = serde_json::to_value(&unknown).unwrap();
    assert_eq!(val, json!({ "kind": "unknown-authority", "issuer_did": "did:key:zI" }));

    let none = MembershipLabel::NoCredential;
    let val = serde_json::to_value(&none).unwrap();
    assert_eq!(val, json!({ "kind": "no-credential" }));
}

#[test]
fn evaluate_equals_judge_of_verify_evidence_on_every_fixture() {
    // This guards the split's equivalence to itself; the behaviour of
    // `evaluate` is held by the older `evaluate` tests in this module, which
    // stay unchanged against the split.
    let (issuer_key, issuer_did) = generate();
    let member = did();
    let now = 1_000_000;
    let cred =
        credential_env(&issuer_key, &issuer_did, &member, &["cycling"], now + 10_000, now, None);
    let cred_id = record_id_of(&cred);
    let rev = revocation_env(&issuer_key, &issuer_did, &cred_id, &member, now + 1);
    let suspend = decision_env(
        &issuer_key,
        &issuer_did,
        &member,
        ModerationAction::Suspend,
        ModerationScope::Membership,
        "r",
        None,
        now + 1,
        None,
    );
    let lift = decision_env(
        &issuer_key,
        &issuer_did,
        &member,
        ModerationAction::Lift,
        ModerationScope::Membership,
        "",
        None,
        now + 2,
        Some(record_id_of(&suspend)),
    );
    let fixtures = [
        MembershipEvidence::default(),
        MembershipEvidence { credentials: vec![cred.clone()], ..Default::default() },
        MembershipEvidence {
            credentials: vec![cred.clone()],
            revocations: vec![rev.clone()],
            ..Default::default()
        },
        MembershipEvidence {
            credentials: vec![cred.clone()],
            decisions: vec![suspend.clone()],
            ..Default::default()
        },
        MembershipEvidence {
            credentials: vec![cred],
            decisions: vec![suspend, lift],
            ..Default::default()
        },
        MembershipEvidence { credentials: vec!["bad".to_string()], ..Default::default() },
    ];
    for evidence in fixtures {
        for offering in [
            None,
            Some(IntentRef {
                intent_id: "int_a",
                categories: Some(&["plumbing".to_string()]),
                areas: None,
            }),
        ] {
            let input = CheckInput { offering, ..base_input(&issuer_did, &member, now + 10) };
            let expected = evaluate(&evidence, &input);
            let verified = verify_evidence(&evidence, &issuer_did, &member, input.now_secs);
            assert_eq!(judge(&verified, &input), expected);
        }
    }
}
