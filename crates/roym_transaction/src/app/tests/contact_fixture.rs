//! A node whose owner has contacts and deals, and people who ask the owner a
//! question.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use serde_json::{Value, json};
use syneroym_roym_core::{
    card,
    deal::{DealTerms, LocalText},
    lang::LangTag,
    record::{Envelope, RECORD_REPUTATION_QUESTION},
    reputation::contact::{
        QUESTION_LIFE_SECS, QUESTION_VERSION, ReputationQuestionPayload, subject_hash,
    },
    testing::deal::{CONVERSATION, DealFixture, Party, signed_at},
    transaction::ReceiptHalf,
};

use crate::app::{
    AGREEMENTS, AgreementRow, CARDS, CardRow,
    contact_ops::store::{RECEIVED, ReceivedRow},
    get_row, put_row,
    sync::{FileCardResult, file_incoming_card},
    tests::{TestFixture, fixture},
};

pub(crate) struct ContactFixture {
    pub(crate) fix: TestFixture,
    /// What `profile` holds: the address of each contact by DID.
    pub(crate) contacts: Arc<Mutex<HashMap<String, String>>>,
}

pub(crate) fn contact_fixture() -> ContactFixture {
    with_contacts(fixture())
}

pub(crate) fn with_contacts(fix: TestFixture) -> ContactFixture {
    let contacts: Arc<Mutex<HashMap<String, String>>> = Arc::default();
    let held = Arc::clone(&contacts);
    fix.host.on_call("profile", "contacts.get", move |params| {
        let input: Value = serde_json::from_str(&params).unwrap();
        let did = input["person_did"].as_str().unwrap();
        Ok(match held.lock().unwrap().get(did) {
            Some(address) => contact_row(did, address).to_string(),
            None => "null".to_string(),
        })
    });
    let held = Arc::clone(&contacts);
    fix.host.on_call("profile", "contacts.list", move |_| {
        let rows: Vec<Value> =
            held.lock().unwrap().iter().map(|(did, address)| contact_row(did, address)).collect();
        Ok(json!(rows).to_string())
    });
    fix.host.on_call("conversation", "conversation.open", |params| {
        let input: Value = serde_json::from_str(&params).unwrap();
        let did = input["person_did"].as_str().unwrap();
        Ok(json!({ "conversation_id": format!("conv:{did}"), "peer_address": did }).to_string())
    });
    ContactFixture { fix, contacts }
}

fn contact_row(did: &str, address: &str) -> Value {
    json!({
        "person_did": did,
        "display_name": null,
        "conversation_address": address,
        "favourite": false,
        "added_at_secs": 1,
        "from_profile_record": null,
    })
}

pub(crate) fn address_of(person: &Party) -> String {
    format!("address-of-{}", person.did)
}

impl ContactFixture {
    pub(crate) fn add_contact(&self, person: &Party) {
        self.contacts.lock().unwrap().insert(person.did.clone(), address_of(person));
    }

    /// A deal of the owner with `other` that both sides signed, or that only
    /// the owner did.
    pub(crate) async fn deal_with(&self, id: &str, other: &str, formed: bool) {
        let owner = &self.fix.master_did;
        let half = |issuer: &str| ReceiptHalf {
            envelope: String::new(),
            record_id: format!("half_{id}_{issuer}"),
            issuer: issuer.to_string(),
            issued_at_secs: 1,
        };
        let text = |value: &str| LocalText::plain(LangTag::parse_canonical("en").unwrap(), value);
        let row = AgreementRow {
            quote_record_id: id.to_string(),
            quote_id: format!("q_{id}"),
            conversation: "conv".to_string(),
            counterparty_did: other.to_string(),
            quote_author_did: owner.clone(),
            terms: DealTerms {
                currency: "EUR".to_string(),
                quote_expires_at_secs: 9_999_999,
                home_exchange: None,
                category: None,
                commitments: Vec::new(),
                intent_id: None,
                scope: text("Scope"),
                cancellation_terms: text("Cancel"),
                refund_terms: text("Refund"),
                dispute_path: text("Dispute"),
            },
            state: None,
            state_reason: None,
            cancel_reason: None,
            seq: None,
            commitments: Vec::new(),
            agreed_at_secs: None,
            counterparty: formed.then(|| half(other)),
            quote_author: Some(half(owner)),
            formed_as: None,
            updated_at_secs: 100,
        };
        put_row(&self.fix.host, AGREEMENTS, id, &row).await.unwrap();
    }

    pub(crate) async fn received(&self, asker: &Party, question: &str) -> Option<ReceivedRow> {
        let id = format!("{}|{question}", asker.did);
        get_row(&self.fix.host, RECEIVED, &id).await.unwrap()
    }

    pub(crate) async fn card(&self, message_id: &str) -> CardRow {
        get_row(&self.fix.host, CARDS, message_id).await.unwrap().expect("a card row")
    }

    /// Files a message that holds `envelope` as the chat delivers it.
    pub(crate) async fn deliver(&self, message: &Value, now: u64) -> FileCardResult {
        let owner = &self.fix.master_did;
        file_incoming_card(&self.fix.host, message, CONVERSATION, now, owner).await.unwrap()
    }
}

/// A question about `subject` as `asker` sends it.
pub(crate) fn payload_about(subject: &str, question_id: u8) -> ReputationQuestionPayload {
    let salt = [question_id; 16];
    ReputationQuestionPayload {
        question_id: format!("{question_id:02x}").repeat(16),
        conversation: CONVERSATION.to_string(),
        salt: format!("{question_id:02x}").repeat(16),
        subject_hash: subject_hash(&salt, subject),
        // A little under the most, because an asker signs at the time it was
        // made, which can be before this call.
        expires_at_secs: signed_at() + QUESTION_LIFE_SECS - 600,
    }
}

pub(crate) fn sign_question(asker: &Party, payload: &ReputationQuestionPayload) -> String {
    let payload = serde_json::to_value(payload).unwrap();
    asker.sign(RECORD_REPUTATION_QUESTION, QUESTION_VERSION, "did:key:zContact", payload)
}

/// The message that brings `envelope` from `author`.
pub(crate) fn message(id: &str, author: &str, envelope: &str) -> Value {
    let card_type = Envelope::from_json(envelope).unwrap().record_type;
    let body = card::card_body(&card_type, QUESTION_VERSION, envelope, &[]).unwrap();
    json!({
        "id": id,
        "conversation": CONVERSATION,
        "author": author,
        "direction": "incoming",
        "sender_timestamp_ms": DealFixture::now() * 1000,
        "content_type": card::CARD_CONTENT_TYPE,
        "body": body,
        "body_encoding": "utf8",
        "languages": ["en"],
        "restored": false,
        "state": "delivered",
        "stored_at_secs": DealFixture::now(),
        "visible_seq": 1,
        "verified": true,
    })
}

/// A question from `asker`, sent from their own address.
pub(crate) fn question_from(
    asker: &Party,
    message_id: &str,
    payload: &ReputationQuestionPayload,
) -> Value {
    message(message_id, &address_of(asker), &sign_question(asker, payload))
}
