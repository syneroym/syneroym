//! The records of a fixture deal beside the halves and the progress report:
//! claims, confirmations, failures, and EEP records.

use serde_json::json;

use super::{CONVERSATION, DealFixture, FACE_VALUE_MINOR, Party, record_id_of, signed_at};
use crate::{
    commitment_failure::{COMMITMENT_FAILURE_VERSION, CommitmentFailurePayload, FailureReason},
    deal::{CommitmentKind, SettlementRole},
    eep::{
        Cause, EEP_VERSION, EepPayload, EepStatus, Origin, eep_id,
        requests::{
            EEP_DECLINE_VERSION, EEP_DEMAND_VERSION, EepDeclinePayload, EepDemandPayload,
            REDEMPTION_NOTICE_SECS,
        },
    },
    fulfilment::FULFILMENT_RECEIPT_VERSION,
    intent::{self, IntentKind},
    record::{
        RECORD_COMMITMENT_FAILURE, RECORD_EEP, RECORD_EEP_DECLINE, RECORD_EEP_DEMAND,
        RECORD_FULFILMENT_RECEIPT, RECORD_STEP, RecordDraft,
    },
    step::STEP_VERSION,
    testing::sd::{PlainFulfilment, PlainStep, conceal_fulfilment, conceal_step},
    transaction::DealRole,
};

impl DealFixture {
    /// The giver's claim that it gave the commitment at `index`.
    #[must_use]
    pub fn claim(&self, index: usize) -> String {
        self.settlement(index, SettlementRole::Giver)
    }

    /// The receiver's confirmation that it got the commitment at `index`.
    #[must_use]
    pub fn confirm(&self, index: usize) -> String {
        self.settlement(index, SettlementRole::Receiver)
    }

    fn settlement(&self, index: usize, role: SettlementRole) -> String {
        if self.terms.commitments[index].kind == CommitmentKind::Currency {
            return self.payment_ack(index, role);
        }
        let giver = self.giver(index);
        let signer = match role {
            SettlementRole::Giver => self.party(giver),
            SettlementRole::Receiver => self.party(giver.other()),
        };
        let plain = PlainFulfilment {
            agreement: self.agreement.clone(),
            conversation: CONVERSATION.to_string(),
            commitment_id: self.commitment_id(index),
            counterparty_did: self.counterparty.did.clone(),
            quote_author_did: self.author.did.clone(),
            role,
            settlement_note: None,
        };
        let (payload, _) = conceal_fulfilment(plain, 3);
        signer.sign(
            RECORD_FULFILMENT_RECEIPT,
            FULFILMENT_RECEIPT_VERSION,
            &self.agreement,
            serde_json::to_value(&payload).unwrap(),
        )
    }

    /// A step of the giver of the commitment at `index`, whose extension is
    /// the step's.
    ///
    /// # Panics
    /// When the commitment has no extension.
    #[must_use]
    pub fn step(&self, index: usize) -> String {
        let extension = self.terms.commitments[index].extension.clone().unwrap();
        let plain = PlainStep {
            agreement: self.agreement.clone(),
            conversation: CONVERSATION.to_string(),
            commitment_id: self.commitment_id(index),
            counterparty_did: self.counterparty.did.clone(),
            quote_author_did: self.author.did.clone(),
            role: SettlementRole::Giver,
            step_type: format!("{}/started", extension.id),
            extension,
            data: json!({}),
        };
        let (payload, _) = conceal_step(plain, 4);
        self.party(self.giver(index)).sign(
            RECORD_STEP,
            STEP_VERSION,
            &self.agreement,
            serde_json::to_value(&payload).unwrap(),
        )
    }

    /// The failure of the commitment at `index`, signed by the party in
    /// `signer`.
    #[must_use]
    pub fn failure(&self, index: usize, signer: DealRole, reason: FailureReason) -> String {
        let payload = CommitmentFailurePayload {
            agreement: self.agreement.clone(),
            conversation: CONVERSATION.to_string(),
            commitment_id: self.commitment_id(index),
            reason,
        };
        self.party(signer).sign(
            RECORD_COMMITMENT_FAILURE,
            COMMITMENT_FAILURE_VERSION,
            &self.agreement,
            serde_json::to_value(&payload).unwrap(),
        )
    }

    /// A version of the EEP that the commitment at `index` issues or returns,
    /// signed by `signer`, naming the cause of `cause`.
    #[must_use]
    pub fn eep_version_by(
        &self,
        signer: &Party,
        holder_did: &str,
        cause: Cause,
        version: u32,
        eep: &str,
    ) -> String {
        let status = match cause {
            Cause::Returned { .. } | Cause::Split { .. } => EepStatus::Closed,
            _ => EepStatus::Live,
        };
        let payload = EepPayload {
            eep_id: eep.to_string(),
            version,
            prior: (version > 1).then(|| "rec_prior".to_string()),
            status,
            issuer_did: signer.did.clone(),
            holder_did: holder_did.to_string(),
            issuer_address: signer.did.clone(),
            currency: "INR".to_string(),
            face_value_minor: FACE_VALUE_MINOR,
            expires_at_secs: super::EXPIRES_AT,
            transferable: true,
            cause,
        };
        signer.sign_draft(RecordDraft {
            version: EEP_VERSION,
            record_type: RECORD_EEP.to_string(),
            subject: eep.to_string(),
            payload: serde_json::to_value(&payload).unwrap(),
            expires_at_secs: Some(payload.expires_at_secs),
            supersedes: None,
        })
    }

    /// Version 1 of the EEP that the `eep-issue` commitment at `index` issues.
    #[must_use]
    pub fn issued_eep(&self, index: usize) -> String {
        let giver = self.giver(index);
        let commitment_id = self.commitment_id(index);
        let origin = Origin::Issued { agreement: &self.agreement, commitment_id: &commitment_id };
        let issuer = self.party(giver);
        let id = eep_id(&issuer.did, &origin).unwrap();
        let cause = Cause::Issued { agreement: self.agreement.clone(), commitment_id };
        self.eep_version_by(issuer, &self.party(giver.other()).did, cause, 1, &id)
    }

    /// A closing or reinstated version for the `eep-return` commitment at
    /// `index`, signed by its receiver.
    #[must_use]
    pub fn returned_eep(&self, index: usize, reinstated: bool) -> String {
        let giver = self.giver(index);
        let agreement = self.agreement.clone();
        let commitment_id = self.commitment_id(index);
        let cause = if reinstated {
            Cause::Reinstated { agreement, commitment_id }
        } else {
            Cause::Returned { agreement, commitment_id }
        };
        let holder = self.party(giver).did.clone();
        self.eep_version_by(self.party(giver.other()), &holder, cause, 2, "eep_returned")
    }

    /// The holder's demand against `version`.
    ///
    /// # Panics
    /// When `version` is not an EEP version.
    #[must_use]
    pub fn demand(&self, holder: &Party, version: &str, note: Option<&str>) -> String {
        let payload_of: EepPayload = serde_json::from_value(
            syneroym_signed_record::Envelope::from_json(version).unwrap().payload,
        )
        .unwrap();
        let answer_by = signed_at() + REDEMPTION_NOTICE_SECS;
        let payload = EepDemandPayload {
            eep_id: payload_of.eep_id.clone(),
            version: payload_of.version,
            eep_record: record_id_of(version),
            issuer_did: payload_of.issuer_did,
            intent_id: intent::derive_intent_id(&holder.did, IntentKind::Offer, "demand").unwrap(),
            intent_record: "rec_intent".to_string(),
            variant_id: None,
            note: note.map(super::text),
            conversation_address: holder.did.clone(),
            reply_to: holder.did.clone(),
            answer_by_secs: answer_by,
        };
        holder.sign_draft(RecordDraft {
            version: EEP_DEMAND_VERSION,
            record_type: RECORD_EEP_DEMAND.to_string(),
            subject: payload_of.eep_id,
            payload: serde_json::to_value(&payload).unwrap(),
            expires_at_secs: Some(answer_by),
            supersedes: None,
        })
    }

    /// `issuer`'s decline of `demand`.
    ///
    /// # Panics
    /// When `demand` is not a demand.
    #[must_use]
    pub fn decline(&self, issuer: &Party, demand: &str, reason: Option<&str>) -> String {
        let envelope = syneroym_signed_record::Envelope::from_json(demand).unwrap();
        let demanded: EepDemandPayload = serde_json::from_value(envelope.payload.clone()).unwrap();
        let payload = EepDeclinePayload {
            answers: record_id_of(demand),
            eep_id: demanded.eep_id.clone(),
            version: demanded.version,
            holder_did: envelope.issuer,
            code: None,
            reason: reason.map(super::text),
        };
        issuer.sign(RECORD_EEP_DECLINE, EEP_DECLINE_VERSION, &demanded.eep_id, json!(payload))
    }
}
