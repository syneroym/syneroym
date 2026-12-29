//! The records a party publishes about a fixture deal.

use super::{DealFixture, signed_at};
use crate::{
    deal::LocalText,
    lang::LangTag,
    presentation::{PRESENTATION_VERSION, Presentation},
    record::{
        RECORD_EVIDENCE, RECORD_FINAL_PROOF, RECORD_OPINION, RECORD_OPINION_STATE_REQUEST,
        RECORD_RESPONSE, RECORD_WITHDRAWAL, RecordDraft,
    },
    reputation::records::{
        EVIDENCE_VERSION, EvidencePayload, FINAL_PROOF_VERSION, FinalProofPayload,
        OPINION_STATE_REQUEST_VERSION, OPINION_VERSION, OpinionPayload, OpinionStateRequestPayload,
        RESPONSE_VERSION, ResponsePayload, Target, WITHDRAWAL_VERSION, WithdrawalLabel,
        WithdrawalPayload, agreement_key,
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

/// What an opinion holds beside the two receipt halves.
#[derive(Debug, Default, Clone)]
pub struct OpinionOptions {
    pub rating: Option<u8>,
    /// "fine work" when empty.
    pub text: String,
    /// The progress report, or more records than an opinion may hold.
    pub records: Vec<String>,
    pub step: Option<String>,
    /// A deal with no home exchange has none.
    pub no_home_exchange: bool,
    pub supersedes: Option<String>,
}

fn english(text: &str) -> LocalText {
    LocalText::plain(LangTag::parse("en").unwrap(), text)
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
        self.answer(subject, Target::Evidence, options)
    }

    fn answer(&self, subject: DealRole, target: Target, options: ResponseOptions) -> String {
        let signer = self.party(subject);
        let payload = ResponsePayload {
            agreement: self.agreement.clone(),
            target,
            author_did: self.party(subject.other()).did.clone(),
            text: english("my side of it"),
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
        self.taken_back(publisher, Target::Evidence, label)
    }

    fn taken_back(&self, by: DealRole, target: Target, label: WithdrawalLabel) -> String {
        let subject = self.party(by.other()).did.clone();
        let payload = WithdrawalPayload {
            agreement: self.agreement.clone(),
            subject_did: subject.clone(),
            target,
            label,
        };
        self.party(by).sign_draft(RecordDraft {
            version: WITHDRAWAL_VERSION,
            record_type: RECORD_WITHDRAWAL.to_string(),
            subject,
            payload: serde_json::to_value(&payload).unwrap(),
            expires_at_secs: None,
            supersedes: None,
        })
    }

    /// The opinion of the party in `author` about the other party.
    #[must_use]
    pub fn opinion(&self, author: DealRole, options: OpinionOptions) -> String {
        let mut records = self.halves().to_vec();
        records.extend(options.records);
        let subject = self.party(author.other()).did.clone();
        let text = if options.text.is_empty() { "fine work" } else { &options.text };
        let payload = OpinionPayload {
            agreement: self.agreement.clone(),
            subject_did: subject.clone(),
            home_exchange: (!options.no_home_exchange).then(|| self.home_exchange.clone()),
            rating: options.rating,
            text: english(text),
            step: options.step,
            presentation: Presentation {
                presentation_version: PRESENTATION_VERSION,
                records,
                disclosures: Vec::new(),
            },
        };
        self.party(author).sign_draft(RecordDraft {
            version: OPINION_VERSION,
            record_type: RECORD_OPINION.to_string(),
            subject,
            payload: serde_json::to_value(&payload).unwrap(),
            expires_at_secs: None,
            supersedes: options.supersedes,
        })
    }

    /// The answer of the party in `subject` to the other party's opinion.
    #[must_use]
    pub fn opinion_response(&self, subject: DealRole, options: ResponseOptions) -> String {
        self.answer(subject, Target::Opinion, options)
    }

    /// The withdrawal by the party in `author` of its opinion.
    #[must_use]
    pub fn opinion_withdrawal(&self, author: DealRole, label: WithdrawalLabel) -> String {
        self.taken_back(author, Target::Opinion, label)
    }

    /// The final proof of the party in `signer`, with `snapshot` as the report.
    #[must_use]
    pub fn final_proof(&self, signer: DealRole, snapshot: String) -> String {
        let mut records = self.halves().to_vec();
        records.push(snapshot);
        let payload = FinalProofPayload {
            agreement: self.agreement.clone(),
            home_exchange: self.home_exchange.clone(),
            presentation: Presentation {
                presentation_version: PRESENTATION_VERSION,
                records,
                disclosures: Vec::new(),
            },
        };
        let signer = self.party(signer);
        signer.sign(
            RECORD_FINAL_PROOF,
            FINAL_PROOF_VERSION,
            &signer.did,
            serde_json::to_value(&payload).unwrap(),
        )
    }

    /// The request of the party in `asker`, sent by the service `caller` to
    /// this deal's exchange.
    #[must_use]
    pub fn state_request(&self, asker: DealRole, caller: &str, issued_at_secs: u64) -> String {
        let asker = self.party(asker);
        let payload = OpinionStateRequestPayload {
            agreement_key: agreement_key(&self.agreement, &asker.did),
            exchange: self.home_exchange.clone(),
            caller: caller.to_string(),
            issued_at_secs,
        };
        asker.sign(
            RECORD_OPINION_STATE_REQUEST,
            OPINION_STATE_REQUEST_VERSION,
            &asker.did,
            serde_json::to_value(&payload).unwrap(),
        )
    }

    /// The time the fixture signs records at.
    #[must_use]
    pub fn now() -> u64 {
        signed_at()
    }
}
