//! Unit tests for the transfer records and their time rules.

use super::*;
use crate::method::obligation::EndorsementView;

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

use syneroym_identity::{Identity, substrate};
use z32;

use crate::{
    eep::{Cause, EepStatus, SplitPartRef, chain::check_chain_step, check_payload, parse_payload},
    record::{Envelope, RECORD_EEP, RecordDraft, VerifiedRecord, VerifyOptions},
};

struct Signer {
    id: Identity,
    did: String,
}

impl Signer {
    fn new() -> Self {
        let id = Identity::generate().unwrap();
        let did = substrate::derive_did_key(&id.public_key());
        Self { id, did }
    }

    fn sign(
        &self,
        record_type: &str,
        subject: &str,
        payload: &serde_json::Value,
        issued_at: u64,
        expires_at: Option<u64>,
    ) -> (String, VerifiedRecord) {
        let draft = RecordDraft {
            version: 1,
            record_type: record_type.to_string(),
            subject: subject.to_string(),
            payload: payload.clone(),
            expires_at_secs: expires_at,
            supersedes: None,
        };
        let (mut env, bytes) =
            Envelope::unsigned(draft, self.did.clone(), None, issued_at).unwrap();
        env.attach_signature(z32::encode(&self.id.sign(&bytes).to_bytes())).unwrap();
        let text = env.to_json().unwrap();
        let env = Envelope::from_json(&text).unwrap();
        let verified =
            crate::record::verify(&env, &VerifyOptions::new(issued_at).allowing_expired()).unwrap();
        (text, verified)
    }
}

fn version_eep_id(issuer: &Signer) -> String {
    crate::eep::eep_id(
        &issuer.did,
        &crate::eep::Origin::Issued { agreement: "rec_agr", commitment_id: "c1" },
    )
    .unwrap()
}

fn version_payload(issuer: &Signer, holder: &str, version: u32, expires: u64) -> serde_json::Value {
    serde_json::json!({
        "eep_id": version_eep_id(issuer),
        "version": version,
        "prior": if version == 1 { serde_json::Value::Null } else { serde_json::json!("rec_prior") },
        "status": "live",
        "issuer_did": issuer.did,
        "holder_did": holder,
        "issuer_address": "did:key:zIssuerObl",
        "currency": "INR",
        "face_value_minor": 20_000,
        "expires_at_secs": expires,
        "transferable": true,
        "home_exchange": null,
        "cause": if version == 1 {
            serde_json::json!({"kind":"issued","agreement":"rec_agr","commitment_id":"c1"})
        } else {
            serde_json::json!({"kind":"reinstated","agreement":"rec_agr","commitment_id":"c1"})
        },
    })
}

fn signed_version(
    issuer: &Signer,
    holder: &str,
    version: u32,
    expires: u64,
    issued_at: u64,
) -> (String, VerifiedRecord) {
    let payload = version_payload(issuer, holder, version, expires);
    issuer.sign(RECORD_EEP, &version_eep_id(issuer), &payload, issued_at, Some(expires))
}

#[test]
fn check_endorsement_accepts_a_good_record_and_refuses_each_bad_field() {
    let issuer = Signer::new();
    let alice = Signer::new();
    let bob = Signer::new();
    let (_v_text, v_v) = signed_version(&issuer, &alice.did, 1, 100_000, 1_000);
    let mut payload = serde_json::json!({
        "eep_id": version_eep_id(&issuer),
        "version": 1,
        "eep_record": v_v.record_id,
        "issuer_did": issuer.did,
        "from_did": alice.did,
        "to_did": bob.did,
        "part_minor": null,
        "agreement": "rec_agr",
        "commitment_id": "c1",
        "valid_until_secs": 100_000,
        "after_refusals": [],
        "reply_to": "did:key:zAliceObl",
    });
    let (_e_text, e_v) =
        alice.sign(crate::record::RECORD_EEP_ENDORSEMENT, "eep_1", &payload, 1_000, Some(100_000));
    let p: EepEndorsementPayload = serde_json::from_value(payload.clone()).unwrap();
    assert!(check_endorsement(&p, &e_v, &v_v).is_ok());

    payload["to_did"] = serde_json::json!(alice.did);
    let (_t, tv) =
        alice.sign(crate::record::RECORD_EEP_ENDORSEMENT, "eep_1", &payload, 1_000, Some(100_000));
    let p: EepEndorsementPayload = serde_json::from_value(payload.clone()).unwrap();
    assert!(check_endorsement(&p, &tv, &v_v).is_err());

    let mut bad = p;
    bad.after_refusals = (0..=MAX_AFTER_REFUSALS).map(|i| format!("rec_{i}")).collect();
    let (_, tv3) = alice.sign(
        crate::record::RECORD_EEP_ENDORSEMENT,
        "eep_1",
        &serde_json::to_value(&bad).unwrap(),
        1_000,
        Some(100_000),
    );
    assert!(check_endorsement(&bad, &tv3, &v_v).is_err());
}

#[test]
fn a_chain_step_follows_its_cause() {
    let issuer = Signer::new();
    let alice = Signer::new();
    let bob = Signer::new();
    let (_, v1) = signed_version(&issuer, &alice.did, 1, 100_000, 1_000);
    let p1 = parse_payload(&v1.payload).unwrap();
    let mut next = EepPayload {
        eep_id: p1.eep_id.clone(),
        version: 2,
        prior: Some(v1.record_id.clone()),
        status: EepStatus::Live,
        issuer_did: issuer.did.clone(),
        holder_did: bob.did.clone(),
        issuer_address: p1.issuer_address.clone(),
        currency: p1.currency.clone(),
        face_value_minor: p1.face_value_minor,
        expires_at_secs: p1.expires_at_secs,
        transferable: true,
        home_exchange: None,
        cause: Cause::Transferred { endorsement: "rec_e".to_string() },
    };
    let (_, v2) = issuer.sign(
        RECORD_EEP,
        &version_eep_id(&issuer),
        &serde_json::to_value(&next).unwrap(),
        2_000,
        Some(next.expires_at_secs),
    );
    assert!(check_payload(&parse_payload(&v2.payload).unwrap(), &v2).is_ok());
    assert!(check_chain_step(&v1, &v2).is_ok());

    // Same holder is refused.
    next.holder_did = alice.did.clone();
    let (_, v_same) = issuer.sign(
        RECORD_EEP,
        &version_eep_id(&issuer),
        &serde_json::to_value(&next).unwrap(),
        2_000,
        Some(next.expires_at_secs),
    );
    assert!(check_chain_step(&v1, &v_same).is_err());

    // Expiry later than 30 days + 60s is refused.
    next.holder_did = bob.did.clone();
    next.expires_at_secs = p1.expires_at_secs + MAX_ENDORSEMENT_LIFE_SECS + 61;
    let (_, v_far) = issuer.sign(
        RECORD_EEP,
        &version_eep_id(&issuer),
        &serde_json::to_value(&next).unwrap(),
        2_000,
        Some(next.expires_at_secs),
    );
    assert!(check_chain_step(&v1, &v_far).is_err());

    // A changed home_exchange is refused.
    next.expires_at_secs = p1.expires_at_secs;
    next.home_exchange = Some("did:key:zExchange".to_string());
    let (_, v_home) = issuer.sign(
        RECORD_EEP,
        &version_eep_id(&issuer),
        &serde_json::to_value(&next).unwrap(),
        2_000,
        Some(next.expires_at_secs),
    );
    assert!(check_chain_step(&v1, &v_home).is_err());
}

#[test]
fn a_closed_version_cannot_be_endorsed_or_extended_except_by_reinstatement() {
    let issuer = Signer::new();
    let alice = Signer::new();
    let bob = Signer::new();
    let (_, v1) = signed_version(&issuer, &alice.did, 1, 100_000, 1_000);
    let p1 = parse_payload(&v1.payload).unwrap();
    let closed_payload = EepPayload {
        eep_id: p1.eep_id.clone(),
        version: 2,
        prior: Some(v1.record_id.clone()),
        status: EepStatus::Closed,
        issuer_did: issuer.did.clone(),
        holder_did: alice.did.clone(),
        issuer_address: p1.issuer_address.clone(),
        currency: p1.currency.clone(),
        face_value_minor: p1.face_value_minor,
        expires_at_secs: p1.expires_at_secs,
        transferable: true,
        home_exchange: None,
        cause: Cause::Returned { agreement: "rec_agr".into(), commitment_id: "c1".into() },
    };
    let (_closed_text, closed_v) = issuer.sign(
        RECORD_EEP,
        &version_eep_id(&issuer),
        &serde_json::to_value(&closed_payload).unwrap(),
        2_000,
        Some(p1.expires_at_secs),
    );
    let end_payload = serde_json::json!({
        "eep_id": p1.eep_id,
        "version": 2,
        "eep_record": closed_v.record_id,
        "issuer_did": issuer.did,
        "from_did": alice.did,
        "to_did": bob.did,
        "part_minor": null,
        "agreement": "rec_agr2",
        "commitment_id": "c2",
        "valid_until_secs": 50_000,
        "after_refusals": [],
        "reply_to": "did:key:zAliceObl",
    });
    let (_, end_v) = alice.sign(
        crate::record::RECORD_EEP_ENDORSEMENT,
        &p1.eep_id,
        &end_payload,
        2_000,
        Some(p1.expires_at_secs),
    );
    let end: EepEndorsementPayload = serde_json::from_value(end_payload).unwrap();
    assert!(check_endorsement(&end, &end_v, &closed_v).is_err());

    let next = EepPayload {
        version: 3,
        prior: Some(closed_v.record_id.clone()),
        status: EepStatus::Live,
        holder_did: bob.did.clone(),
        cause: Cause::Transferred { endorsement: "rec_e".into() },
        ..closed_payload.clone()
    };
    let (_, next_v) = issuer.sign(
        RECORD_EEP,
        &version_eep_id(&issuer),
        &serde_json::to_value(&next).unwrap(),
        3_000,
        Some(p1.expires_at_secs),
    );
    assert!(check_chain_step(&closed_v, &next_v).is_err());

    let reinstated = EepPayload {
        version: 3,
        prior: Some(closed_v.record_id.clone()),
        status: EepStatus::Live,
        holder_did: alice.did,
        cause: Cause::Reinstated { agreement: "rec_agr".into(), commitment_id: "c1".into() },
        ..closed_payload
    };
    let (_, reinstated_v) = issuer.sign(
        RECORD_EEP,
        &version_eep_id(&issuer),
        &serde_json::to_value(&reinstated).unwrap(),
        3_000,
        Some(p1.expires_at_secs),
    );
    assert!(check_chain_step(&closed_v, &reinstated_v).is_ok());
}

#[test]
fn a_new_version_must_match_the_endorsement_holder_and_part() {
    let issuer = Signer::new();
    let alice = Signer::new();
    let bob = Signer::new();
    let carol = Signer::new();
    let (_, v1) = signed_version(&issuer, &alice.did, 1, 100_000, 1_000);
    let p1 = parse_payload(&v1.payload).unwrap();
    let endorsement = EepEndorsementPayload {
        eep_id: p1.eep_id.clone(),
        version: 1,
        eep_record: v1.record_id.clone(),
        issuer_did: issuer.did.clone(),
        from_did: alice.did.clone(),
        to_did: bob.did.clone(),
        part_minor: None,
        agreement: "rec_agr".into(),
        commitment_id: "c1".into(),
        valid_until_secs: 50_000,
        after_refusals: vec![],
        reply_to: "did:key:zAliceObl".into(),
    };
    let whole = EepPayload {
        eep_id: p1.eep_id.clone(),
        version: 2,
        prior: Some(v1.record_id.clone()),
        status: EepStatus::Live,
        issuer_did: issuer.did.clone(),
        holder_did: bob.did.clone(),
        issuer_address: p1.issuer_address.clone(),
        currency: p1.currency.clone(),
        face_value_minor: p1.face_value_minor,
        expires_at_secs: p1.expires_at_secs,
        transferable: true,
        home_exchange: None,
        cause: Cause::Transferred { endorsement: "rec_e".into() },
    };
    assert!(version_matches_endorsement(&whole, &endorsement, "rec_e").is_ok());
    let wrong = EepPayload { holder_did: carol.did.clone(), ..whole.clone() };
    assert!(version_matches_endorsement(&wrong, &endorsement, "rec_e").is_err());
    assert!(version_matches_endorsement(&whole, &endorsement, "rec_other").is_err());

    let partial = EepEndorsementPayload { part_minor: Some(8_000), ..endorsement };
    let closing = EepPayload {
        status: EepStatus::Closed,
        holder_did: alice.did.clone(),
        cause: Cause::Split {
            request: "rec_req".into(),
            parts: vec![
                SplitPartRef {
                    eep_id: "eep_p1".into(),
                    face_value_minor: 8_000,
                    holder_did: bob.did.clone(),
                },
                SplitPartRef {
                    eep_id: "eep_p2".into(),
                    face_value_minor: 12_000,
                    holder_did: alice.did.clone(),
                },
            ],
            endorsement: Some("rec_e".into()),
        },
        ..whole
    };
    assert!(version_matches_endorsement(&closing, &partial, "rec_e").is_ok());
    let bad_closing = EepPayload {
        cause: Cause::Split {
            request: "rec_req".into(),
            parts: vec![
                SplitPartRef {
                    eep_id: "eep_p1".into(),
                    face_value_minor: 8_000,
                    holder_did: alice.did.clone(),
                },
                SplitPartRef {
                    eep_id: "eep_p2".into(),
                    face_value_minor: 12_000,
                    holder_did: bob.did.clone(),
                },
            ],
            endorsement: Some("rec_e".into()),
        },
        ..closing
    };
    assert!(version_matches_endorsement(&bad_closing, &partial, "rec_e").is_err());
}

#[test]
fn a_double_spend_refusal_must_name_non_empty_texts() {
    let issuer = Signer::new();
    let payload = EepReissueRefusalPayload {
        eep_id: "eep_1".into(),
        version: 1,
        eep_record: "rec_v1".into(),
        issuer_did: issuer.did.clone(),
        holder_did: "did:key:zAlice".into(),
        endorsement: None,
        reason: RefusalReason::DoubleSpend,
        used_by: Some(UsedBy::Endorsement {
            envelope: String::new(),
            refusals: vec![],
            reissue: "rec_v2".into(),
        }),
    };
    let (_, verified) = issuer.sign(
        crate::record::RECORD_EEP_REISSUE_REFUSAL,
        "eep_1",
        &serde_json::to_value(&payload).unwrap(),
        100,
        None,
    );
    assert!(check_refusal(&payload, &verified).is_err());
}

#[test]
fn a_partial_transfer_chain_keeps_the_holder_and_has_two_parts() {
    let issuer = Signer::new();
    let alice = Signer::new();
    let bob = Signer::new();
    let (_, v1) = signed_version(&issuer, &alice.did, 1, 100_000, 1_000);
    let p1 = parse_payload(&v1.payload).unwrap();
    let mut next = EepPayload {
        eep_id: p1.eep_id.clone(),
        version: 2,
        prior: Some(v1.record_id.clone()),
        status: EepStatus::Closed,
        issuer_did: issuer.did.clone(),
        holder_did: alice.did.clone(),
        issuer_address: p1.issuer_address.clone(),
        currency: p1.currency.clone(),
        face_value_minor: p1.face_value_minor,
        expires_at_secs: p1.expires_at_secs,
        transferable: true,
        home_exchange: None,
        cause: Cause::Split {
            request: "rec_req".to_string(),
            parts: vec![
                SplitPartRef {
                    eep_id: "eep_p1".into(),
                    face_value_minor: 10_000,
                    holder_did: bob.did.clone(),
                },
                SplitPartRef {
                    eep_id: "eep_p2".into(),
                    face_value_minor: 10_000,
                    holder_did: alice.did.clone(),
                },
            ],
            endorsement: Some("rec_e".into()),
        },
    };
    let (_, v_close) = issuer.sign(
        RECORD_EEP,
        &version_eep_id(&issuer),
        &serde_json::to_value(&next).unwrap(),
        2_000,
        Some(next.expires_at_secs),
    );
    assert!(check_chain_step(&v1, &v_close).is_ok());
    next.cause = Cause::Split {
        request: "rec_req".into(),
        parts: vec![SplitPartRef {
            eep_id: "eep_p1".into(),
            face_value_minor: 10_000,
            holder_did: alice.did.clone(),
        }],
        endorsement: Some("rec_e".into()),
    };
    let next = EepPayload { status: EepStatus::Closed, holder_did: alice.did.clone(), ..next };
    let (_, v_bad) = issuer.sign(
        RECORD_EEP,
        &version_eep_id(&issuer),
        &serde_json::to_value(&next).unwrap(),
        2_000,
        Some(next.expires_at_secs),
    );
    assert!(check_chain_step(&v1, &v_bad).is_err());
}

fn signing_parts() -> (Signer, Signer, Signer, EepTransferTerms, u64) {
    let issuer = Signer::new();
    let alice = Signer::new();
    let bob = Signer::new();
    let valid_until = 10_000u64 + MAX_ENDORSEMENT_LIFE_SECS;
    let (version_text, version) = signed_version(&issuer, &alice.did, 1, 100_000, 10_000);
    let terms = EepTransferTerms {
        eep_id: version_eep_id(&issuer),
        version: 1,
        eep_record: version.record_id.clone(),
        issuer_did: issuer.did.clone(),
        face_value_minor: 20_000,
        version_envelope: version_text,
        refusals: vec![],
    };
    (issuer, alice, bob, terms, valid_until)
}

fn endorsement_view(
    issuer: &Signer,
    alice: &Signer,
    bob: &Signer,
    terms: &EepTransferTerms,
    valid_until: u64,
    issued_at: u64,
) -> EndorsementView {
    let payload = serde_json::json!({
        "eep_id": terms.eep_id,
        "version": terms.version,
        "eep_record": terms.eep_record,
        "issuer_did": issuer.did,
        "from_did": alice.did,
        "to_did": bob.did,
        "part_minor": null,
        "agreement": "rec_agr",
        "commitment_id": "c1",
        "valid_until_secs": valid_until,
        "after_refusals": [],
        "reply_to": "did:key:zAliceObl",
    });
    let (text, verified) = alice.sign(
        crate::record::RECORD_EEP_ENDORSEMENT,
        terms.eep_id.as_str(),
        &payload,
        issued_at,
        Some(100_000u64.max(valid_until)),
    );
    EndorsementView {
        envelope: text,
        record_id: verified.record_id,
        issued_at_secs: issued_at,
        valid_until_secs: valid_until,
        after_refusals: vec![],
        part_minor: None,
    }
}

#[test]
fn endorsement_counts_checks_end_before_agreement_and_overdue() {
    let (issuer, alice, bob, terms, end) = signing_parts();
    let view = endorsement_view(&issuer, &alice, &bob, &terms, end, 10_000);
    let base = TransferTimes {
        agreed_at_secs: 9_000,
        track_end_secs: end + 7 * 86_400,
        overdue: false,
        now: 20_000,
    };
    assert!(endorsement_counts(&view, &terms, &base));
    // A 60-second difference in the end date is allowed; 61 is not.
    let shifted = endorsement_view(&issuer, &alice, &bob, &terms, end + 60, 10_000);
    assert!(endorsement_counts(&shifted, &terms, &base));
    let shifted = endorsement_view(&issuer, &alice, &bob, &terms, end + 61, 10_000);
    assert!(!endorsement_counts(&shifted, &terms, &base));
    // Signed before the deal.
    let mut times = base;
    times.agreed_at_secs = view.issued_at_secs + 1;
    assert!(!endorsement_counts(&view, &terms, &times));
    // Overdue with less than seven days left is too late.
    let mut overdue = base;
    overdue.overdue = true;
    overdue.now = view.valid_until_secs - 6 * 86_400;
    assert!(!endorsement_counts(&view, &terms, &overdue));
    overdue.now = view.valid_until_secs - 8 * 86_400;
    assert!(endorsement_counts(&view, &terms, &overdue));
}
