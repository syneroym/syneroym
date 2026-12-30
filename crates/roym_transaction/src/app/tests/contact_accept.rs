//! Accepting the answer of a contact at the node of the person who asked.

use serde_json::{Value, json};
use syneroym_roym_core::{
    commitment_failure::FailureReason,
    deal::CommitmentKind,
    presentation::{PRESENTATION_VERSION, Presentation},
    record::{RECORD_REPUTATION_ANSWER, RecordDraft},
    reputation::contact::{ANSWER_VERSION, QUESTION_LIFE_SECS, ReputationAnswerPayload},
    testing::deal::{CONVERSATION, DealFixture, OpinionOptions, Party, signed_at},
    transaction::DealRole,
};

use crate::app::{
    CARDS, CardRow,
    contact_ops::{
        asked::{AskedContactsInput, ContactAnswersInput, asked_contacts, contact_answers},
        store::{self, ANSWERS, AnswerRow, SENT, SentRow, SentState},
    },
    ensure_collections, get_row, put_row,
    tests::contact_fixture::{ContactFixture, address_of, contact_fixture, message},
};

const QUESTION_ID: &str = "01010101010101010101010101010101";

struct Asked {
    node: ContactFixture,
    contact: Party,
    subject: Party,
    /// A formed deal between the contact and the subject.
    deal: DealFixture,
}

fn parties() -> (Party, Party, DealFixture) {
    let (contact, subject) = (Party::new(), Party::new());
    let exchange = Party::new().did;
    let owed = [(DealRole::QuoteAuthor, CommitmentKind::Fulfilment)];
    let deal = DealFixture::between(contact.clone(), subject.clone(), &exchange, &owed, 1);
    (deal.author.clone(), subject, deal)
}

impl Asked {
    /// A node whose owner asked the contact about the subject.
    async fn new() -> Self {
        let (contact, subject, deal) = parties();
        let asked = Self { node: contact_fixture(), contact, subject, deal };
        asked.hold_question(SentState::Sent, signed_at() + QUESTION_LIFE_SECS).await;
        asked
    }

    async fn hold_question(&self, state: SentState, expires_at_secs: u64) {
        ensure_collections(&self.node.fix.host).await.unwrap();
        let row = SentRow {
            question_id: QUESTION_ID.to_string(),
            record_id: "rec_q".to_string(),
            conversation: CONVERSATION.to_string(),
            subject_did: self.subject.did.clone(),
            contact_did: self.contact.did.clone(),
            asked_at_secs: DealFixture::now(),
            expires_at_secs,
            state,
            of: None,
            arrived: Vec::new(),
            own_cards: Vec::new(),
            cards_done: false,
        };
        put_row(&self.node.fix.host, SENT, QUESTION_ID, &row).await.unwrap();
    }

    fn deal_answer(&self, part: u32, of: u32) -> ReputationAnswerPayload {
        ReputationAnswerPayload {
            question_id: QUESTION_ID.to_string(),
            part,
            of,
            presentation: Some(Presentation {
                presentation_version: PRESENTATION_VERSION,
                records: self.deal.halves().to_vec(),
                disclosures: Vec::new(),
            }),
            opinion: None,
        }
    }

    fn opinion_answer(&self, part: u32, of: u32) -> ReputationAnswerPayload {
        let opinion = self.deal.opinion(DealRole::QuoteAuthor, OpinionOptions::default());
        ReputationAnswerPayload {
            presentation: None,
            opinion: Some(opinion),
            ..self.deal_answer(part, of)
        }
    }

    async fn arrives(&self, id: &str, signer: &Party, payload: &ReputationAnswerPayload) {
        let envelope = sign(signer, payload);
        let card = message(id, &address_of(signer), &envelope);
        self.node.deliver(&card, DealFixture::now()).await;
    }

    async fn reason(&self, id: &str) -> Option<String> {
        self.node.card(id).await.reason
    }

    async fn stored(&self) -> Vec<AnswerRow> {
        store::answers_of(&self.node.fix.host, QUESTION_ID).await.unwrap()
    }

    async fn question(&self) -> SentRow {
        get_row(&self.node.fix.host, SENT, QUESTION_ID).await.unwrap().unwrap()
    }
}

fn sign(signer: &Party, payload: &ReputationAnswerPayload) -> String {
    signer.sign_draft(RecordDraft {
        version: ANSWER_VERSION,
        record_type: RECORD_REPUTATION_ANSWER.to_string(),
        subject: "did:key:zAsker".to_string(),
        payload: serde_json::to_value(payload).unwrap(),
        expires_at_secs: None,
        supersedes: None,
    })
}

#[tokio::test]
async fn an_answer_is_checked_stored_and_read_back() {
    let asked = Asked::new().await;

    asked.arrives("a1", &asked.contact, &asked.deal_answer(1, 2)).await;
    asked.arrives("a2", &asked.contact, &asked.opinion_answer(2, 2)).await;

    assert_eq!((asked.reason("a1").await, asked.reason("a2").await), (None, None));
    let question = asked.question().await;
    assert_eq!((question.of, question.arrived), (Some(2), vec![1, 2]));
    let host = &asked.node.fix.host;
    let input = ContactAnswersInput { question_id: QUESTION_ID.to_string() };
    let read = contact_answers(host, input).await.unwrap();
    let kinds: Vec<&Value> = read.answers.iter().map(|a| &a.content["kind"]).collect();
    assert_eq!(kinds, [&json!("deal"), &json!("opinion")]);
    assert!(!json!(read).to_string().contains("\"signature\""), "no signed text is kept");
    let input = AskedContactsInput { subject_did: asked.subject.did.clone() };
    let list = asked_contacts(host, input).await.unwrap();
    assert_eq!((list.questions.len(), list.questions[0].arrived), (1, 2));
}

#[tokio::test]
async fn an_answer_from_somebody_else_or_to_another_question_is_refused() {
    let asked = Asked::new().await;
    asked.arrives("a1", &asked.subject, &asked.deal_answer(1, 1)).await;
    let other = ReputationAnswerPayload { question_id: "02".repeat(16), ..asked.deal_answer(1, 1) };
    asked.arrives("a2", &asked.contact, &other).await;

    for id in ["a1", "a2"] {
        assert_eq!(asked.reason(id).await.as_deref(), Some("question-unknown"), "{id}");
    }
    assert!(asked.stored().await.is_empty());
    assert!(asked.question().await.arrived.is_empty());
}

#[tokio::test]
async fn an_answer_in_another_chat_than_the_question_is_refused() {
    let asked = Asked::new().await;
    let host = &asked.node.fix.host;
    let row = SentRow { conversation: "conv:other".to_string(), ..asked.question().await };
    put_row(host, SENT, QUESTION_ID, &row).await.unwrap();

    asked.arrives("a1", &asked.contact, &asked.deal_answer(1, 1)).await;

    assert_eq!(asked.reason("a1").await.as_deref(), Some("question-unknown"));
    assert!(asked.stored().await.is_empty());
}

#[tokio::test]
async fn a_deal_of_two_other_people_is_refused() {
    let asked = Asked::new().await;
    let (_, _, elsewhere) = parties();
    let mut payload = asked.deal_answer(1, 1);
    payload.presentation.as_mut().unwrap().records = elsewhere.halves().to_vec();

    asked.arrives("a1", &asked.contact, &payload).await;

    assert!(asked.reason("a1").await.is_some());
    assert!(asked.stored().await.is_empty());
}

#[tokio::test]
async fn a_deal_with_a_failure_record_is_refused() {
    let asked = Asked::new().await;
    let mut payload = asked.deal_answer(1, 1);
    let failure = asked.deal.failure(0, DealRole::QuoteAuthor, FailureReason::ReservationLost);
    payload.presentation.as_mut().unwrap().records.push(failure);

    asked.arrives("a1", &asked.contact, &payload).await;

    assert!(asked.reason("a1").await.is_some());
    assert!(asked.stored().await.is_empty());
}

#[tokio::test]
async fn a_second_card_for_a_part_or_a_deal_is_kept_and_changes_nothing() {
    let asked = Asked::new().await;
    asked.arrives("a1", &asked.contact, &asked.deal_answer(1, 2)).await;

    // The same part with other content, and the same deal as another part.
    asked.arrives("a2", &asked.contact, &asked.opinion_answer(1, 2)).await;
    asked.arrives("a3", &asked.contact, &asked.deal_answer(2, 2)).await;

    for id in ["a2", "a3"] {
        let card = asked.node.card(id).await;
        assert_eq!((card.repeat, card.reason), (true, None), "{id}");
    }
    assert_eq!(asked.stored().await.len(), 1);
    assert_eq!(asked.question().await.arrived, vec![1]);
}

#[tokio::test]
async fn the_number_of_cards_cannot_change() {
    let asked = Asked::new().await;
    asked.arrives("a1", &asked.contact, &asked.deal_answer(1, 2)).await;
    asked.arrives("a2", &asked.contact, &asked.opinion_answer(2, 3)).await;

    assert_eq!(asked.reason("a2").await.as_deref(), Some("bad-count"));
}

#[tokio::test]
async fn the_time_of_signing_counts_and_not_the_time_of_arrival() {
    let asked = Asked::new().await;
    asked.hold_question(SentState::Sent, signed_at() - 100).await;
    asked.arrives("a1", &asked.contact, &asked.deal_answer(1, 1)).await;
    assert_eq!(asked.reason("a1").await.as_deref(), Some("question-expired"));

    let expires = signed_at() + 100;
    asked.hold_question(SentState::Sent, expires).await;
    let envelope = sign(&asked.contact, &asked.deal_answer(1, 1));
    let card = message("a2", &address_of(&asked.contact), &envelope);
    asked.node.deliver(&card, expires + 500).await;

    assert_eq!(asked.reason("a2").await, None);
    assert_eq!(asked.stored().await.len(), 1);
}

#[tokio::test]
async fn an_answer_marks_a_question_that_was_not_sent_as_sent() {
    let asked = Asked::new().await;
    asked.hold_question(SentState::NotSent, signed_at() + QUESTION_LIFE_SECS).await;

    asked.arrives("a1", &asked.contact, &asked.deal_answer(1, 1)).await;

    assert_eq!(asked.question().await.state, SentState::Sent);
}

#[tokio::test]
async fn a_stop_between_the_answer_and_the_rest_is_made_good() {
    let asked = Asked::new().await;
    let payload = asked.deal_answer(1, 1);
    let envelope = sign(&asked.contact, &payload);
    let card = message("a1", &address_of(&asked.contact), &envelope);
    asked.node.deliver(&card, DealFixture::now()).await;
    let row = asked.stored().await.remove(0);
    // Another node with only the answer row, as after that stop.
    let stopped = Asked {
        node: contact_fixture(),
        contact: asked.contact,
        subject: asked.subject,
        deal: asked.deal,
    };
    stopped.hold_question(SentState::NotSent, signed_at() + QUESTION_LIFE_SECS).await;
    let host = &stopped.node.fix.host;
    put_row(host, ANSWERS, &format!("{QUESTION_ID}|1"), &row).await.unwrap();

    stopped.node.deliver(&card, DealFixture::now()).await;

    let card = stopped.node.card("a1").await;
    assert_eq!((card.repeat, card.reason), (false, None));
    assert_eq!(stopped.question().await.arrived, vec![1]);
    assert_eq!(stopped.stored().await.len(), 1);
}

#[tokio::test]
async fn an_own_card_is_not_checked_as_one_that_arrived() {
    let asked = Asked::new().await;
    let envelope = sign(&asked.contact, &asked.deal_answer(1, 1));
    let mut card = message("a1", &asked.node.fix.master_did, &envelope);
    card["direction"] = json!("outgoing");

    asked.node.deliver(&card, DealFixture::now()).await;

    let row: CardRow = get_row(&asked.node.fix.host, CARDS, "a1").await.unwrap().unwrap();
    assert_eq!(row.reason, None);
    assert!(asked.stored().await.is_empty());
}
