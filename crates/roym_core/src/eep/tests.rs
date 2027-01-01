use serde_json::json;
use syneroym_identity::{
    Identity,
    delegation::{DelegationCertificate, SCOPE_RECORD_SIGNING},
    substrate::derive_did_key,
};
use syneroym_signed_record::{Envelope, RecordDraft};

use super::*;
use crate::{
    deal::transition::EepOutcome,
    record::{
        self, RECORD_EEP, RECORD_EEP_ACKNOWLEDGEMENT, RECORD_EEP_DECLINE, RevocationStatus,
        VerifyOptions,
    },
};

/// A person's master key and the service key its records are signed with.
struct Signer {
    service: Identity,
    master_did: String,
    cert_json: String,
    cert_issued_at: u64,
    cert_expires_at: u64,
}

fn signer() -> Signer {
    let master = Identity::generate().unwrap();
    let service = Identity::generate().unwrap();
    let cert = DelegationCertificate::issue(
        &master,
        service.public_key(),
        3_600,
        SCOPE_RECORD_SIGNING.to_string(),
    )
    .unwrap();
    Signer {
        service,
        master_did: derive_did_key(&master.public_key()),
        cert_json: cert.to_json().unwrap(),
        cert_issued_at: cert.issued_at_secs,
        cert_expires_at: cert.expires_at_secs,
    }
}

impl Signer {
    fn sign(&self, payload: &EepPayload, at: u64, expires_at_secs: Option<u64>) -> String {
        self.sign_payload(json!(payload), self.master_did.clone(), at, expires_at_secs, RECORD_EEP)
    }

    fn sign_payload(
        &self,
        payload: serde_json::Value,
        issuer: String,
        at: u64,
        expires_at_secs: Option<u64>,
        record_type: &str,
    ) -> String {
        let draft = RecordDraft {
            version: EEP_VERSION,
            record_type: record_type.to_string(),
            subject: payload
                .get("eep_id")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("eep_test")
                .to_string(),
            payload,
            expires_at_secs,
            supersedes: None,
        };
        let (mut env, bytes) =
            Envelope::unsigned(draft, issuer, Some(self.cert_json.clone()), at).unwrap();
        let sig = z32::encode(&self.service.sign(&bytes).to_bytes());
        env.attach_signature(sig).unwrap();
        env.to_json().unwrap()
    }

    fn verify(&self, signed: &str, now: u64) -> VerifiedRecord {
        record::verify_json(signed, &VerifyOptions::new(now).allowing_expired()).unwrap()
    }
}

/// A time inside the signing certificate's window, so the record verifies
/// even though the certificate is short-lived.
fn now(s: &Signer) -> u64 {
    s.cert_issued_at + 10
}

const ACK_AT: u64 = 1_800_000_000;

fn base_payload(issuer: &str, at: u64) -> EepPayload {
    EepPayload {
        eep_id: eep_id(
            issuer,
            &Origin::Issued { agreement: "rec_agreement_1", commitment_id: "c1" },
        )
        .unwrap(),
        version: 1,
        prior: None,
        status: EepStatus::Live,
        issuer_did: issuer.to_string(),
        holder_did: "did:key:zHolder".to_string(),
        issuer_address: "did:key:zObligation".to_string(),
        currency: "INR".to_string(),
        face_value_minor: 20_000,
        expires_at_secs: at + MIN_EEP_LIFE_SECS,
        transferable: true,
        home_exchange: None,
        cause: Cause::Issued {
            agreement: "rec_agreement_1".to_string(),
            commitment_id: "c1".to_string(),
        },
    }
}

fn facts(s: &Signer) -> IssueFacts {
    IssueFacts {
        agreement: "rec_agreement_1".to_string(),
        commitment_id: "c1".to_string(),
        issuer_did: s.master_did.clone(),
        holder_did: "did:key:zHolder".to_string(),
        currency: "INR".to_string(),
        face_value_minor: 20_000,
        expires_in_secs: MIN_EEP_LIFE_SECS,
        transferable: true,
        home_exchange: None,
    }
}

/// A signed, verified version 1 that matches `facts`.
fn matched_version(s: &Signer) -> VerifiedRecord {
    let payload = base_payload(&s.master_did, now(s));
    let signed = s.sign(&payload, now(s), Some(payload.expires_at_secs));
    s.verify(&signed, now(s))
}

#[test]
fn a_good_payload_passes_every_field_rule() {
    let s = signer();
    let version = matched_version(&s);
    let payload = parse_payload(&version.payload).unwrap();
    assert!(check_payload(&payload, &version).is_ok());
    assert!(check_issued_version(&version, &facts(&s)).is_ok());
}

#[test]
fn a_payload_in_another_record_type_is_not_an_eep() {
    let s = signer();
    let payload = base_payload(&s.master_did, now(&s));
    let signed = s.sign_payload(
        json!(payload),
        s.master_did.clone(),
        now(&s),
        Some(payload.expires_at_secs),
        RECORD_EEP_ACKNOWLEDGEMENT,
    );
    let version = s.verify(&signed, now(&s));
    assert_eq!(check_payload(&payload, &version), Err(EepError::NotAnEep));
}

#[test]
fn a_payload_in_another_record_version_is_not_an_eep() {
    let s = signer();
    let payload = base_payload(&s.master_did, now(&s));
    let draft = RecordDraft {
        version: EEP_VERSION + 1,
        record_type: RECORD_EEP.to_string(),
        subject: payload.eep_id.clone(),
        payload: json!(payload),
        expires_at_secs: Some(payload.expires_at_secs),
        supersedes: None,
    };
    let (mut env, bytes) =
        Envelope::unsigned(draft, s.master_did.clone(), Some(s.cert_json.clone()), now(&s))
            .unwrap();
    env.attach_signature(z32::encode(&s.service.sign(&bytes).to_bytes())).unwrap();
    let signed = env.to_json().unwrap();
    let version = s.verify(&signed, now(&s));
    assert_eq!(check_payload(&payload, &version), Err(EepError::NotAnEep));
}

#[test]
fn the_wrong_prior_link_is_refused() {
    let s = signer();
    let version = matched_version(&s);
    let mut payload = parse_payload(&version.payload).unwrap();
    payload.prior = Some("rec_prior".to_string());
    assert_eq!(check_payload(&payload, &version), Err(EepError::PriorLink));

    payload.version = 2;
    payload.prior = None;
    assert_eq!(check_payload(&payload, &version), Err(EepError::PriorLink));
}

#[test]
fn a_status_that_disagrees_with_its_cause_is_refused() {
    let s = signer();
    let version = matched_version(&s);
    let mut payload = parse_payload(&version.payload).unwrap();
    payload.status = EepStatus::Closed;
    assert!(matches!(check_payload(&payload, &version), Err(EepError::StatusCause { .. })));
}

#[test]
fn an_issuer_cannot_hold_its_own_eep() {
    let s = signer();
    let mut payload = base_payload(&s.master_did, now(&s));
    payload.holder_did = s.master_did.clone();
    let signed = s.sign(&payload, now(&s), Some(payload.expires_at_secs));
    let version = s.verify(&signed, now(&s));
    assert_eq!(check_payload(&payload, &version), Err(EepError::SelfHeld));
}

#[test]
fn the_payload_issuer_must_equal_the_envelope_issuer() {
    let s = signer();
    let mut payload = base_payload(&s.master_did, now(&s));
    payload.issuer_did = "did:key:zSomeoneElse".to_string();
    let signed = s.sign(&payload, now(&s), Some(payload.expires_at_secs));
    let version = s.verify(&signed, now(&s));
    assert!(matches!(check_payload(&payload, &version), Err(EepError::IssuerMismatch(_))));
}

#[test]
fn an_unknown_currency_and_a_face_value_out_of_range_are_refused() {
    let s = signer();
    let version = matched_version(&s);
    let mut payload = parse_payload(&version.payload).unwrap();
    payload.currency = "XYZ".to_string();
    assert!(matches!(check_payload(&payload, &version), Err(EepError::UnknownCurrency(_))));

    let mut payload = parse_payload(&version.payload).unwrap();
    payload.face_value_minor = 0;
    assert_eq!(check_payload(&payload, &version), Err(EepError::FaceValue(0)));

    payload.face_value_minor = MAX_FACE_VALUE_MINOR + 1;
    assert!(matches!(check_payload(&payload, &version), Err(EepError::FaceValue(_))));
}

#[test]
fn the_envelope_expiry_must_equal_the_payload_expiry() {
    let s = signer();
    let payload = base_payload(&s.master_did, now(&s));
    let signed = s.sign(&payload, now(&s), None);
    let version = s.verify(&signed, now(&s));
    assert_eq!(check_payload(&payload, &version), Err(EepError::EnvelopeExpiry));
}

#[test]
fn a_version_with_an_unknown_field_does_not_parse() {
    let s = signer();
    let version = matched_version(&s);
    let mut value = version.payload.clone();
    value["note"] = json!("hello");
    assert!(matches!(parse_payload(&value), Err(EepError::Malformed(_))));
}

#[test]
fn a_transferred_or_unknown_cause_is_cause_not_supported() {
    let s = signer();
    let version = matched_version(&s);
    let mut value = version.payload.clone();
    value["cause"] = json!({ "kind": "transferred", "endorsement": "rec_e" });
    assert_eq!(parse_payload(&value), Err(EepError::CauseNotSupported));

    value["cause"] = json!({ "kind": "made-transferable", "request": "rec_r" });
    assert_eq!(parse_payload(&value), Err(EepError::CauseNotSupported));

    assert_eq!(EepError::CauseNotSupported.code(), "cause-not-supported");
}

#[test]
fn the_derived_id_is_stable_and_differs_per_origin() {
    let a = eep_id("did:key:zIssuer", &Origin::Issued { agreement: "rec_a", commitment_id: "c1" })
        .unwrap();
    let b = eep_id("did:key:zIssuer", &Origin::Issued { agreement: "rec_a", commitment_id: "c1" })
        .unwrap();
    assert_eq!(a, b);
    assert!(a.starts_with("eep_"));

    let other_commitment =
        eep_id("did:key:zIssuer", &Origin::Issued { agreement: "rec_a", commitment_id: "c2" })
            .unwrap();
    let other_issuer =
        eep_id("did:key:zOther", &Origin::Issued { agreement: "rec_a", commitment_id: "c1" })
            .unwrap();
    let part = eep_id(
        "did:key:zIssuer",
        &Origin::SplitPart { parent: "eep_p", parent_version: 2, part: 0 },
    )
    .unwrap();
    assert_ne!(a, other_commitment);
    assert_ne!(a, other_issuer);
    assert_ne!(a, part);
}

#[test]
fn a_payload_with_another_id_than_its_derived_one_is_refused() {
    let s = signer();
    let mut payload = base_payload(&s.master_did, now(&s));
    payload.eep_id = "eep_somewhereelse".to_string();
    let signed = s.sign(&payload, now(&s), Some(payload.expires_at_secs));
    let version = s.verify(&signed, now(&s));
    assert_eq!(check_payload(&payload, &version), Err(EepError::DerivedId));
}

#[test]
fn check_issued_version_refuses_each_wrong_fact() {
    let s = signer();
    let version = matched_version(&s);
    let right = facts(&s);

    let mut expect = right.clone();
    expect.holder_did = "did:key:zOtherHolder".to_string();
    assert!(matches!(check_issued_version(&version, &expect), Err(EepError::HolderMismatch(_))));

    let mut expect = right.clone();
    expect.currency = "USD".to_string();
    assert!(matches!(check_issued_version(&version, &expect), Err(EepError::CurrencyMismatch(_))));

    let mut expect = right.clone();
    expect.face_value_minor = 1;
    assert!(matches!(
        check_issued_version(&version, &expect),
        Err(EepError::FaceValueMismatch { .. })
    ));

    let mut expect = right.clone();
    expect.transferable = false;
    assert_eq!(check_issued_version(&version, &expect), Err(EepError::TransferableMismatch));

    let mut expect = right.clone();
    expect.commitment_id = "c2".to_string();
    assert_eq!(check_issued_version(&version, &expect), Err(EepError::NotIssuedCause));

    let mut expect = right.clone();
    expect.expires_in_secs = MIN_EEP_LIFE_SECS + 2 * MAX_ISSUE_CLOCK_GAP_SECS;
    assert_eq!(check_issued_version(&version, &expect), Err(EepError::LifeOutsideWindow));

    assert_eq!(check_issued_version(&version, &right), Ok(()));
}

#[test]
fn the_life_window_accepts_exact_and_short_by_the_allowance_only() {
    assert!(life_is_inside(1_000, 1_000 + MIN_EEP_LIFE_SECS, MIN_EEP_LIFE_SECS));
    assert!(life_is_inside(
        1_000,
        1_000 + MIN_EEP_LIFE_SECS - MAX_ISSUE_CLOCK_GAP_SECS,
        MIN_EEP_LIFE_SECS
    ));
    assert!(!life_is_inside(
        1_000,
        1_000 + MIN_EEP_LIFE_SECS - MAX_ISSUE_CLOCK_GAP_SECS - 1,
        MIN_EEP_LIFE_SECS
    ));
    assert!(!life_is_inside(1_000, 1_000 + MIN_EEP_LIFE_SECS + 1, MIN_EEP_LIFE_SECS));
}

fn chain_pair(s: &Signer, next_transferable: bool) -> (VerifiedRecord, VerifiedRecord) {
    let prior = matched_version(s);
    let mut next = parse_payload(&prior.payload).unwrap();
    next.version = 2;
    next.prior = Some(prior.record_id.clone());
    next.cause = Cause::Returned {
        agreement: "rec_agreement_1".to_string(),
        commitment_id: "c1".to_string(),
    };
    next.status = EepStatus::Closed;
    next.transferable = next_transferable;
    let signed = s.sign(&next, now(s) + 10, Some(next.expires_at_secs));
    (prior, s.verify(&signed, now(s) + 10))
}

#[test]
fn a_chain_step_holds_the_link_and_the_unchanged_facts() {
    let s = signer();
    let (prior, next) = chain_pair(&s, true);
    assert!(check_chain_step(&prior, &next).is_ok());

    let (prior, next) = chain_pair(&s, false);
    assert_eq!(check_chain_step(&prior, &next), Err(EepError::TransferableChanged));
}

#[test]
fn a_chain_step_with_another_prior_or_version_is_broken() {
    let s = signer();
    let prior = matched_version(&s);
    let mut next = parse_payload(&prior.payload).unwrap();
    next.version = 3;
    next.prior = Some(prior.record_id.clone());
    next.cause = Cause::Returned {
        agreement: "rec_agreement_1".to_string(),
        commitment_id: "c1".to_string(),
    };
    next.status = EepStatus::Closed;
    let signed = s.sign(&next, now(&s) + 10, Some(next.expires_at_secs));
    let next = s.verify(&signed, now(&s) + 10);
    assert_eq!(check_chain_step(&prior, &next), Err(EepError::ChainBroken));
}

fn ack_payload(version: &VerifiedRecord) -> EepAcknowledgementPayload {
    EepAcknowledgementPayload {
        acknowledges: version.record_id.clone(),
        record_type: AcknowledgedType::Eep,
        eep_id: version.payload["eep_id"].as_str().unwrap().to_string(),
        version: 1,
        issuer_did: version.payload["issuer_did"].as_str().unwrap().to_string(),
        holder_did: version.payload["holder_did"].as_str().unwrap().to_string(),
    }
}

fn signed_ack(payload: &EepAcknowledgementPayload, subject: &str) -> String {
    let draft = RecordDraft {
        version: EEP_ACKNOWLEDGEMENT_VERSION,
        record_type: RECORD_EEP_ACKNOWLEDGEMENT.to_string(),
        subject: subject.to_string(),
        payload: json!(payload),
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut env, bytes) =
        Envelope::unsigned(draft, payload.holder_did.clone(), None, ACK_AT).unwrap();
    let holder = Identity::generate().unwrap();
    // The signer key here is irrelevant to `check_ack`: only the facts are
    // checked, and a full verification is the service's job.
    env.attach_signature(z32::encode(&holder.sign(&bytes).to_bytes())).unwrap();
    env.to_json().unwrap()
}

#[test]
fn an_acknowledgement_must_name_the_acknowledged_record_facts() {
    let s = signer();
    let version = matched_version(&s);
    let payload = ack_payload(&version);
    let env_json = signed_ack(&payload, &version.record_id);
    let env = Envelope::from_json(&env_json).unwrap();
    let verified = VerifiedRecord {
        record_id: "rec_ack_1".to_string(),
        issuer: payload.holder_did.clone(),
        signer_did: payload.holder_did.clone(),
        record_type: RECORD_EEP_ACKNOWLEDGEMENT.to_string(),
        version: EEP_ACKNOWLEDGEMENT_VERSION,
        subject: env.subject.clone(),
        payload: json!(payload),
        issued_at_secs: ACK_AT,
        expires_at_secs: None,
        supersedes: None,
        revocation_status: RevocationStatus::Unknown,
        countersigned_by: None,
    };
    assert!(check_ack(&verified, &version).is_ok());

    let mut wrong = payload.clone();
    wrong.eep_id = "eep_other".to_string();
    let mut bad = verified.clone();
    bad.payload = json!(wrong);
    assert_eq!(check_ack(&bad, &version), Err(EepError::AckMismatch));

    let mut bad_subject = verified;
    bad_subject.subject = "rec_other".to_string();
    assert_eq!(check_ack(&bad_subject, &version), Err(EepError::AckMismatch));
}

#[test]
fn a_version_signed_inside_an_expired_certificate_still_verifies() {
    let s = signer();
    let at = s.cert_issued_at + 10;
    let mut payload = base_payload(&s.master_did, now(&s));
    payload.expires_at_secs = at + MIN_EEP_LIFE_SECS;
    let signed = s.sign(&payload, at, Some(payload.expires_at_secs));

    // The certificate has expired by the time the holder checks the version.
    let later = s.cert_expires_at + 100_000;
    let version = s.verify(&signed, later);
    assert_eq!(version.issuer, s.master_did);
    assert!(check_payload(&parse_payload(&version.payload).unwrap(), &version).is_ok());
}

#[test]
fn a_split_closing_version_checks_its_parts() {
    let s = signer();
    let mut payload = base_payload(&s.master_did, now(&s));
    payload.version = 3;
    payload.prior = Some("rec_prior".to_string());
    payload.status = EepStatus::Closed;
    payload.cause = Cause::Split {
        request: "rec_split_request".to_string(),
        parts: vec![
            SplitPartRef {
                eep_id: "eep_part_1".to_string(),
                face_value_minor: 10_000,
                holder_did: payload.holder_did.clone(),
            },
            SplitPartRef {
                eep_id: "eep_part_2".to_string(),
                face_value_minor: 10_000,
                holder_did: payload.holder_did.clone(),
            },
        ],
        endorsement: None,
    };
    let signed = s.sign(&payload, now(&s), Some(payload.expires_at_secs));
    let version = s.verify(&signed, now(&s));
    assert!(check_payload(&payload, &version).is_ok());

    let mut one_part = payload.clone();
    if let Cause::Split { parts, .. } = &mut one_part.cause {
        parts.pop();
    }
    assert!(matches!(check_payload(&one_part, &version), Err(EepError::SplitParts(_))));

    let mut wrong_sum = payload.clone();
    if let Cause::Split { parts, .. } = &mut wrong_sum.cause {
        parts[0].face_value_minor = 1;
    }
    assert!(matches!(check_payload(&wrong_sum, &version), Err(EepError::SplitParts(_))));
}

fn return_version(
    s: &Signer,
    prior: &VerifiedRecord,
    node: Cause,
    status: EepStatus,
    version: u32,
    expires_at_secs: u64,
) -> VerifiedRecord {
    let mut payload = parse_payload(&prior.payload).unwrap();
    payload.version = version;
    payload.prior = Some(prior.record_id.clone());
    payload.cause = node;
    payload.status = status;
    payload.expires_at_secs = expires_at_secs;
    let signed = s.sign(&payload, now(s) + 20, Some(payload.expires_at_secs));
    s.verify(&signed, now(s) + 20)
}

fn return_facts(prior: &VerifiedRecord, version: u32) -> ReturnFacts {
    ReturnFacts {
        agreement: "rec_agreement_1".to_string(),
        commitment_id: "c1".to_string(),
        eep_id: prior.payload["eep_id"].as_str().unwrap().to_string(),
        prior: prior.record_id.clone(),
        version,
        issuer_did: prior.payload["issuer_did"].as_str().unwrap().to_string(),
        holder_did: prior.payload["holder_did"].as_str().unwrap().to_string(),
    }
}

#[test]
fn a_return_version_answers_its_outcome() {
    let s = signer();
    let prior = matched_version(&s);

    let closed = return_version(
        &s,
        &prior,
        Cause::Returned {
            agreement: "rec_agreement_1".to_string(),
            commitment_id: "c1".to_string(),
        },
        EepStatus::Closed,
        2,
        prior.expires_at_secs.unwrap(),
    );
    assert_eq!(check_return_version(&closed, &return_facts(&prior, 2)), Ok(EepOutcome::Closed));

    let reinstated = return_version(
        &s,
        &prior,
        Cause::Reinstated {
            agreement: "rec_agreement_1".to_string(),
            commitment_id: "c1".to_string(),
        },
        EepStatus::Live,
        2,
        prior.expires_at_secs.unwrap() + 30 * 24 * 60 * 60,
    );
    assert_eq!(
        check_return_version(&reinstated, &return_facts(&prior, 2)),
        Ok(EepOutcome::Reinstated)
    );
}

#[test]
fn a_return_version_refuses_each_wrong_fact() {
    let s = signer();
    let prior = matched_version(&s);
    let cause = Cause::Returned {
        agreement: "rec_agreement_1".to_string(),
        commitment_id: "c1".to_string(),
    };
    let version =
        return_version(&s, &prior, cause, EepStatus::Closed, 2, prior.expires_at_secs.unwrap());
    let mut expect = return_facts(&prior, 2);

    expect.prior = "rec_other".to_string();
    assert_eq!(check_return_version(&version, &expect), Err(EepError::ChainBroken));

    let mut expect = return_facts(&prior, 2);
    expect.version = 3;
    assert_eq!(check_return_version(&version, &expect), Err(EepError::ChainBroken));

    let mut expect = return_facts(&prior, 2);
    expect.eep_id = "eep_other".to_string();
    assert!(matches!(check_return_version(&version, &expect), Err(EepError::EepIdMismatch { .. })));

    let mut expect = return_facts(&prior, 2);
    expect.issuer_did = "did:key:zOther".to_string();
    assert!(matches!(check_return_version(&version, &expect), Err(EepError::IssuerMismatch(_))));

    let mut expect = return_facts(&prior, 2);
    expect.holder_did = "did:key:zOther".to_string();
    assert!(matches!(check_return_version(&version, &expect), Err(EepError::HolderMismatch(_))));

    let mut expect = return_facts(&prior, 2);
    expect.commitment_id = "c2".to_string();
    assert_eq!(check_return_version(&version, &expect), Err(EepError::NotReturnCause));

    // A close or a reinstatement must not repeat another cause.
    let issued = return_version(
        &s,
        &prior,
        Cause::Issued { agreement: "rec_agreement_1".to_string(), commitment_id: "c1".to_string() },
        EepStatus::Live,
        2,
        prior.expires_at_secs.unwrap(),
    );
    assert!(matches!(
        check_return_version(&issued, &return_facts(&prior, 2)),
        Err(EepError::PriorLink | EepError::StatusCause { .. } | EepError::NotReturnCause)
    ));
}

#[test]
fn a_return_version_refuses_a_status_that_disagrees_with_its_cause() {
    let s = signer();
    let prior = matched_version(&s);
    let version = return_version(
        &s,
        &prior,
        Cause::Returned {
            agreement: "rec_agreement_1".to_string(),
            commitment_id: "c1".to_string(),
        },
        EepStatus::Live,
        2,
        prior.expires_at_secs.unwrap(),
    );
    assert!(matches!(
        check_return_version(&version, &return_facts(&prior, 2)),
        Err(EepError::StatusCause { .. })
    ));
}

#[test]
fn the_hub_catalog_holds_the_standard_sentence() {
    use std::{fs, path::PathBuf};

    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../roym_web/ui/src/i18n/en.ftl");
    let content = fs::read_to_string(&path).expect("the Hub's English catalog");
    let expected = format!("{} = {}", super::EEP_SENTENCE_V1_ID, super::EEP_SENTENCE_V1_TEXT);
    assert!(
        content.lines().any(|line| line == expected),
        "en.ftl must hold the whole line `{expected}`"
    );
}

#[test]
fn check_ack_accepts_a_decline_and_refuses_another_issuer() {
    let issuer = signer();
    let holder = signer();
    let decl_payload = json!({
        "answers": "rec_demand_1",
        "eep_id": "eep_1",
        "version": 1,
        "holder_did": holder.master_did,
        "reason": null
    });
    let decl_raw = issuer.sign_payload(
        decl_payload,
        issuer.master_did.clone(),
        now(&issuer),
        None,
        RECORD_EEP_DECLINE,
    );
    let decl_verified = issuer.verify(&decl_raw, now(&issuer));

    let ack_payload = EepAcknowledgementPayload {
        acknowledges: decl_verified.record_id.clone(),
        record_type: AcknowledgedType::EepDecline,
        eep_id: "eep_1".to_string(),
        version: 1,
        issuer_did: issuer.master_did.clone(),
        holder_did: holder.master_did.clone(),
    };
    let sign_ack_with_subject = |payload: &EepAcknowledgementPayload| {
        let draft = RecordDraft {
            version: EEP_ACKNOWLEDGEMENT_VERSION,
            record_type: RECORD_EEP_ACKNOWLEDGEMENT.to_string(),
            subject: payload.acknowledges.clone(),
            payload: json!(payload),
            expires_at_secs: None,
            supersedes: None,
        };
        let (mut env, bytes) = Envelope::unsigned(
            draft,
            holder.master_did.clone(),
            Some(holder.cert_json.clone()),
            now(&holder),
        )
        .unwrap();
        env.attach_signature(z32::encode(&holder.service.sign(&bytes).to_bytes())).unwrap();
        holder.verify(&env.to_json().unwrap(), now(&holder))
    };
    let ack_verified = sign_ack_with_subject(&ack_payload);
    assert_eq!(check_ack(&ack_verified, &decl_verified), Ok(()));

    let other_issuer_ack =
        EepAcknowledgementPayload { issuer_did: "did:key:zOtherIssuer".to_string(), ..ack_payload };
    let bad_verified = sign_ack_with_subject(&other_issuer_ack);
    assert_eq!(check_ack(&bad_verified, &decl_verified), Err(EepError::AckMismatch));
}
