use serde_json::json;
use syneroym_identity::{
    Identity,
    delegation::{DelegationCertificate, SCOPE_RECORD_SIGNING, SCOPE_SERVICE_INSTANCE},
    substrate,
};

use super::*;
use crate::revocation::{KeyCheck, RevocationSet};

fn sample_draft() -> RecordDraft {
    RecordDraft {
        version: 1,
        record_type: "listing".to_string(),
        subject: "sub_123".to_string(),
        payload: json!({"item": "book", "price": 42}),
        expires_at_secs: None,
        supersedes: None,
    }
}

fn sign_env(
    identity: &Identity,
    draft: RecordDraft,
    issuer: String,
    delegation: Option<String>,
    issued_at_secs: u64,
) -> Envelope {
    let (mut env, bytes) = Envelope::unsigned(draft, issuer, delegation, issued_at_secs).unwrap();
    let sig = z32::encode(&identity.sign(&bytes).to_bytes());
    env.attach_signature(sig).unwrap();
    env
}

#[test]
fn sign_then_verify_round_trips() {
    let key = Identity::generate().unwrap();
    let issuer = substrate::derive_did_key(&key.public_key());
    let env = sign_env(&key, sample_draft(), issuer.clone(), None, 1000);

    let opts = VerifyOptions::new(1000);
    let res = verify(&env, &opts).unwrap();
    assert_eq!(res.issuer, issuer);
    assert_eq!(res.signer_did, issuer);
    assert_eq!(res.record_type, "listing");
    assert_eq!(res.version, 1);
    assert_eq!(res.revocation_status, RevocationStatus::Unknown);
}

#[test]
fn a_tampered_payload_field_fails_the_signature() {
    let key = Identity::generate().unwrap();
    let issuer = substrate::derive_did_key(&key.public_key());
    let mut env = sign_env(&key, sample_draft(), issuer, None, 1000);
    env.payload = json!({"item": "book", "price": 43});

    let opts = VerifyOptions::new(1000);
    assert!(matches!(verify(&env, &opts), Err(VerifyError::BadSignature(_))));
}

#[test]
fn a_swapped_delegation_fails_because_it_is_inside_the_signed_bytes() {
    let master = Identity::generate().unwrap();
    let master_did = substrate::derive_did_key(&master.public_key());
    let service = Identity::generate().unwrap();

    let cert1 = DelegationCertificate::issue(
        &master,
        service.public_key(),
        3600,
        SCOPE_RECORD_SIGNING.to_string(),
    )
    .unwrap();

    let env = sign_env(
        &service,
        sample_draft(),
        master_did.clone(),
        Some(cert1.to_json().unwrap()),
        cert1.issued_at_secs + 10,
    );

    let cert2 = DelegationCertificate::issue(
        &master,
        service.public_key(),
        7200,
        SCOPE_RECORD_SIGNING.to_string(),
    )
    .unwrap();

    let mut tampered_env = env.clone();
    tampered_env.delegation = Some(cert2.to_json().unwrap());

    let opts = VerifyOptions::new(cert1.issued_at_secs + 10);
    assert!(matches!(verify(&tampered_env, &opts), Err(VerifyError::BadSignature(_))));

    // Also test verify_json
    let json_str = env.to_json().unwrap();
    assert!(verify_json(&json_str, &opts).is_ok());
}

#[test]
fn a_service_instance_scoped_certificate_is_refused_as_a_record_delegation() {
    let master = Identity::generate().unwrap();
    let master_did = substrate::derive_did_key(&master.public_key());
    let service = Identity::generate().unwrap();

    let cert = DelegationCertificate::issue(
        &master,
        service.public_key(),
        3600,
        SCOPE_SERVICE_INSTANCE.to_string(),
    )
    .unwrap();

    let env = sign_env(
        &service,
        sample_draft(),
        master_did,
        Some(cert.to_json().unwrap()),
        cert.issued_at_secs + 10,
    );

    let opts = VerifyOptions::new(cert.issued_at_secs + 10);
    assert!(matches!(verify(&env, &opts), Err(VerifyError::BadDelegation(_))));
}

#[test]
fn verify_error_variants_coverage() {
    let key = Identity::generate().unwrap();
    let issuer = substrate::derive_did_key(&key.public_key());
    let env = sign_env(&key, sample_draft(), issuer.clone(), None, 1000);

    // UnknownEnvelopeVersion
    let mut e = env.clone();
    e.envelope_version = 99;
    assert!(matches!(
        verify(&e, &VerifyOptions::new(1000)),
        Err(VerifyError::UnknownEnvelopeVersion(99))
    ));

    // IssuerMismatch
    assert!(matches!(
        verify(&env, &VerifyOptions::new(1000).expecting("did:key:wrong")),
        Err(VerifyError::IssuerMismatch { .. })
    ));

    // IssuedInFuture
    assert!(matches!(
        verify(&env, &VerifyOptions::new(100)),
        Err(VerifyError::IssuedInFuture { .. })
    ));

    // Expired
    let mut d = sample_draft();
    d.expires_at_secs = Some(1500);
    let env_exp = sign_env(&key, d, issuer.clone(), None, 1000);
    assert!(matches!(
        verify(&env_exp, &VerifyOptions::new(1500)),
        Err(VerifyError::Expired { .. })
    ));

    // Malformed
    let mut e_mal = env.clone();
    e_mal.version = 0;
    assert!(matches!(verify(&e_mal, &VerifyOptions::new(1000)), Err(VerifyError::Malformed(_))));
}

#[test]
fn a_record_signed_under_a_still_valid_certificate_verifies_after_that_certificate_has_since_wall_clock_expired()
 {
    let master = Identity::generate().unwrap();
    let master_did = substrate::derive_did_key(&master.public_key());
    let service = Identity::generate().unwrap();

    let cert = DelegationCertificate::issue(
        &master,
        service.public_key(),
        3600,
        SCOPE_RECORD_SIGNING.to_string(),
    )
    .unwrap();

    let t0 = cert.issued_at_secs + 10;
    let env =
        sign_env(&service, sample_draft(), master_did.clone(), Some(cert.to_json().unwrap()), t0);

    // Verify far in the future (after cert expired)
    let opts = VerifyOptions::new(t0 + 100_000);
    let res = verify(&env, &opts).unwrap();
    assert_eq!(res.issuer, master_did);
    assert_eq!(res.signer_did, substrate::derive_did_key(&service.public_key()));
}

#[test]
fn a_record_dated_before_the_certificate_was_issued_is_refused() {
    let master = Identity::generate().unwrap();
    let master_did = substrate::derive_did_key(&master.public_key());
    let service = Identity::generate().unwrap();

    let cert = DelegationCertificate::issue(
        &master,
        service.public_key(),
        3600,
        SCOPE_RECORD_SIGNING.to_string(),
    )
    .unwrap();

    let env = sign_env(
        &service,
        sample_draft(),
        master_did,
        Some(cert.to_json().unwrap()),
        cert.issued_at_secs - 10,
    );

    let opts = VerifyOptions::new(cert.issued_at_secs);
    assert!(matches!(verify(&env, &opts), Err(VerifyError::BadDelegation(_))));
}

#[test]
fn a_record_dated_at_or_after_the_certificate_expires_is_refused() {
    let master = Identity::generate().unwrap();
    let master_did = substrate::derive_did_key(&master.public_key());
    let service = Identity::generate().unwrap();

    let cert = DelegationCertificate::issue(
        &master,
        service.public_key(),
        3600,
        SCOPE_RECORD_SIGNING.to_string(),
    )
    .unwrap();

    let env = sign_env(
        &service,
        sample_draft(),
        master_did,
        Some(cert.to_json().unwrap()),
        cert.expires_at_secs,
    );

    let opts = VerifyOptions::new(cert.expires_at_secs);
    assert!(matches!(verify(&env, &opts), Err(VerifyError::BadDelegation(_))));
}

struct CleanRevocationSource {
    clean_dids: std::collections::BTreeSet<String>,
    clean_records: std::collections::BTreeSet<String>,
}

impl RevocationSource for CleanRevocationSource {
    fn check_key(&self, master: &str, key: &str) -> KeyCheck {
        if self.clean_dids.contains(master) && self.clean_dids.contains(key) {
            KeyCheck::NotListed
        } else {
            KeyCheck::Unknown
        }
    }
    fn check_did(&self, did: &str) -> RevocationCheck {
        if self.clean_dids.contains(did) { RevocationCheck::Good } else { RevocationCheck::Unknown }
    }
    fn check_record(&self, record_id: &str) -> RevocationCheck {
        if self.clean_records.contains(record_id) {
            RevocationCheck::Good
        } else {
            RevocationCheck::Unknown
        }
    }
}

#[test]
fn an_unknown_did_and_an_unknown_record_verify_as_good_with_unknown_revocation_status() {
    let key = Identity::generate().unwrap();
    let issuer = substrate::derive_did_key(&key.public_key());
    let env = sign_env(&key, sample_draft(), issuer, None, 1000);

    let opts = VerifyOptions::new(1000);
    let res = verify(&env, &opts).unwrap();
    assert_eq!(res.revocation_status, RevocationStatus::Unknown);
}

#[test]
fn a_revoked_signing_key_is_a_hard_verify_error() {
    let key = Identity::generate().unwrap();
    let issuer = substrate::derive_did_key(&key.public_key());
    let env = sign_env(&key, sample_draft(), issuer.clone(), None, 1000);

    let rset = RevocationSet::new(1000).with_revoked_did(issuer.clone());

    let opts = VerifyOptions::new(1000).with_revocations(&rset);
    assert!(matches!(
        verify(&env, &opts),
        Err(VerifyError::RevokedKey(k)) if k == issuer
    ));
}

#[test]
fn a_revoked_issuer_did_is_a_hard_verify_error() {
    let master = Identity::generate().unwrap();
    let master_did = substrate::derive_did_key(&master.public_key());
    let service = Identity::generate().unwrap();

    let cert = DelegationCertificate::issue(
        &master,
        service.public_key(),
        3600,
        SCOPE_RECORD_SIGNING.to_string(),
    )
    .unwrap();

    let env = sign_env(
        &service,
        sample_draft(),
        master_did.clone(),
        Some(cert.to_json().unwrap()),
        cert.issued_at_secs + 10,
    );

    let rset = RevocationSet::new(cert.issued_at_secs + 10).with_revoked_did(master_did.clone());

    let opts = VerifyOptions::new(cert.issued_at_secs + 10).with_revocations(&rset);
    assert!(matches!(
        verify(&env, &opts),
        Err(VerifyError::RevokedKey(k)) if k == master_did
    ));
}

#[test]
fn a_revoked_record_id_is_a_hard_verify_error() {
    let key = Identity::generate().unwrap();
    let issuer = substrate::derive_did_key(&key.public_key());
    let env = sign_env(&key, sample_draft(), issuer, None, 1000);
    let rec_id = env.record_id().unwrap();

    let rset = RevocationSet::new(1000).with_revoked_record(rec_id.clone());

    let opts = VerifyOptions::new(1000).with_revocations(&rset);
    assert!(matches!(
        verify(&env, &opts),
        Err(VerifyError::RevokedRecord(r)) if r == rec_id
    ));
}

#[test]
fn a_known_clean_did_and_record_verify_as_good_with_good_revocation_status() {
    let key = Identity::generate().unwrap();
    let issuer = substrate::derive_did_key(&key.public_key());
    let env = sign_env(&key, sample_draft(), issuer.clone(), None, 1000);
    let rec_id = env.record_id().unwrap();

    let mut src = CleanRevocationSource {
        clean_dids: std::collections::BTreeSet::new(),
        clean_records: std::collections::BTreeSet::new(),
    };
    src.clean_dids.insert(issuer);
    src.clean_records.insert(rec_id);

    let opts = VerifyOptions::new(1000).with_revocations(&src);
    let res = verify(&env, &opts).unwrap();
    assert_eq!(res.revocation_status, RevocationStatus::Good);
}

#[test]
fn an_expired_envelope_is_refused_by_default() {
    let key = Identity::generate().unwrap();
    let issuer = substrate::derive_did_key(&key.public_key());
    let mut d = sample_draft();
    d.expires_at_secs = Some(1500);
    let env_exp = sign_env(&key, d, issuer, None, 1000);

    let opts = VerifyOptions::new(1500);
    assert!(matches!(
        verify(&env_exp, &opts),
        Err(VerifyError::Expired { now_secs: 1500, expires_at_secs: 1500 })
    ));
}

#[test]
fn an_expired_envelope_verifies_under_allowing_expired_with_expires_at_secs_reported() {
    let key = Identity::generate().unwrap();
    let issuer = substrate::derive_did_key(&key.public_key());
    let mut d = sample_draft();
    d.expires_at_secs = Some(1500);
    let env_exp = sign_env(&key, d, issuer.clone(), None, 1000);

    let opts = VerifyOptions::new(2000).allowing_expired();
    let res = verify(&env_exp, &opts).expect("should verify when allowing expired");
    assert_eq!(res.issuer, issuer);
    assert_eq!(res.expires_at_secs, Some(1500));
}
