//! Signed deals for tests: two parties, their receipt halves, the writer's
//! progress report, settlement records, EEP records, and the records that a
//! party publishes about the deal. Every record is signed the way records are
//! signed in use, so that each check runs on real signatures.

use std::sync::Arc;

use serde_json::{Value, json};
use syneroym_identity::{
    Identity,
    delegation::{DelegationCertificate, SCOPE_RECORD_SIGNING},
    substrate::derive_did_key,
};
use syneroym_signed_record::{Envelope, RecordDraft};

use crate::{
    clock,
    deal::{
        Answers, Commitment, CommitmentKind, DealTerms, LocalText, ResourceKind, SettlementRole,
        sd::SignedTerms, transition::CommitmentState,
    },
    lang::LangTag,
    payment::PAYMENT_ACKNOWLEDGEMENT_VERSION,
    progress::{
        AGREEMENT_PROGRESS_VERSION, AgreementProgressPayload, AgreementState, CommitmentProgress,
        FormedAs,
    },
    record::{
        RECORD_AGREEMENT_PROGRESS, RECORD_AGREEMENT_RECEIPT, RECORD_PAYMENT_ACKNOWLEDGEMENT,
        RECORD_QUOTE,
    },
    testing::sd::{PlainPaymentAck, PlainQuote, conceal_payment_ack, conceal_quote},
    transaction::{
        AGREEMENT_RECEIPT_VERSION, AgreementReceiptPayload, DealRole, QUOTE_VERSION,
        derive_quote_id,
    },
};

mod host;
mod records;
mod reputation;

pub use reputation::{EvidenceOptions, OpinionOptions, ResponseOptions};

pub const CONVERSATION: &str = "conv_0123456789abcdef0123456789abcdef";
pub const FACE_VALUE_MINOR: i64 = 50_000;
const EXPIRES_AT: u64 = 4_000_000_000;
const QUOTE_LIFE_SECS: u64 = 30 * 86_400;

/// A party that signs as records are signed in use: by a delegated key, with
/// the certificate inside the envelope.
#[derive(Debug, Clone)]
pub struct Party {
    pub did: String,
    service: Arc<Identity>,
    certificate: String,
    /// The time this party signs at. It is read once, so that a record signed
    /// twice is the same record, and a time written into a payload agrees with
    /// the time of its signature.
    signed_at: u64,
}

impl Default for Party {
    fn default() -> Self {
        Self::new()
    }
}

impl Party {
    /// # Panics
    /// When the certificate cannot be made.
    #[must_use]
    pub fn new() -> Self {
        Self::of(&Identity::generate().unwrap())
    }

    /// A party whose master key the caller holds, so that a host under test
    /// and the records of the other party agree on who it is.
    ///
    /// # Panics
    /// When the certificate cannot be made.
    #[must_use]
    pub fn of(master: &Identity) -> Self {
        let service = Identity::generate().unwrap();
        let certificate = DelegationCertificate::issue(
            master,
            service.public_key(),
            86_400 * 365,
            SCOPE_RECORD_SIGNING.to_string(),
        )
        .unwrap();
        Self {
            did: derive_did_key(&master.public_key()),
            service: Arc::new(service),
            certificate: certificate.to_json().unwrap(),
            signed_at: signed_at(),
        }
    }

    /// The same party, which signs at `at_secs`.
    #[must_use]
    pub fn signing_at(mut self, at_secs: u64) -> Self {
        self.signed_at = at_secs;
        self
    }

    /// Signs `payload`, with no end time.
    #[must_use]
    pub fn sign(&self, record_type: &str, version: u32, subject: &str, payload: Value) -> String {
        self.sign_draft(RecordDraft {
            version,
            record_type: record_type.to_string(),
            subject: subject.to_string(),
            payload,
            expires_at_secs: None,
            supersedes: None,
        })
    }

    /// The time of every record that this party signs.
    #[must_use]
    pub fn signed_at(&self) -> u64 {
        self.signed_at
    }

    /// # Panics
    /// When the draft cannot be signed.
    #[must_use]
    pub fn sign_draft(&self, draft: RecordDraft) -> String {
        self.sign_draft_at(draft, self.signed_at)
    }

    fn sign_draft_at(&self, draft: RecordDraft, at_secs: u64) -> String {
        let (mut env, bytes) =
            Envelope::unsigned(draft, self.did.clone(), Some(self.certificate.clone()), at_secs)
                .unwrap();
        env.attach_signature(z32::encode(&self.service.sign(&bytes).to_bytes())).unwrap();
        env.to_json().unwrap()
    }
}

/// After the certificates were issued, which is now.
#[must_use]
pub fn signed_at() -> u64 {
    clock::now_secs() + 60
}

/// The record id of a signed envelope.
///
/// # Panics
/// When the text is not an envelope.
#[must_use]
pub fn record_id_of(envelope: &str) -> String {
    Envelope::from_json(envelope).unwrap().record_id().unwrap()
}

fn text(value: &str) -> LocalText {
    LocalText::plain(LangTag::parse("en").unwrap(), value)
}

/// One formed deal between a writer (the quote author) and a counterparty.
#[derive(Debug)]
pub struct DealFixture {
    pub author: Party,
    pub counterparty: Party,
    pub agreement: String,
    /// The signed quote that the agreement id names.
    pub quote: String,
    pub home_exchange: String,
    pub terms: SignedTerms,
}

impl DealFixture {
    /// A deal with one commitment for each `(giver, kind)`, at `home_exchange`.
    #[must_use]
    pub fn new(home_exchange: &str, owed: &[(DealRole, CommitmentKind)]) -> Self {
        Self::between(Party::new(), Party::new(), home_exchange, owed, 1)
    }

    /// # Panics
    /// When the terms do not make a signable quote.
    #[must_use]
    pub fn between(
        author: Party,
        counterparty: Party,
        home_exchange: &str,
        owed: &[(DealRole, CommitmentKind)],
        sequence: u32,
    ) -> Self {
        Self::with_terms(author, counterparty, home_exchange, owed, sequence, |_| {})
    }

    /// The same, with `change` applied to the terms before they are signed.
    ///
    /// # Panics
    /// When the terms do not make a signable quote.
    #[must_use]
    pub fn with_terms(
        mut author: Party,
        mut counterparty: Party,
        home_exchange: &str,
        owed: &[(DealRole, CommitmentKind)],
        sequence: u32,
        change: impl FnOnce(&mut DealTerms),
    ) -> Self {
        // One time for the deal, after both certificates were issued.
        let signed_at = author.signed_at.max(counterparty.signed_at);
        (author.signed_at, counterparty.signed_at) = (signed_at, signed_at);
        let quote_id = derive_quote_id(CONVERSATION, &author.did, sequence).unwrap();
        let mut deal_terms = terms(&author, home_exchange, owed);
        change(&mut deal_terms);
        let plain = PlainQuote {
            quote_id: quote_id.clone(),
            conversation: CONVERSATION.to_string(),
            sequence,
            answers: Answers::Enquiry { record_id: "rec_enquiry".to_string() },
            counterparty_did: counterparty.did.clone(),
            terms: deal_terms,
        };
        let (quote, _) = conceal_quote(plain, 1);
        let envelope = author.sign_draft(RecordDraft {
            version: QUOTE_VERSION,
            record_type: RECORD_QUOTE.to_string(),
            subject: quote_id.clone(),
            payload: serde_json::to_value(&quote).unwrap(),
            expires_at_secs: Some(quote.terms.quote_expires_at_secs),
            supersedes: None,
        });
        Self {
            agreement: record_id_of(&envelope),
            quote: envelope,
            home_exchange: home_exchange.to_string(),
            terms: quote.terms,
            author,
            counterparty,
        }
    }

    #[must_use]
    pub fn party(&self, role: DealRole) -> &Party {
        match role {
            DealRole::QuoteAuthor => &self.author,
            DealRole::Counterparty => &self.counterparty,
        }
    }

    /// The id of the commitment at `index`.
    #[must_use]
    pub fn commitment_id(&self, index: usize) -> String {
        self.terms.commitments[index].commitment_id.clone()
    }

    #[must_use]
    pub fn giver(&self, index: usize) -> DealRole {
        self.terms.commitments[index].giver
    }

    /// The receipt half of the party in `role`.
    #[must_use]
    pub fn half(&self, role: DealRole) -> String {
        let payload = AgreementReceiptPayload {
            quote_record_id: self.agreement.clone(),
            counterparty_did: self.counterparty.did.clone(),
            quote_author_did: self.author.did.clone(),
            role,
            terms: self.terms.clone(),
            viewed_lang: LangTag::parse("en").unwrap(),
            viewed_via_mt: false,
        };
        self.party(role).sign(
            RECORD_AGREEMENT_RECEIPT,
            AGREEMENT_RECEIPT_VERSION,
            &self.agreement,
            serde_json::to_value(&payload).unwrap(),
        )
    }

    /// The halves of both parties, the writer's first.
    #[must_use]
    pub fn halves(&self) -> [String; 2] {
        [self.half(DealRole::QuoteAuthor), self.half(DealRole::Counterparty)]
    }

    /// A progress report of `seq`, signed by `signer`, with one state for each
    /// commitment in order. A shorter list leaves the rest out.
    #[must_use]
    pub fn snapshot_by(&self, signer: &Party, seq: u32, states: &[CommitmentState]) -> String {
        let commitments = states
            .iter()
            .enumerate()
            .map(|(index, state)| CommitmentProgress {
                commitment_id: self.commitment_id(index),
                state: *state,
                reason: None,
                claimed: None,
                halves: Vec::new(),
            })
            .collect();
        let payload = AgreementProgressPayload {
            agreement: self.agreement.clone(),
            conversation: CONVERSATION.to_string(),
            counterparty_did: self.counterparty.did.clone(),
            quote_author_did: self.author.did.clone(),
            seq,
            state: AgreementState::Agreed,
            formed_as: FormedAs::Quote,
            state_reason: None,
            cancel_reason: None,
            commitments,
        };
        signer.sign(
            RECORD_AGREEMENT_PROGRESS,
            AGREEMENT_PROGRESS_VERSION,
            &self.agreement,
            serde_json::to_value(&payload).unwrap(),
        )
    }

    /// The writer's progress report.
    #[must_use]
    pub fn snapshot(&self, seq: u32, states: &[CommitmentState]) -> String {
        self.snapshot_by(&self.author, seq, states)
    }

    /// One state for every commitment.
    #[must_use]
    pub fn all(&self, state: CommitmentState) -> Vec<CommitmentState> {
        vec![state; self.terms.commitments.len()]
    }
}

fn terms(author: &Party, home_exchange: &str, owed: &[(DealRole, CommitmentKind)]) -> DealTerms {
    let commitments = owed
        .iter()
        .enumerate()
        .map(|(n, (giver, kind))| commitment(author, format!("c{}", n + 1), *giver, *kind))
        .collect();
    DealTerms {
        currency: "INR".to_string(),
        quote_expires_at_secs: author.signed_at + QUOTE_LIFE_SECS,
        home_exchange: (!home_exchange.is_empty()).then(|| home_exchange.to_string()),
        category: Some("agriculture".to_string()),
        commitments,
        intent_id: None,
        scope: text("Instalments of work"),
        cancellation_terms: text("24 hours notice"),
        refund_terms: text("Full refund"),
        dispute_path: text("Community mediation"),
    }
}

fn commitment(author: &Party, id: String, giver: DealRole, kind: CommitmentKind) -> Commitment {
    let currency = kind == CommitmentKind::Currency;
    let resource_kind = match kind {
        CommitmentKind::Currency => ResourceKind::Currency,
        CommitmentKind::Fulfilment => ResourceKind::GoodsOrService,
        CommitmentKind::EepIssue | CommitmentKind::EepReturn | CommitmentKind::EepTransfer => {
            ResourceKind::Eep
        }
    };
    let eep = match kind {
        CommitmentKind::EepIssue => Some(json!({
            "face_value_minor": FACE_VALUE_MINOR,
            "expires_in_secs": 86_400 * 30,
            "transferable": true,
        })),
        CommitmentKind::EepReturn => Some(json!({
            "eep_id": "eep_returned",
            "version": 1,
            "eep_record": "rec_returned",
            "face_value_minor": FACE_VALUE_MINOR,
        })),
        CommitmentKind::EepTransfer => Some(json!({
            "eep_id": "eep_transferred",
            "version": 1,
            "eep_record": "rec_transferred",
            "issuer_did": author.did.clone(),
            "face_value_minor": FACE_VALUE_MINOR,
            "version_envelope": "{}",
            "refusals": [],
        })),
        CommitmentKind::Fulfilment | CommitmentKind::Currency => None,
    };
    Commitment {
        commitment_id: id,
        giver,
        resource_kind,
        kind,
        extension: None,
        after: vec![],
        description: text("One instalment of the agreed work"),
        declared_value_minor: FACE_VALUE_MINOR,
        details: None,
        window: None,
        location: None,
        payee: currency.then(|| author.did.clone()),
        payment_methods: currency.then(|| vec!["upi".to_string()]),
        tax_minor: None,
        fees_minor: None,
        eep,
    }
}

impl DealFixture {
    /// The receiver's confirmation of a payment, or the giver's claim of it,
    /// as `role` says.
    pub(crate) fn payment_ack(&self, index: usize, role: SettlementRole) -> String {
        let giver = self.giver(index);
        let signer = match role {
            SettlementRole::Giver => self.party(giver),
            SettlementRole::Receiver => self.party(giver.other()),
        };
        let plain = PlainPaymentAck {
            agreement: self.agreement.clone(),
            conversation: CONVERSATION.to_string(),
            commitment_id: self.commitment_id(index),
            quote_author_did: self.author.did.clone(),
            counterparty_did: self.counterparty.did.clone(),
            role,
            observed_at_secs: signer.signed_at,
            method: Some("upi".to_string()),
            reference: None,
            settlement_note: None,
        };
        let (payload, _) = conceal_payment_ack(plain, 2);
        signer.sign(
            RECORD_PAYMENT_ACKNOWLEDGEMENT,
            PAYMENT_ACKNOWLEDGEMENT_VERSION,
            &self.agreement,
            serde_json::to_value(&payload).unwrap(),
        )
    }
}
