use serde_json::{Value, json};
use syneroym_identity::{
    Identity,
    delegation::{DelegationCertificate, SCOPE_RECORD_SIGNING},
    substrate::derive_did_key,
};
use syneroym_signed_record::{Envelope, RecordDraft};

use super::*;
use crate::{
    eep::{
        AcknowledgedType, Cause, EEP_VERSION, EepAcknowledgementPayload, EepPayload, EepStatus,
        Origin, eep_id,
        requests::{
            DeclineCode, EEP_DECLINE_VERSION, EEP_DEMAND_VERSION, EEP_HOLDINGS_REQUEST_VERSION,
            EEP_SPLIT_REQUEST_VERSION, EVIDENCE_MAX_AGE_SECS, EepDeclinePayload, EepDemandPayload,
            EepHoldingsRequestPayload, EepSplitRequestPayload, REDEMPTION_NOTICE_SECS,
            SplitPartRequest,
        },
    },
    intent::{self, IntentKind},
    record::{
        self, RECORD_EEP, RECORD_EEP_ACKNOWLEDGEMENT, RECORD_EEP_DECLINE, RECORD_EEP_DEMAND,
        RECORD_EEP_HOLDINGS_REQUEST, RECORD_EEP_SPLIT_REQUEST, VerifiedRecord, VerifyOptions,
    },
};

struct Signer {
    service: Identity,
    master_did: String,
    cert_json: String,
    cert_issued_at: u64,
}

fn signer() -> Signer {
    let master = Identity::generate().unwrap();
    let service = Identity::generate().unwrap();
    let cert = DelegationCertificate::issue(
        &master,
        service.public_key(),
        86_400 * 60,
        SCOPE_RECORD_SIGNING.to_string(),
    )
    .unwrap();
    Signer {
        service,
        master_did: derive_did_key(&master.public_key()),
        cert_json: cert.to_json().unwrap(),
        cert_issued_at: cert.issued_at_secs,
    }
}

impl Signer {
    fn sign(
        &self,
        record_type: &str,
        version: u32,
        subject: &str,
        payload: Value,
        issued_at: u64,
        expires_at: Option<u64>,
    ) -> (VerifiedRecord, String) {
        let draft = RecordDraft {
            version,
            record_type: record_type.to_string(),
            subject: subject.to_string(),
            payload,
            expires_at_secs: expires_at,
            supersedes: None,
        };
        let (mut env, bytes) = Envelope::unsigned(
            draft,
            self.master_did.clone(),
            Some(self.cert_json.clone()),
            issued_at,
        )
        .unwrap();
        let sig = z32::encode(&self.service.sign(&bytes).to_bytes());
        env.attach_signature(sig).unwrap();
        let json_str = env.to_json().unwrap();
        let verified =
            record::verify_json(&json_str, &VerifyOptions::new(issued_at).allowing_expired())
                .unwrap();
        (verified, json_str)
    }
}

struct Fixture {
    issuer: Signer,
    holder: Signer,
    other: Signer,
    at: u64,
    issuer_addr: &'static str,
    holder_addr: &'static str,
    eep_v: VerifiedRecord,
    eep_id_str: String,
    intent_id: String,
}

impl Fixture {
    fn new() -> Self {
        let issuer = signer();
        let holder = signer();
        let other = signer();
        let at = issuer.cert_issued_at.max(holder.cert_issued_at).max(other.cert_issued_at) + 100;
        let issuer_addr = "did:key:zIssuerObl";
        let holder_addr = "did:key:zHolderObl";
        let eep_id_str = eep_id(
            &issuer.master_did,
            &Origin::Issued { agreement: "rec_agreement_1", commitment_id: "c1" },
        )
        .unwrap();
        let expires_at = at + 30 * 86_400;
        let payload = EepPayload {
            eep_id: eep_id_str.clone(),
            version: 1,
            prior: None,
            status: EepStatus::Live,
            issuer_did: issuer.master_did.clone(),
            holder_did: holder.master_did.clone(),
            issuer_address: issuer_addr.to_string(),
            currency: "INR".to_string(),
            face_value_minor: 30_000,
            expires_at_secs: expires_at,
            transferable: true,
            home_exchange: None,
            cause: Cause::Issued {
                agreement: "rec_agreement_1".to_string(),
                commitment_id: "c1".to_string(),
            },
        };
        let (eep_v, _) =
            issuer.sign(RECORD_EEP, EEP_VERSION, &eep_id_str, json!(payload), at, Some(expires_at));
        let intent_id =
            intent::derive_intent_id(&issuer.master_did, IntentKind::Offer, "tea").unwrap();
        Self { issuer, holder, other, at, issuer_addr, holder_addr, eep_v, eep_id_str, intent_id }
    }

    fn sign_version(&self, version: u32, holder_did: &str) -> VerifiedRecord {
        let expires_at = self.at + 30 * 86_400;
        let payload = EepPayload {
            eep_id: self.eep_id_str.clone(),
            version,
            prior: Some(self.eep_v.record_id.clone()),
            status: EepStatus::Live,
            issuer_did: self.issuer.master_did.clone(),
            holder_did: holder_did.to_string(),
            issuer_address: self.issuer_addr.to_string(),
            currency: "INR".to_string(),
            face_value_minor: 30_000,
            expires_at_secs: expires_at,
            transferable: true,
            home_exchange: None,
            cause: Cause::Reinstated {
                agreement: "rec_agreement_1".to_string(),
                commitment_id: "c1".to_string(),
            },
        };
        self.issuer
            .sign(
                RECORD_EEP,
                EEP_VERSION,
                &self.eep_id_str,
                json!(payload),
                self.at,
                Some(expires_at),
            )
            .0
    }

    fn sign_demand(&self, signer: &Signer) -> (EepDemandPayload, VerifiedRecord, String) {
        let p = EepDemandPayload {
            eep_id: self.eep_id_str.clone(),
            version: 1,
            eep_record: self.eep_v.record_id.clone(),
            issuer_did: self.issuer.master_did.clone(),
            intent_id: self.intent_id.clone(),
            intent_record: "rec_int_1".to_string(),
            variant_id: None,
            note: None,
            conversation_address: "did:key:zHolderConv".to_string(),
            reply_to: self.holder_addr.to_string(),
            answer_by_secs: self.at + REDEMPTION_NOTICE_SECS,
        };
        let (v, raw) = signer.sign(
            RECORD_EEP_DEMAND,
            EEP_DEMAND_VERSION,
            &self.eep_id_str,
            json!(p),
            self.at,
            Some(p.answer_by_secs),
        );
        (p, v, raw)
    }
}

fn facts_for(dest: &str, stored_at: u64, method: &str, params: Value) -> CheckedDepositFacts {
    CheckedDepositFacts {
        destination: dest.to_string(),
        sender: "did:key:zSender".to_string(),
        mailbox: "did:key:zMailbox".to_string(),
        stored_at_secs: stored_at,
        request: json!({ "method": method, "params": params }).to_string(),
        sender_key_good: true,
        final_delivered_at: None,
    }
}

#[test]
fn check_record_demand_row_and_failures() {
    let f = Fixture::new();
    let (d_payload, demand_v, demand_raw) = f.sign_demand(&f.holder);
    let d_facts = facts_for(
        f.issuer_addr,
        f.at + 60,
        "obligation.demand",
        json!({ "demand": demand_raw, "version": "v" }),
    );
    assert_eq!(
        check_record(EvidenceRow::Demand, &d_facts, &demand_v, &demand_raw, &f.eep_v),
        Ok(())
    );

    let bad_method =
        facts_for(f.issuer_addr, f.at + 60, "obligation.split", json!({ "demand": demand_raw }));
    assert!(matches!(
        check_record(EvidenceRow::Demand, &bad_method, &demand_v, &demand_raw, &f.eep_v),
        Err(EvidenceError::RecordMismatch(_))
    ));
    let bad_place =
        facts_for(f.issuer_addr, f.at + 60, "obligation.demand", json!({ "request": demand_raw }));
    assert!(matches!(
        check_record(EvidenceRow::Demand, &bad_place, &demand_v, &demand_raw, &f.eep_v),
        Err(EvidenceError::RecordMismatch(_))
    ));
    let bad_dest = facts_for(
        "did:key:zWrongObl",
        f.at + 60,
        "obligation.demand",
        json!({ "demand": demand_raw }),
    );
    assert!(matches!(
        check_record(EvidenceRow::Demand, &bad_dest, &demand_v, &demand_raw, &f.eep_v),
        Err(EvidenceError::BindingMismatch(_))
    ));

    let (_, forged_d, forged_raw) = f.sign_demand(&f.other);
    let forged_facts =
        facts_for(f.issuer_addr, f.at + 60, "obligation.demand", json!({ "demand": forged_raw }));
    assert!(matches!(
        check_record(EvidenceRow::Demand, &forged_facts, &forged_d, &forged_raw, &f.eep_v),
        Err(EvidenceError::RecordMismatch(_))
    ));

    // A binding of another version does not let a non-holder sign the demand.
    let later = f.sign_version(2, &f.other.master_did);
    let (_, other_d, other_raw) = f.sign_demand(&f.other);
    let other_facts =
        facts_for(f.issuer_addr, f.at + 60, "obligation.demand", json!({ "demand": other_raw }));
    assert!(matches!(
        check_record(EvidenceRow::Demand, &other_facts, &other_d, &other_raw, &later),
        Err(EvidenceError::BindingMismatch(_))
    ));

    let too_old = facts_for(
        f.issuer_addr,
        f.at + EVIDENCE_MAX_AGE_SECS + 1,
        "obligation.demand",
        json!({ "demand": demand_raw }),
    );
    assert_eq!(
        check_record(EvidenceRow::Demand, &too_old, &demand_v, &demand_raw, &f.eep_v),
        Err(EvidenceError::RecordTooOld)
    );

    let past_deadline = facts_for(
        f.issuer_addr,
        d_payload.answer_by_secs + 1,
        "obligation.demand",
        json!({ "demand": demand_raw }),
    );
    assert_eq!(
        check_record(EvidenceRow::Demand, &past_deadline, &demand_v, &demand_raw, &f.eep_v),
        Err(EvidenceError::AfterAnswerBy)
    );
}

#[test]
fn check_record_split_and_holdings_rows() {
    let f = Fixture::new();

    // SplitRequest
    let s_payload = EepSplitRequestPayload {
        eep_id: f.eep_id_str.clone(),
        version: 1,
        eep_record: f.eep_v.record_id.clone(),
        issuer_did: f.issuer.master_did.clone(),
        parts: vec![
            SplitPartRequest { face_value_minor: 10_000, holder_did: None },
            SplitPartRequest { face_value_minor: 20_000, holder_did: None },
        ],
        endorsement: None,
        reply_to: f.holder_addr.to_string(),
    };
    let (split_v, split_raw) = f.holder.sign(
        RECORD_EEP_SPLIT_REQUEST,
        EEP_SPLIT_REQUEST_VERSION,
        &f.eep_id_str,
        json!(s_payload),
        f.at,
        None,
    );
    let s_facts =
        facts_for(f.issuer_addr, f.at + 60, "obligation.split", json!({ "request": split_raw }));
    assert_eq!(
        check_record(EvidenceRow::SplitRequest, &s_facts, &split_v, &split_raw, &f.eep_v),
        Ok(())
    );

    let later = f.sign_version(2, &f.other.master_did);
    let (other_split_v, other_split_raw) = f.other.sign(
        RECORD_EEP_SPLIT_REQUEST,
        EEP_SPLIT_REQUEST_VERSION,
        &f.eep_id_str,
        json!(EepSplitRequestPayload {
            eep_id: f.eep_id_str.clone(),
            version: 1,
            eep_record: f.eep_v.record_id.clone(),
            issuer_did: f.issuer.master_did.clone(),
            parts: vec![
                SplitPartRequest { face_value_minor: 10_000, holder_did: None },
                SplitPartRequest { face_value_minor: 20_000, holder_did: None },
            ],
            endorsement: None,
            reply_to: f.holder_addr.to_string(),
        }),
        f.at,
        None,
    );
    let other_split_facts = facts_for(
        f.issuer_addr,
        f.at + 60,
        "obligation.split",
        json!({ "request": other_split_raw }),
    );
    assert!(matches!(
        check_record(
            EvidenceRow::SplitRequest,
            &other_split_facts,
            &other_split_v,
            &other_split_raw,
            &later
        ),
        Err(EvidenceError::BindingMismatch(_))
    ));

    // HoldingsRequest
    let h_payload = EepHoldingsRequestPayload {
        issuer_did: f.issuer.master_did.clone(),
        reply_to: f.holder_addr.to_string(),
    };
    let (hold_v, hold_raw) = f.holder.sign(
        RECORD_EEP_HOLDINGS_REQUEST,
        EEP_HOLDINGS_REQUEST_VERSION,
        &f.issuer.master_did,
        json!(h_payload),
        f.at,
        None,
    );
    let h_facts =
        facts_for(f.issuer_addr, f.at + 60, "obligation.holdings", json!({ "request": hold_raw }));
    assert_eq!(
        check_record(EvidenceRow::HoldingsRequest, &h_facts, &hold_v, &hold_raw, &f.eep_v),
        Ok(())
    );
}

#[test]
fn check_record_ack_and_decline_rows() {
    let f = Fixture::new();

    // Acknowledgement
    let a_payload = EepAcknowledgementPayload {
        acknowledges: f.eep_v.record_id.clone(),
        record_type: AcknowledgedType::Eep,
        eep_id: f.eep_id_str.clone(),
        version: 1,
        issuer_did: f.issuer.master_did.clone(),
        holder_did: f.holder.master_did.clone(),
    };
    let (ack_v, ack_raw) = f.holder.sign(
        RECORD_EEP_ACKNOWLEDGEMENT,
        1,
        &f.eep_v.record_id,
        json!(a_payload),
        f.at,
        None,
    );
    let a_facts = facts_for(
        f.issuer_addr,
        f.at + 60,
        "obligation.acknowledge",
        json!({ "acknowledgements": [ack_raw], "versions": [] }),
    );
    assert_eq!(
        check_record(EvidenceRow::Acknowledgement, &a_facts, &ack_v, &ack_raw, &f.eep_v),
        Ok(())
    );

    // Decline
    let (_, demand_v, _) = f.sign_demand(&f.holder);
    let decl_payload = EepDeclinePayload {
        answers: demand_v.record_id.clone(),
        eep_id: f.eep_id_str.clone(),
        version: 1,
        holder_did: f.holder.master_did.clone(),
        code: Some(DeclineCode::EepClosed),
        reason: None,
    };
    let (decl_v, decl_raw) = f.issuer.sign(
        RECORD_EEP_DECLINE,
        EEP_DECLINE_VERSION,
        &f.eep_id_str,
        json!(decl_payload),
        f.at,
        None,
    );
    let decl_facts = facts_for(
        f.holder_addr,
        f.at + 60,
        "obligation.deliver",
        json!({ "answers": demand_v.record_id, "records": [decl_raw] }),
    );
    assert_eq!(
        check_record(EvidenceRow::Decline, &decl_facts, &decl_v, &decl_raw, &demand_v),
        Ok(())
    );
    let (forged_decl_v, forged_decl_raw) = f.other.sign(
        RECORD_EEP_DECLINE,
        EEP_DECLINE_VERSION,
        &f.eep_id_str,
        json!(decl_payload),
        f.at,
        None,
    );
    let forged_facts = facts_for(
        f.holder_addr,
        f.at + 60,
        "obligation.deliver",
        json!({ "answers": demand_v.record_id, "records": [forged_decl_raw] }),
    );
    assert!(matches!(
        check_record(
            EvidenceRow::Decline,
            &forged_facts,
            &forged_decl_v,
            &forged_decl_raw,
            &demand_v
        ),
        Err(EvidenceError::RecordMismatch(_))
    ));
}

#[test]
fn check_record_ack_refuses_a_binding_of_another_version() {
    let f = Fixture::new();
    let later = f.sign_version(2, &f.other.master_did);
    let payload = EepAcknowledgementPayload {
        acknowledges: f.eep_v.record_id.clone(),
        record_type: AcknowledgedType::Eep,
        eep_id: f.eep_id_str.clone(),
        version: 1,
        issuer_did: f.issuer.master_did.clone(),
        holder_did: f.other.master_did.clone(),
    };
    let (ack_v, ack_raw) =
        f.other.sign(RECORD_EEP_ACKNOWLEDGEMENT, 1, &f.eep_v.record_id, json!(payload), f.at, None);
    let facts = facts_for(
        f.issuer_addr,
        f.at + 60,
        "obligation.acknowledge",
        json!({ "acknowledgements": [ack_raw], "versions": [] }),
    );
    assert!(matches!(
        check_record(EvidenceRow::Acknowledgement, &facts, &ack_v, &ack_raw, &later),
        Err(EvidenceError::BindingMismatch(_))
    ));
}
