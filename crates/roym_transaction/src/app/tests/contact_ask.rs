//! Asking a contact: the refusals, the limits and what is stored.

use std::collections::HashSet;

use serde_json::{Value, json};
use syneroym_app_host::types::proxy::ProxyError;
use syneroym_roym_core::{
    clock,
    testing::deal::{DealFixture, Party},
};

use crate::app::{
    CARDS, CardRow,
    contact_ops::{
        ask::{AskContactInput, AskContactOutput, ask_at},
        store::{SENT, SentRow, SentState},
    },
    get_row, put_row,
    tests::contact_fixture::{
        ContactFixture, address_of, contact_fixture, message, payload_about, sign_question,
    },
};

const DAY: u64 = 86_400;

async fn ask(
    node: &ContactFixture,
    subject: &str,
    contact: &str,
    now: u64,
) -> Result<AskContactOutput, String> {
    let input =
        AskContactInput { subject_did: subject.to_string(), contact_did: contact.to_string() };
    ask_at(&node.fix.host, input, now).await.map_err(|response| {
        let data = response.error.and_then(|e| e.data).unwrap_or(Value::Null);
        data["code"].as_str().unwrap_or_default().to_string()
    })
}

async fn sent(node: &ContactFixture, question_id: &str) -> SentRow {
    get_row(&node.fix.host, SENT, question_id).await.unwrap().expect("a sent row")
}

fn contacts(node: &ContactFixture, count: usize) -> Vec<Party> {
    let people: Vec<Party> = (0..count).map(|_| Party::new()).collect();
    for person in &people {
        node.add_contact(person);
    }
    people
}

#[tokio::test]
async fn a_question_is_stored_sent_and_names_nobody() {
    let node = contact_fixture();
    let (bob, carol) = (Party::new(), Party::new());
    node.add_contact(&bob);
    node.add_contact(&carol);
    let now = clock::now_secs();

    let first = ask(&node, "did:key:zSubject", &bob.did, now).await.unwrap();
    let second = ask(&node, "did:key:zSubject", &carol.did, now).await.unwrap();

    assert_eq!(first.state, SentState::Sent);
    let (a, b) = (sent(&node, &first.question_id).await, sent(&node, &second.question_id).await);
    assert_eq!(a.own_cards.len(), 1);
    assert_ne!(a.question_id, b.question_id);
    let cards = node.fix.host.sent_cards();
    assert!(!cards.iter().any(|body| body.contains("zSubject")), "{cards:?}");
    let salts: HashSet<&str> = cards
        .iter()
        .filter_map(|body| body.split("\\\"salt\\\":\\\"").nth(1))
        .map(|rest| &rest[..32])
        .collect();
    assert_eq!(salts.len(), 2, "each question has its own salt: {cards:?}");
    // The own card row holds no salt and no hash.
    let card: CardRow = get_row(&node.fix.host, CARDS, "msg_1").await.unwrap().unwrap();
    let data = card.data.unwrap();
    assert_eq!(data.as_object().unwrap().len(), 2, "{data}");
}

#[tokio::test]
async fn the_owner_the_subject_and_a_stranger_cannot_be_asked() {
    let node = contact_fixture();
    let (bob, empty) = (Party::new(), Party::new());
    node.add_contact(&bob);
    node.contacts.lock().unwrap().insert(empty.did.clone(), String::new());
    let (owner, now) = (node.fix.master_did.clone(), clock::now_secs());

    assert_eq!(ask(&node, &owner, &bob.did, now).await.unwrap_err(), "subject-is-owner");
    assert_eq!(ask(&node, &bob.did, &bob.did, now).await.unwrap_err(), "contact-is-subject");
    let stranger = Party::new();
    assert_eq!(ask(&node, "did:x", &stranger.did, now).await.unwrap_err(), "not-a-contact");
    assert_eq!(ask(&node, "did:x", &empty.did, now).await.unwrap_err(), "not-a-contact");
    assert!(node.fix.host.sent_cards().is_empty());
}

#[tokio::test]
async fn one_question_to_a_contact_about_a_person_and_twenty_contacts() {
    let node = contact_fixture();
    let people = contacts(&node, 21);
    let now = clock::now_secs();

    ask(&node, "did:x", &people[0].did, now).await.unwrap();
    let again = ask(&node, "did:x", &people[0].did, now).await;
    assert_eq!(again.unwrap_err(), "already-asked");
    // Another person, and the same question after it expired.
    ask(&node, "did:y", &people[0].did, now).await.unwrap();
    ask(&node, "did:x", &people[0].did, now + 4 * DAY).await.unwrap();

    for person in &people[..20] {
        ask(&node, "did:z", &person.did, now).await.unwrap();
    }
    let more = ask(&node, "did:z", &people[20].did, now).await;
    assert_eq!(more.unwrap_err(), "too-many-contacts");
}

#[tokio::test]
async fn ten_questions_to_one_contact_a_day() {
    let node = contact_fixture();
    let bob = contacts(&node, 1).remove(0);
    let now = clock::now_secs();
    for n in 0..10 {
        ask(&node, &format!("did:{n}"), &bob.did, now).await.unwrap();
    }

    let eleventh = ask(&node, "did:10", &bob.did, now).await;
    assert_eq!(eleventh.unwrap_err(), "too-many-questions");
    ask(&node, "did:10", &bob.did, now + DAY + 1).await.unwrap();
}

#[tokio::test]
async fn a_question_that_did_not_go_can_be_asked_again() {
    let node = contact_fixture();
    let bob = contacts(&node, 1).remove(0);
    node.fix.host.on_call("conversation", "conversation.send", |_| {
        Err(ProxyError::Transport("the chat is down".to_string()))
    });
    let now = clock::now_secs();

    let lost = ask(&node, "did:x", &bob.did, now).await.unwrap();

    assert_eq!(lost.state, SentState::NotSent);
    let row = sent(&node, &lost.question_id).await;
    assert!(row.own_cards.is_empty(), "the row is stored before the send");
    ask(&node, "did:x", &bob.did, now).await.unwrap();
}

#[tokio::test]
async fn a_lost_answer_does_not_stop_a_new_question_but_the_day_counts_it() {
    let node = contact_fixture();
    let bob = contacts(&node, 1).remove(0);
    let now = clock::now_secs();
    let first = ask(&node, "did:x", &bob.did, now).await.unwrap();
    let mut row = sent(&node, &first.question_id).await;
    // A part arrived and no answer is held, as after a restore.
    row.arrived = vec![1];
    put_row(&node.fix.host, SENT, &row.question_id, &row).await.unwrap();

    ask(&node, "did:x", &bob.did, now).await.unwrap();

    for n in 0..8 {
        ask(&node, &format!("did:{n}"), &bob.did, now).await.unwrap();
    }
    let more = ask(&node, "did:more", &bob.did, now).await;
    assert_eq!(more.unwrap_err(), "too-many-questions");
}

#[tokio::test]
async fn an_own_question_card_without_a_row_gets_only_its_summary() {
    let node = contact_fixture();
    let bob = contacts(&node, 1).remove(0);
    let payload = payload_about("did:x", 1);
    let mut card = message("m1", &address_of(&bob), &sign_question(&bob, &payload));
    card["direction"] = json!("outgoing");

    node.deliver(&card, DealFixture::now()).await;

    let row = node.card("m1").await;
    assert!(row.verified);
    assert_eq!(row.data.unwrap().as_object().unwrap().len(), 2);
    assert!(node.received(&bob, &payload.question_id).await.is_none());
}
