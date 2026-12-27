//! The largest evidence payload fits in one signed record. The `evidence`
//! record type has no payload type yet, so the test builds its fields as JSON
//! around real signed records.

use serde_json::{Value, json};
use syneroym_identity::{
    Identity,
    delegation::{DelegationCertificate, SCOPE_RECORD_SIGNING},
    substrate::derive_did_key,
};
use syneroym_signed_record::{Envelope, MAX_PAYLOAD_BYTES, RecordDraft};

use crate::{
    clock,
    deal::{
        Answers, Commitment, CommitmentKind, DealTerms, LocalText, MAX_COMMITMENTS, ResourceKind,
        SettlementRole, sd::SignedTerms, transition::CommitmentState,
    },
    eep::{Cause, EEP_VERSION, EepPayload, EepStatus, Origin, eep_id},
    lang::LangTag,
    payment::PAYMENT_ACKNOWLEDGEMENT_VERSION,
    presentation::{Presentation, verify_presentation},
    progress::{
        AGREEMENT_PROGRESS_VERSION, AgreementProgressPayload, AgreementState, CommitmentProgress,
        FormedAs,
    },
    record::{
        RECORD_AGREEMENT_PROGRESS, RECORD_AGREEMENT_RECEIPT, RECORD_EEP,
        RECORD_PAYMENT_ACKNOWLEDGEMENT, RECORD_QUOTE,
    },
    reputation::proof,
    testing::sd::{PlainPaymentAck, PlainQuote, conceal_payment_ack, conceal_quote},
    transaction::{
        AGREEMENT_RECEIPT_VERSION, AgreementReceiptPayload, DealRole, QUOTE_VERSION,
        derive_quote_id,
    },
};

const CONVERSATION: &str = "conv_0123456789abcdef0123456789abcdef";

/// A party that signs as records are signed in use: by a delegated key, with
/// the certificate inside the envelope.
struct Party {
    did: String,
    service: Identity,
    certificate: String,
}

impl Party {
    fn new() -> Self {
        let master = Identity::generate().unwrap();
        let service = Identity::generate().unwrap();
        let certificate = DelegationCertificate::issue(
            &master,
            service.public_key(),
            86_400 * 365,
            SCOPE_RECORD_SIGNING.to_string(),
        )
        .unwrap();
        Self {
            did: derive_did_key(&master.public_key()),
            service,
            certificate: certificate.to_json().unwrap(),
        }
    }

    fn sign(&self, record_type: &str, version: u32, subject: &str, payload: Value) -> String {
        let draft = RecordDraft {
            version,
            record_type: record_type.to_string(),
            subject: subject.to_string(),
            payload,
            expires_at_secs: (record_type == RECORD_QUOTE).then_some(EXPIRES_AT),
            supersedes: None,
        };
        let (mut env, bytes) = Envelope::unsigned(
            draft,
            self.did.clone(),
            Some(self.certificate.clone()),
            signed_at(),
        )
        .unwrap();
        env.attach_signature(z32::encode(&self.service.sign(&bytes).to_bytes())).unwrap();
        env.to_json().unwrap()
    }
}

const EXPIRES_AT: u64 = 4_000_000_000;

/// After the certificates were issued, which is now.
fn signed_at() -> u64 {
    clock::now_secs() + 60
}

/// Sixteen payments, given by each party in turn.
fn terms(author: &Party) -> DealTerms {
    let text = |s: &str| LocalText::plain(LangTag::parse("en").unwrap(), s);
    let commitments = (0..MAX_COMMITMENTS)
        .map(|n| Commitment {
            commitment_id: format!("c{}", n + 1),
            giver: if n % 2 == 0 { DealRole::QuoteAuthor } else { DealRole::Counterparty },
            resource_kind: ResourceKind::Currency,
            kind: CommitmentKind::Currency,
            extension: None,
            after: vec![],
            description: text("One instalment of the agreed fee for the work"),
            declared_value_minor: 50_000,
            details: None,
            window: None,
            location: None,
            payee: Some(author.did.clone()),
            payment_methods: Some(vec!["upi".to_string()]),
            tax_minor: Some(2_000),
            fees_minor: Some(1_000),
            eep: None,
        })
        .collect();
    DealTerms {
        currency: "INR".to_string(),
        quote_expires_at_secs: EXPIRES_AT,
        home_exchange: Some(author.did.clone()),
        category: Some("agriculture".to_string()),
        commitments,
        intent_id: None,
        scope: text("Sixteen instalments"),
        cancellation_terms: text("24 hours notice"),
        refund_terms: text("Full refund"),
        dispute_path: text("Community mediation"),
    }
}

struct Deal {
    author: Party,
    counterparty: Party,
    agreement: String,
    terms: SignedTerms,
}

fn deal() -> Deal {
    let author = Party::new();
    let counterparty = Party::new();
    let quote_id = derive_quote_id(CONVERSATION, &author.did, 1).unwrap();
    let (quote, _) = conceal_quote(
        PlainQuote {
            quote_id: quote_id.clone(),
            conversation: CONVERSATION.to_string(),
            sequence: 1,
            answers: Answers::Enquiry { record_id: "rec_enquiry".to_string() },
            counterparty_did: counterparty.did.clone(),
            terms: terms(&author),
        },
        1,
    );
    let envelope =
        author.sign(RECORD_QUOTE, QUOTE_VERSION, &quote_id, serde_json::to_value(&quote).unwrap());
    let agreement = Envelope::from_json(&envelope).unwrap().record_id().unwrap();
    Deal { author, counterparty, agreement, terms: quote.terms }
}

impl Deal {
    fn half(&self, signer: &Party, role: DealRole) -> String {
        let payload = AgreementReceiptPayload {
            quote_record_id: self.agreement.clone(),
            counterparty_did: self.counterparty.did.clone(),
            quote_author_did: self.author.did.clone(),
            role,
            terms: self.terms.clone(),
            viewed_lang: LangTag::parse("en").unwrap(),
            viewed_via_mt: false,
        };
        signer.sign(
            RECORD_AGREEMENT_RECEIPT,
            AGREEMENT_RECEIPT_VERSION,
            &self.agreement,
            serde_json::to_value(&payload).unwrap(),
        )
    }

    /// The writer's snapshot with every payment acknowledged.
    fn snapshot(&self, halves: &[String]) -> String {
        let commitments = self
            .terms
            .commitments
            .iter()
            .zip(halves)
            .map(|(c, half)| CommitmentProgress {
                commitment_id: c.commitment_id.clone(),
                state: CommitmentState::Acknowledged,
                reason: None,
                claimed: None,
                halves: vec![Envelope::from_json(half).unwrap().record_id().unwrap()],
            })
            .collect();
        let payload = AgreementProgressPayload {
            agreement: self.agreement.clone(),
            conversation: CONVERSATION.to_string(),
            counterparty_did: self.counterparty.did.clone(),
            quote_author_did: self.author.did.clone(),
            seq: 40,
            state: AgreementState::Closed,
            formed_as: FormedAs::Quote,
            state_reason: None,
            cancel_reason: None,
            commitments,
        };
        self.author.sign(
            RECORD_AGREEMENT_PROGRESS,
            AGREEMENT_PROGRESS_VERSION,
            &self.agreement,
            serde_json::to_value(&payload).unwrap(),
        )
    }

    /// The receiver's confirmation of each payment.
    fn receiver_halves(&self) -> Vec<String> {
        let commitments = self.terms.commitments.iter();
        commitments
            .map(|c| {
                let signer = match c.giver {
                    DealRole::QuoteAuthor => &self.counterparty,
                    DealRole::Counterparty => &self.author,
                };
                let (payload, _) = conceal_payment_ack(
                    PlainPaymentAck {
                        agreement: self.agreement.clone(),
                        conversation: CONVERSATION.to_string(),
                        commitment_id: c.commitment_id.clone(),
                        quote_author_did: self.author.did.clone(),
                        counterparty_did: self.counterparty.did.clone(),
                        role: SettlementRole::Receiver,
                        observed_at_secs: signed_at(),
                        method: Some("upi".to_string()),
                        reference: None,
                        settlement_note: None,
                    },
                    2,
                );
                signer.sign(
                    RECORD_PAYMENT_ACKNOWLEDGEMENT,
                    PAYMENT_ACKNOWLEDGEMENT_VERSION,
                    &self.agreement,
                    serde_json::to_value(&payload).unwrap(),
                )
            })
            .collect()
    }

    fn eep_version(&self, n: usize) -> String {
        let commitment_id = format!("c{}", n + 1);
        let origin = Origin::Issued { agreement: &self.agreement, commitment_id: &commitment_id };
        let id = eep_id(&self.author.did, &origin).unwrap();
        let payload = EepPayload {
            eep_id: id.clone(),
            version: 1,
            prior: None,
            status: EepStatus::Live,
            issuer_did: self.author.did.clone(),
            holder_did: self.counterparty.did.clone(),
            issuer_address: self.author.did.clone(),
            currency: "INR".to_string(),
            face_value_minor: 50_000,
            expires_at_secs: EXPIRES_AT,
            transferable: true,
            cause: Cause::Issued { agreement: self.agreement.clone(), commitment_id },
        };
        self.author.sign(RECORD_EEP, EEP_VERSION, &id, serde_json::to_value(&payload).unwrap())
    }
}

/// Signs the evidence payload and returns its size in bytes.
fn signed_size(deal: &Deal, presentation: &Presentation, eep_records: &[String]) -> usize {
    let listed: Vec<&str> =
        deal.terms.commitments.iter().map(|c| c.commitment_id.as_str()).collect();
    let payload = json!({
        "agreement": deal.agreement,
        "subject_did": deal.counterparty.did,
        "home_exchange": deal.author.did,
        "presentation": presentation,
        "eep_records": eep_records,
        "not_received": listed,
        "supersedes": deal.agreement,
    });
    let bytes = serde_json::to_vec(&payload).unwrap().len();
    // Signing refuses a payload over the limit.
    deal.author.sign("evidence", 1, &deal.agreement, payload);
    bytes
}

#[test]
fn a_full_evidence_record_fits_in_one_signed_record() {
    let deal = deal();
    let halves = deal.receiver_halves();
    let mut records = vec![
        deal.half(&deal.author, DealRole::QuoteAuthor),
        deal.half(&deal.counterparty, DealRole::Counterparty),
        deal.snapshot(&halves),
    ];
    records.extend(halves);
    let presentation = Presentation { presentation_version: 1, records, disclosures: Vec::new() };

    let view = verify_presentation(&presentation, signed_at()).expect("the records verify");
    assert_eq!(proof::check_proof(&view), Ok(()));
    let alone = signed_size(&deal, &presentation, &[]);
    let versions: Vec<String> = (0..8).map(|n| deal.eep_version(n)).collect();
    let with_versions = signed_size(&deal, &presentation, &versions);

    println!("evidence payload: {alone} bytes, with 8 EEP versions: {with_versions} bytes");
    assert!(with_versions < MAX_PAYLOAD_BYTES);
}
