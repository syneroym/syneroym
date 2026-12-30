//! Taking back the cards of expired questions, and removing old ones.

use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use syneroym_app_host::types::proxy::ProxyError;
use syneroym_roym_core::reputation::contact::AnswerKind;

use crate::app::{
    contact_ops::{
        store::{
            self, ANSWERS, AnswerRow, NotedItem, OwnCard, RECEIVED, ReceivedRow, ReceivedState,
            SENT, SentRow, SentState, received_id,
        },
        upkeep,
    },
    ensure_collections, get_row, put_row,
    tests::{TestFixture, fixture},
};

const NOW: u64 = 1_000_000_000;
const DAY: u64 = 86_400;

/// A node with a chat that answers `state_of` for each message and notes what
/// it is asked to delete.
struct Node {
    fix: TestFixture,
    deleted: Arc<Mutex<Vec<Value>>>,
}

impl Node {
    async fn new() -> Self {
        let node = Self { fix: fixture(), deleted: Arc::default() };
        ensure_collections(&node.fix.host).await.unwrap();
        node.fix.host.on_call("conversation", "conversation.delivery-status", |params| {
            let input: Value = serde_json::from_str(&params).unwrap();
            let id = input["message_id"].as_str().unwrap();
            let state = match id.split('_').next().unwrap() {
                "waiting" => "pending",
                "mailbox" => "deposited",
                "gone" => {
                    let error = json!({ "code": -32602, "message": "not found" });
                    return Ok(json!({ "error": error }).to_string());
                }
                "broken" => return Err(ProxyError::Transport("down".to_string())),
                _ => "delivered",
            };
            Ok(json!({ "result": { "state": state } }).to_string())
        });
        let deleted = Arc::clone(&node.deleted);
        node.fix.host.on_call("conversation", "conversation.delete-message", move |params| {
            deleted.lock().unwrap().push(serde_json::from_str(&params).unwrap());
            Ok(json!({ "result": {} }).to_string())
        });
        node
    }

    async fn sent(&self, id: &str, expires_at_secs: u64, cards: &[&str]) {
        let row = SentRow {
            question_id: id.to_string(),
            record_id: "rec_q".to_string(),
            conversation: "conv".to_string(),
            subject_did: "did:key:zSubject".to_string(),
            contact_did: "did:key:zContact".to_string(),
            asked_at_secs: expires_at_secs - 3 * DAY,
            expires_at_secs,
            state: SentState::Sent,
            of: None,
            arrived: Vec::new(),
            own_cards: cards.iter().map(|id| OwnCard::new((*id).to_string())).collect(),
            cards_done: false,
        };
        put_row(&self.fix.host, SENT, id, &row).await.unwrap();
    }

    async fn received(&self, id: &str, expires_at_secs: u64, cards: &[&str]) {
        let items = cards
            .iter()
            .enumerate()
            .map(|(index, card)| NotedItem {
                kind: AnswerKind::Deal,
                agreement: format!("rec_{index}"),
                part: index as u32 + 1,
                card: Some(OwnCard::new((*card).to_string())),
            })
            .collect();
        let row = ReceivedRow {
            asker_did: "did:key:zAsker".to_string(),
            question_id: id.to_string(),
            record_id: "rec_q".to_string(),
            conversation: "conv".to_string(),
            salt: String::new(),
            subject_hash: String::new(),
            subject_did: None,
            expires_at_secs,
            received_at_secs: expires_at_secs - 3 * DAY,
            state: ReceivedState::Answered,
            of: None,
            items,
            cards_done: false,
        };
        put_row(&self.fix.host, RECEIVED, &received_id("did:key:zAsker", id), &row).await.unwrap();
    }

    async fn run(&self) -> Vec<String> {
        let mut warnings = Vec::new();
        upkeep::run(&self.fix.host, NOW, &mut warnings).await;
        warnings
    }

    fn deleted(&self) -> Vec<String> {
        let asked = self.deleted.lock().unwrap();
        asked
            .iter()
            .map(|input| {
                assert_eq!(input["ask_peer"], json!(false));
                input["message_id"].as_str().unwrap().to_string()
            })
            .collect()
    }

    async fn sent_row(&self, id: &str) -> Option<SentRow> {
        get_row(&self.fix.host, SENT, id).await.unwrap()
    }

    async fn received_row(&self, id: &str) -> Option<ReceivedRow> {
        get_row(&self.fix.host, RECEIVED, &received_id("did:key:zAsker", id)).await.unwrap()
    }
}

#[tokio::test]
async fn a_card_that_still_waits_is_taken_back_and_a_delivered_one_stays() {
    let node = Node::new().await;
    node.sent("q1", NOW - 1, &["waiting_1", "done_1", "gone_1"]).await;
    node.received("q2", NOW - 1, &["mailbox_1"]).await;
    node.sent("open", NOW + DAY, &["waiting_2"]).await;

    assert!(node.run().await.is_empty());

    let mut deleted = node.deleted();
    deleted.sort();
    assert_eq!(deleted, ["mailbox_1", "waiting_1"]);
    assert!(node.sent_row("q1").await.unwrap().cards_done);
    assert!(node.received_row("q2").await.unwrap().cards_done);
    assert!(!node.sent_row("open").await.unwrap().cards_done);
    // A marked row is not read again.
    node.run().await;
    assert_eq!(node.deleted().len(), 2);
}

#[tokio::test]
async fn one_run_takes_twenty_cards_and_the_next_one_goes_on() {
    let node = Node::new().await;
    let names: Vec<String> = (0..24).map(|i| format!("waiting_{i:02}")).collect();
    let cards: Vec<&str> = names.iter().map(String::as_str).collect();
    node.sent("old", NOW - 2 * DAY, &cards[..18]).await;
    node.received("new", NOW - DAY, &cards[18..]).await;

    node.run().await;

    assert_eq!(node.deleted().len(), 20);
    assert!(node.sent_row("old").await.unwrap().cards_done);
    let half = node.received_row("new").await.unwrap();
    assert!(!half.cards_done);
    let checked = half.items.iter().filter(|i| i.card.as_ref().is_some_and(|c| c.checked));
    assert_eq!(checked.count(), 2);

    node.run().await;

    assert_eq!(node.deleted().len(), 24);
    assert!(node.received_row("new").await.unwrap().cards_done);
}

#[tokio::test]
async fn a_chat_that_does_not_answer_is_a_warning_and_the_next_run_tries_again() {
    let node = Node::new().await;
    node.sent("q1", NOW - 2, &["broken_1"]).await;
    node.sent("q2", NOW - 1, &["waiting_1"]).await;

    let warnings = node.run().await;

    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(!node.sent_row("q1").await.unwrap().cards_done);
    assert_eq!(node.deleted(), ["waiting_1"]);
}

#[tokio::test]
async fn a_question_and_its_answers_go_ninety_days_after_it_expired() {
    let node = Node::new().await;
    node.sent("old", NOW - 91 * DAY, &[]).await;
    node.sent("young", NOW - 89 * DAY, &[]).await;
    node.received("old", NOW - 91 * DAY, &[]).await;
    let answer = AnswerRow {
        question_id: "old".to_string(),
        record_id: "rec_a".to_string(),
        part: 1,
        of: 1,
        kind: AnswerKind::Deal,
        agreement: "rec_d".to_string(),
        received_at_secs: NOW - 91 * DAY,
        content: json!({}),
    };
    put_row(&node.fix.host, ANSWERS, &answer.id(), &answer).await.unwrap();

    node.run().await;

    assert!(node.sent_row("old").await.is_none());
    assert!(node.received_row("old").await.is_none());
    assert!(node.sent_row("young").await.is_some());
    assert!(store::answers_of(&node.fix.host, "old").await.unwrap().is_empty());
}

#[tokio::test]
async fn one_run_removes_at_most_twenty_old_questions() {
    let node = Node::new().await;
    for index in 0..12 {
        node.sent(&format!("s{index}"), NOW - 91 * DAY, &[]).await;
        node.received(&format!("r{index}"), NOW - 91 * DAY, &[]).await;
    }

    node.run().await;

    let mut left = 0;
    for index in 0..12 {
        left += usize::from(node.sent_row(&format!("s{index}")).await.is_some());
        left += usize::from(node.received_row(&format!("r{index}")).await.is_some());
    }
    assert_eq!(left, 4);
}
