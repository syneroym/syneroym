//! The records a party publishes about a fixture deal.

use super::{DealFixture, signed_at};
use crate::{
    deal::LocalText,
    lang::LangTag,
    presentation::{PRESENTATION_VERSION, Presentation},
    record::{RECORD_EVIDENCE, RECORD_RESPONSE, RECORD_WITHDRAWAL, RecordDraft},
    reputation::records::{
        EVIDENCE_VERSION, EvidencePayload, RESPONSE_VERSION, ResponsePayload, Target,
        WITHDRAWAL_VERSION, WithdrawalLabel, WithdrawalPayload,
    },
    transaction::DealRole,
};

/// What an evidence record holds beside the two receipt halves.
#[derive(Debug, Default, Clone)]
pub struct EvidenceOptions {
    pub records: Vec<String>,
    pub eep_records: Vec<String>,
    pub not_received: Vec<String>,
    pub supersedes: Option<String>,
}

#[derive(Debug, Default, Clone)]
pub struct ResponseOptions {
    pub records: Vec<String>,
    pub eep_records: Vec<String>,
    pub supersedes: Option<String>,
}

impl DealFixture {
    /// An evidence record of this deal that the party in `publisher` signs
    /// about the other party.
    #[must_use]
    pub fn evidence(&self, publisher: DealRole, options: EvidenceOptions) -> String {
        let mut records = self.halves().to_vec();
        records.extend(options.records);
        let subject = self.party(publisher.other()).did.clone();
        let payload = EvidencePayload {
            agreement: self.agreement.clone(),
            subject_did: subject.clone(),
            home_exchange: self.home_exchange.clone(),
            presentation: Presentation {
                presentation_version: PRESENTATION_VERSION,
                records,
                disclosures: Vec::new(),
            },
            eep_records: options.eep_records,
            not_received: options.not_received,
        };
        self.party(publisher).sign_draft(RecordDraft {
            version: EVIDENCE_VERSION,
            record_type: RECORD_EVIDENCE.to_string(),
            subject,
            payload: serde_json::to_value(&payload).unwrap(),
            expires_at_secs: None,
            supersedes: options.supersedes,
        })
    }

    /// The answer of the party in `subject` to the other party's evidence.
    #[must_use]
    pub fn response(&self, subject: DealRole, options: ResponseOptions) -> String {
        let signer = self.party(subject);
        let payload = ResponsePayload {
            agreement: self.agreement.clone(),
            target: Target::Evidence,
            author_did: self.party(subject.other()).did.clone(),
            text: LocalText::plain(LangTag::parse("en").unwrap(), "my side of it"),
            records: options.records,
            eep_records: options.eep_records,
        };
        signer.sign_draft(RecordDraft {
            version: RESPONSE_VERSION,
            record_type: RECORD_RESPONSE.to_string(),
            subject: signer.did.clone(),
            payload: serde_json::to_value(&payload).unwrap(),
            expires_at_secs: None,
            supersedes: options.supersedes,
        })
    }

    /// The withdrawal by the party in `publisher` of its evidence record.
    #[must_use]
    pub fn withdrawal(&self, publisher: DealRole, label: WithdrawalLabel) -> String {
        let subject = self.party(publisher.other()).did.clone();
        let payload = WithdrawalPayload {
            agreement: self.agreement.clone(),
            subject_did: subject.clone(),
            target: Target::Evidence,
            label,
        };
        self.party(publisher).sign_draft(RecordDraft {
            version: WITHDRAWAL_VERSION,
            record_type: RECORD_WITHDRAWAL.to_string(),
            subject,
            payload: serde_json::to_value(&payload).unwrap(),
            expires_at_secs: None,
            supersedes: None,
        })
    }

    /// The time the fixture signs records at.
    #[must_use]
    pub fn now() -> u64 {
        signed_at()
    }
}
