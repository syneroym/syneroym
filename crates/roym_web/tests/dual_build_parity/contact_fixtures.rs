//! A contact of the node's owner, with the cards that the contact sends.

use serde_json::{Value, json};
use syneroym_roym_core::{
    presentation::{PRESENTATION_VERSION, Presentation},
    record::{RECORD_REPUTATION_ANSWER, RECORD_REPUTATION_QUESTION},
    reputation::contact::{
        ANSWER_VERSION, QUESTION_LIFE_SECS, QUESTION_VERSION, ReputationAnswerPayload,
        ReputationQuestionPayload, subject_hash,
    },
    testing::deal::{DealFixture, Party},
};

use super::{
    fixtures::{both_rpc, deliver_peer_card, enrol_signing, open_conv, peer_did},
    helpers::Harness,
};

pub(crate) struct Contact {
    pub(crate) party: Party,
    /// The chat that the contact writes in.
    pub(crate) conversation: String,
}

/// Saves a contact whose cards come from the peer's address.
pub(crate) async fn contact(h: &Harness) -> Contact {
    enrol_signing(h, "conversation").await;
    enrol_signing(h, "transaction").await;
    let party = Party::new();
    let row = json!({ "person_did": party.did, "conversation_address": peer_did() });
    both_rpc(h, "contacts.upsert", row).await;
    let conversation = open_conv(h, &peer_did()).await;
    Contact { party, conversation }
}

impl Contact {
    async fn delivers(&self, h: &Harness, message_id: &str, card_type: &str, envelope: &str) {
        let version = QUESTION_VERSION.max(ANSWER_VERSION);
        let conv = &self.conversation;
        deliver_peer_card(h, message_id, conv, &peer_did(), card_type, version, envelope).await;
        both_rpc(h, "transaction.sync", json!({ "conversation": conv })).await;
    }

    /// The contact asks the owner about `subject`. Gives the question's id.
    pub(crate) async fn asks(&self, h: &Harness, subject: &str, n: u8) -> String {
        let question_id = format!("{n:02x}").repeat(16);
        let payload = ReputationQuestionPayload {
            question_id: question_id.clone(),
            conversation: self.conversation.clone(),
            salt: format!("{n:02x}").repeat(16),
            subject_hash: subject_hash(&[n; 16], subject),
            expires_at_secs: self.party.signed_at() + QUESTION_LIFE_SECS,
        };
        let payload = serde_json::to_value(&payload).unwrap();
        let envelope =
            self.party.sign(RECORD_REPUTATION_QUESTION, QUESTION_VERSION, "did:key:zMe", payload);
        self.delivers(h, &format!("question-{n}"), RECORD_REPUTATION_QUESTION, &envelope).await;
        question_id
    }

    /// The contact answers `question_id` with the deal of `deal`.
    pub(crate) async fn answers(
        &self,
        h: &Harness,
        message_id: &str,
        question_id: &str,
        deal: &DealFixture,
    ) {
        let payload = ReputationAnswerPayload {
            question_id: question_id.to_string(),
            part: 1,
            of: 1,
            presentation: Some(Presentation {
                presentation_version: PRESENTATION_VERSION,
                records: deal.halves().to_vec(),
                disclosures: Vec::new(),
            }),
            opinion: None,
        };
        let payload: Value = serde_json::to_value(&payload).unwrap();
        let envelope =
            self.party.sign(RECORD_REPUTATION_ANSWER, ANSWER_VERSION, "did:key:zMe", payload);
        self.delivers(h, message_id, RECORD_REPUTATION_ANSWER, &envelope).await;
    }
}
