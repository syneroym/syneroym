//! Unit tests for the double-spend proof.

use syneroym_identity::{Identity, substrate};
use z32;

use super::*;
use crate::record::{Envelope, RecordDraft, VerifyOptions};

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
        payload: &serde_json::Value,
        issued_at: u64,
        expires_at: Option<u64>,
    ) -> (String, VerifiedRecord) {
        let draft = RecordDraft {
            version: 1,
            record_type: record_type.to_string(),
            subject: payload
                .get("eep_id")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("eep_1")
                .to_string(),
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

fn endorsement(
    holder: &Signer,
    issuer: &str,
    version: u32,
    issued_at: u64,
    valid_until: u64,
    after: Vec<String>,
) -> (String, VerifiedRecord) {
    let payload = serde_json::json!({
        "eep_id": "eep_1",
        "version": version,
        "eep_record": "rec_v1",
        "issuer_did": issuer,
        "from_did": holder.did,
        "to_did": "did:key:zBob",
        "part_minor": null,
        "agreement": "rec_agr",
        "commitment_id": "c1",
        "valid_until_secs": valid_until,
        "after_refusals": after,
        "reply_to": "did:key:zHolderObl",
    });
    holder.sign(RECORD_ENDORSE, &payload, issued_at, Some(valid_until.max(issued_at)))
}
const RECORD_ENDORSE: &str = crate::record::RECORD_EEP_ENDORSEMENT;

fn signed<'a>(text: &'a str, rec: &'a VerifiedRecord) -> Signed<'a> {
    Signed { envelope: text, record: rec }
}

#[test]
fn a_pair_in_force_at_one_time_is_a_proof() {
    let holder = Signer::new();
    let issuer = "did:key:zIssuer";
    let (a, av) = endorsement(&holder, issuer, 1, 100, 1_000, vec![]);
    let (b, bv) = endorsement(&holder, issuer, 1, 500, 1_000, vec![]);
    assert_eq!(double_spend(&signed(&a, &av), &signed(&b, &bv), &[], None), Ok(()));
}

#[test]
fn same_record_twice_is_refused() {
    let holder = Signer::new();
    let (a, av) = endorsement(&holder, "did:key:zIssuer", 1, 100, 1_000, vec![]);
    assert_eq!(
        double_spend(&signed(&a, &av), &signed(&a, &av), &[], None),
        Err(DoubleSpendError::SameRecord)
    );
}

#[test]
fn different_versions_and_signers_are_refused() {
    let holder = Signer::new();
    let other = Signer::new();
    let issuer = "did:key:zIssuer";
    let (a, av) = endorsement(&holder, issuer, 1, 100, 1_000, vec![]);
    let (v2, v2v) = endorsement(&holder, issuer, 2, 100, 1_000, vec![]);
    assert_eq!(
        double_spend(&signed(&a, &av), &signed(&v2, &v2v), &[], None),
        Err(DoubleSpendError::NotOneVersion)
    );
    let (other_e, other_v) = endorsement(&other, issuer, 1, 100, 1_000, vec![]);
    assert_eq!(
        double_spend(&signed(&a, &av), &signed(&other_e, &other_v), &[], None),
        Err(DoubleSpendError::NotOneVersion)
    );
}

#[test]
fn a_non_endorsement_is_refused() {
    let holder = Signer::new();
    let issuer = "did:key:zIssuer";
    let (a, av) = endorsement(&holder, issuer, 1, 100, 1_000, vec![]);
    let payload = serde_json::json!({
        "acknowledges": "rec_x",
        "record_type": "eep",
        "eep_id": "eep_1",
        "version": 1,
        "issuer_did": issuer,
        "holder_did": holder.did,
    });
    let (ack, ackv) = holder.sign(crate::record::RECORD_EEP_ACKNOWLEDGEMENT, &payload, 100, None);
    assert_eq!(
        double_spend(&signed(&a, &av), &signed(&ack, &ackv), &[], None),
        Err(DoubleSpendError::NotEndorsements)
    );
}

#[test]
fn two_months_apart_without_a_used_is_not_at_one_time() {
    let holder = Signer::new();
    let issuer = "did:key:zIssuer";
    let (a, av) = endorsement(&holder, issuer, 1, 100, 1_000, vec![]);
    let later = 1_000 + ENDORSEMENT_GRACE_SECS + 10;
    let (b, bv) = endorsement(&holder, issuer, 1, later, later + 1_000, vec![]);
    assert_eq!(
        double_spend(&signed(&a, &av), &signed(&b, &bv), &[], None),
        Err(DoubleSpendError::NotAtOneTime)
    );
}

#[test]
fn a_used_version_has_no_time_rule() {
    let holder = Signer::new();
    let issuer = Signer::new();
    let id = issuer.did.clone();
    let (a, av) = endorsement(&holder, &id, 1, 100, 1_000, vec![]);
    let later = 100_000;
    let (b, bv) = endorsement(&holder, &id, 1, later, later + 1_000, vec![]);
    let used_payload = serde_json::json!({
        "eep_id": "eep_1",
        "version": 2,
        "prior": "rec_v1",
        "status": "live",
        "issuer_did": id,
        "holder_did": "did:key:zBob",
        "issuer_address": "did:key:zIssuerObl",
        "currency": "INR",
        "face_value_minor": 100,
        "expires_at_secs": later + 5_000,
        "transferable": true,
        "home_exchange": null,
        "cause": { "kind": "transferred", "endorsement": av.record_id },
    });
    let (used_text, used_v) =
        issuer.sign(crate::record::RECORD_EEP, &used_payload, later, Some(later + 5_000));
    let used = signed(&used_text, &used_v);
    assert_eq!(double_spend(&signed(&a, &av), &signed(&b, &bv), &[], Some(&used)), Ok(()));
}

#[test]
fn a_named_refusal_must_be_supplied_and_must_not_answer_the_other() {
    let holder = Signer::new();
    let issuer = Signer::new();
    let (a, av) = endorsement(&holder, &issuer.did, 1, 100, 1_000, vec!["rec_ref".to_string()]);
    let (b, bv) = endorsement(&holder, &issuer.did, 1, 200, 1_000, vec![]);
    assert_eq!(
        double_spend(&signed(&a, &av), &signed(&b, &bv), &[], None),
        Err(DoubleSpendError::RefusalMissing)
    );
    let refusal_payload = serde_json::json!({
        "eep_id": "eep_1",
        "version": 1,
        "eep_record": "rec_v1",
        "issuer_did": issuer.did,
        "holder_did": holder.did,
        "endorsement": bv.record_id,
        "reason": "endorsement-ended",
        "used_by": null,
    });
    let (r_text, r_v) =
        issuer.sign(crate::record::RECORD_EEP_REISSUE_REFUSAL, &refusal_payload, 250, None);
    // The refusal must be the named record id; with a mismatched id it is missing.
    assert_eq!(
        double_spend(&signed(&a, &av), &signed(&b, &bv), &[signed(&r_text, &r_v)], None),
        Err(DoubleSpendError::RefusalMissing)
    );
}

#[test]
fn endorsements_signed_by_another_key_are_not_endorsements() {
    let holder = Signer::new();
    let thief = Signer::new();
    let issuer = "did:key:zIssuer";
    let payload = serde_json::json!({
        "eep_id": "eep_1",
        "version": 1,
        "eep_record": "rec_v1",
        "issuer_did": issuer,
        "from_did": holder.did,
        "to_did": "did:key:zBob",
        "part_minor": null,
        "agreement": "rec_agr",
        "commitment_id": "c1",
        "valid_until_secs": 1_000,
        "after_refusals": [],
        "reply_to": "did:key:zHolderObl",
    });
    let (a, av) = thief.sign(RECORD_ENDORSE, &payload, 100, Some(1_000));
    let (b, bv) = thief.sign(RECORD_ENDORSE, &payload, 500, Some(1_000));
    assert_eq!(
        double_spend(&signed(&a, &av), &signed(&b, &bv), &[], None),
        Err(DoubleSpendError::NotEndorsements)
    );
}

#[test]
fn a_named_refusal_must_be_signed_by_the_issuer_and_name_the_version() {
    let holder = Signer::new();
    let issuer = Signer::new();
    let (b, bv) = endorsement(&holder, &issuer.did, 1, 100, 1_000, vec![]);
    let refusal_payload = serde_json::json!({
        "eep_id": "eep_1",
        "version": 1,
        "eep_record": "rec_v1",
        "issuer_did": issuer.did,
        "holder_did": holder.did,
        "endorsement": bv.record_id,
        "reason": "endorsement-ended",
        "used_by": null,
    });
    let (_wrong_text, wrong_v) =
        holder.sign(crate::record::RECORD_EEP_REISSUE_REFUSAL, &refusal_payload, 50, None);
    let (a, av) = endorsement(&holder, &issuer.did, 1, 200, 1_000, vec![wrong_v.record_id.clone()]);
    assert_eq!(
        double_spend(&signed(&a, &av), &signed(&b, &bv), &[signed("", &wrong_v)], None),
        Err(DoubleSpendError::RefusalMissing)
    );

    let mut wrong_version = refusal_payload;
    wrong_version["version"] = serde_json::json!(2);
    let (ref_text, ref_v) =
        issuer.sign(crate::record::RECORD_EEP_REISSUE_REFUSAL, &wrong_version, 50, None);
    let (a2, av2) = endorsement(&holder, &issuer.did, 1, 200, 1_000, vec![ref_v.record_id.clone()]);
    assert_eq!(
        double_spend(&signed(&a2, &av2), &signed(&b, &bv), &[signed(&ref_text, &ref_v)], None),
        Err(DoubleSpendError::RefusalMissing)
    );
}

#[test]
fn a_used_version_must_be_signed_by_the_issuer_and_follow_the_endorsement() {
    let holder = Signer::new();
    let issuer = Signer::new();
    let id = issuer.did.clone();
    let (a, av) = endorsement(&holder, &id, 1, 100, 1_000, vec![]);
    let (b, bv) = endorsement(&holder, &id, 1, 500, 1_000, vec![]);
    let used_payload = serde_json::json!({
        "eep_id": "eep_1",
        "version": 2,
        "prior": "rec_v1",
        "status": "live",
        "issuer_did": id,
        "holder_did": "did:key:zBob",
        "issuer_address": "did:key:zIssuerObl",
        "currency": "INR",
        "face_value_minor": 100,
        "expires_at_secs": 6_000,
        "transferable": true,
        "home_exchange": null,
        "cause": { "kind": "transferred", "endorsement": av.record_id },
    });
    let (wrong_text, wrong_v) =
        holder.sign(crate::record::RECORD_EEP, &used_payload, 600, Some(6_000));
    assert_eq!(
        double_spend(&signed(&a, &av), &signed(&b, &bv), &[], Some(&signed(&wrong_text, &wrong_v))),
        Err(DoubleSpendError::NotOneVersion)
    );
    let mut wrong_version = used_payload;
    wrong_version["version"] = serde_json::json!(3);
    let (v_text, v_v) = issuer.sign(crate::record::RECORD_EEP, &wrong_version, 600, Some(6_000));
    assert_eq!(
        double_spend(&signed(&a, &av), &signed(&b, &bv), &[], Some(&signed(&v_text, &v_v))),
        Err(DoubleSpendError::NotOneVersion)
    );
}

#[test]
fn a_pair_where_one_names_a_refusal_of_the_other_is_refused() {
    let holder = Signer::new();
    let issuer = Signer::new();
    let (b, bv) = endorsement(&holder, &issuer.did, 1, 100, 1_000, vec![]);
    let refusal_payload = serde_json::json!({
        "eep_id": "eep_1",
        "version": 1,
        "eep_record": "rec_v1",
        "issuer_did": issuer.did,
        "holder_did": holder.did,
        "endorsement": bv.record_id,
        "reason": "endorsement-ended",
        "used_by": null,
    });
    let (r_text, r_v) =
        issuer.sign(crate::record::RECORD_EEP_REISSUE_REFUSAL, &refusal_payload, 200, None);
    let (a, av) = endorsement(&holder, &issuer.did, 1, 300, 1_000, vec![r_v.record_id.clone()]);
    assert_eq!(
        double_spend(&signed(&a, &av), &signed(&b, &bv), &[signed(&r_text, &r_v)], None),
        Err(DoubleSpendError::AnsweredBefore)
    );
}
