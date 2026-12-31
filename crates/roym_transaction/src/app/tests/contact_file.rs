//! Filing a question that arrived, rule by rule.

use std::{mem, sync::Mutex};

use serde_json::{Value, json};
use syneroym_app_host::types::proxy::ProxyError;
use syneroym_roym_core::{
    reputation::contact::QUESTION_LIFE_SECS,
    testing::deal::{CONVERSATION, DealFixture, Party},
};

use crate::app::{
    CARDS, CardRow,
    contact_ops::{
        settings::{AnswerContacts, ContactSettingsInput, contact_settings},
        store::{RECEIVED, ReceivedState},
    },
    delete_row, get_row, put_row,
    sync::{SyncInput, sync_at},
    tests::contact_fixture::{
        ContactFixture, address_of, contact_fixture, message, payload_about, question_from,
        sign_question,
    },
};

/// The standing that the card of a question without a row carries.
fn standing(card: &CardRow) -> Option<&str> {
    card.data.as_ref()?.get("standing").and_then(Value::as_str)
}

async fn file(node: &ContactFixture, card: &Value) -> CardRow {
    node.deliver(card, DealFixture::now()).await;
    node.card(card["id"].as_str().unwrap()).await
}

#[tokio::test]
async fn a_question_of_a_contact_about_a_past_party_waits() {
    let node = contact_fixture();
    let (asker, subject) = (Party::new(), Party::new());
    node.add_contact(&asker);
    node.deal_with("d1", &subject.did, true).await;
    let payload = payload_about(&subject.did, 1);

    let card = file(&node, &question_from(&asker, "m1", &payload)).await;

    let row = node.received(&asker, &payload.question_id).await.unwrap();
    assert_eq!(row.state, ReceivedState::Waiting);
    assert_eq!(row.subject_did.as_deref(), Some(subject.did.as_str()));
    assert!(card.verified);
    assert_eq!(standing(&card), None);
    let data = card.data.unwrap();
    assert!(data.get("salt").is_none() && data.get("subject_hash").is_none(), "{data}");
    assert!(node.fix.host.sent_cards().is_empty(), "filing sends nothing");
}

#[tokio::test]
async fn a_question_is_matched_to_the_person_that_it_asks_about() {
    let node = contact_fixture();
    let (asker, first, second) = (Party::new(), Party::new(), Party::new());
    node.add_contact(&asker);
    node.deal_with("d1", &first.did, true).await;
    node.deal_with("d2", &second.did, true).await;

    for (question, message_id, subject) in [(1, "m1", &first), (2, "m2", &second)] {
        let payload = payload_about(&subject.did, question);
        file(&node, &question_from(&asker, message_id, &payload)).await;

        let row = node.received(&asker, &payload.question_id).await.unwrap();
        assert_eq!(row.subject_did.as_deref(), Some(subject.did.as_str()), "{message_id}");
    }
}

#[tokio::test]
async fn a_question_about_nobody_the_owner_knows_is_kept_as_no_match() {
    let node = contact_fixture();
    let (asker, subject) = (Party::new(), Party::new());
    node.add_contact(&asker);
    // Only the owner signed, so there is no deal yet.
    node.deal_with("d1", &subject.did, false).await;
    let payload = payload_about(&subject.did, 1);

    file(&node, &question_from(&asker, "m1", &payload)).await;

    let row = node.received(&asker, &payload.question_id).await.unwrap();
    assert_eq!(row.state, ReceivedState::NoMatch);
    assert_eq!(row.subject_did, None);
}

#[tokio::test]
async fn a_card_that_breaks_the_first_two_rules_is_refused() {
    let node = contact_fixture();
    let asker = Party::new();
    node.add_contact(&asker);
    let mut wrong_chat = payload_about("did:key:zX", 1);
    wrong_chat.conversation = "conv:other".to_string();
    let mut too_long = payload_about("did:key:zX", 2);
    too_long.expires_at_secs = asker.signed_at() + QUESTION_LIFE_SECS + 1;

    for (id, payload) in [("m1", wrong_chat), ("m2", too_long)] {
        let card = file(&node, &question_from(&asker, id, &payload)).await;
        assert!(!card.verified && card.reason.is_some(), "{id}");
        assert!(node.received(&asker, &payload.question_id).await.is_none(), "{id}");
    }
}

#[tokio::test]
async fn a_question_with_no_row_says_why_on_its_card() {
    let node = contact_fixture();
    let (asker, stranger, subject) = (Party::new(), Party::new(), Party::new());
    node.add_contact(&asker);

    // The setting comes before every other rule.
    let off = ContactSettingsInput { answer_contacts: Some(AnswerContacts::Off) };
    contact_settings(&node.fix.host, off).await.unwrap();
    let asked = payload_about(&subject.did, 1);
    let card = file(&node, &question_from(&asker, "m1", &asked)).await;
    assert_eq!(standing(&card), Some("off"));
    let ask = ContactSettingsInput { answer_contacts: Some(AnswerContacts::Ask) };
    contact_settings(&node.fix.host, ask).await.unwrap();

    // Expired comes before not a contact.
    let mut old = payload_about(&subject.did, 2);
    old.expires_at_secs = DealFixture::now();
    let card = file(&node, &question_from(&stranger, "m2", &old)).await;
    assert_eq!(standing(&card), Some("expired"));

    let asked = payload_about(&subject.did, 3);
    let card = file(&node, &question_from(&stranger, "m3", &asked)).await;
    assert_eq!(standing(&card), Some("not-a-contact"));

    // Passed on: the signer is a contact, and the sender is another person.
    let asked = payload_about(&subject.did, 4);
    let passed_on = message("m4", &address_of(&stranger), &sign_question(&asker, &asked));
    let card = file(&node, &passed_on).await;
    assert_eq!(standing(&card), Some("not-a-contact"));
    assert!(node.received(&asker, &asked.question_id).await.is_none());
}

#[tokio::test]
async fn one_asker_gets_ten_rows_a_day() {
    let node = contact_fixture();
    let asker = Party::new();
    node.add_contact(&asker);
    for n in 1..=10 {
        let payload = payload_about("did:key:zX", n);
        let card = file(&node, &question_from(&asker, &format!("m{n}"), &payload)).await;
        assert_eq!(standing(&card), None, "{n}");
    }

    let eleventh = payload_about("did:key:zX", 11);
    let card = file(&node, &question_from(&asker, "m11", &eleventh)).await;
    assert_eq!(standing(&card), Some("too-many"));
    assert!(node.received(&asker, &eleventh.question_id).await.is_none());

    // A day later the limit is free again.
    let id = format!("{}|{}", asker.did, payload_about("did:key:zX", 1).question_id);
    let mut first = node.received(&asker, &payload_about("x", 1).question_id).await.unwrap();
    first.received_at_secs -= 86_401;
    put_row(&node.fix.host, RECEIVED, &id, &first).await.unwrap();
    let again = payload_about("did:key:zX", 12);
    let card = file(&node, &question_from(&asker, "m12", &again)).await;
    assert_eq!(standing(&card), None);
}

#[tokio::test]
async fn a_question_about_the_asker_themself_is_marked() {
    let node = contact_fixture();
    let asker = Party::new();
    node.add_contact(&asker);
    node.deal_with("d1", &asker.did, true).await;
    let payload = payload_about(&asker.did, 1);

    file(&node, &question_from(&asker, "m1", &payload)).await;

    let row = node.received(&asker, &payload.question_id).await.unwrap();
    assert_eq!(row.state, ReceivedState::AboutTheAsker);
}

#[tokio::test]
async fn a_card_that_comes_again_changes_no_row() {
    let node = contact_fixture();
    let (asker, subject) = (Party::new(), Party::new());
    node.add_contact(&asker);
    node.deal_with("d1", &subject.did, true).await;
    let payload = payload_about(&subject.did, 1);
    let first = question_from(&asker, "m1", &payload);
    file(&node, &first).await;
    let id = format!("{}|{}", asker.did, payload.question_id);

    for state in [ReceivedState::Declined, ReceivedState::Answered] {
        let mut row = node.received(&asker, &payload.question_id).await.unwrap();
        row.state = state;
        put_row(&node.fix.host, RECEIVED, &id, &row).await.unwrap();
        let mut again = first.clone();
        again["id"] = json!(format!("m-{state:?}"));
        let card = file(&node, &again).await;
        assert!(card.repeat && card.verified);
        let row = node.received(&asker, &payload.question_id).await.unwrap();
        assert_eq!(row.state, state);
    }

    // Another record under the same id.
    let mut other = payload.clone();
    other.expires_at_secs -= 1;
    let card = file(&node, &question_from(&asker, "m9", &other)).await;
    assert_eq!(card.reason.as_deref(), Some("question-reused"));
}

#[tokio::test]
async fn a_stop_between_the_two_rows_is_finished_by_the_next_sync() {
    let node = contact_fixture();
    let (asker, subject) = (Party::new(), Party::new());
    node.add_contact(&asker);
    let payload = payload_about(&subject.did, 1);
    let card = question_from(&asker, "m1", &payload);
    file(&node, &card).await;
    delete_row(&node.fix.host, CARDS, "m1").await.unwrap();

    let filed = file(&node, &card).await;

    assert!(!filed.repeat, "the same message is not a repeat");
    assert!(get_row::<CardRow, _>(&node.fix.host, CARDS, "m1").await.unwrap().is_some());
}

#[tokio::test]
async fn when_profile_does_not_answer_nothing_is_decided() {
    let node = contact_fixture();
    let (asker, subject) = (Party::new(), Party::new());
    let payload = payload_about(&subject.did, 1);
    let card = question_from(&asker, "m1", &payload);
    let address = address_of(&asker);
    let did = asker.did.clone();
    let failed_once = Mutex::new(false);
    node.fix.host.on_call("profile", "contacts.get", move |_| {
        let mut failed = failed_once.lock().unwrap();
        if !mem::replace(&mut *failed, true) {
            return Err(ProxyError::Transport("profile is down".to_string()));
        }
        Ok(json!({
            "person_did": did,
            "display_name": null,
            "conversation_address": address,
            "favourite": false,
            "added_at_secs": 1,
            "from_profile_record": null,
        })
        .to_string())
    });
    node.fix.host.on_call("conversation", "conversation.changes", move |params| {
        let input: Value = serde_json::from_str(&params).unwrap();
        let after = input["after_seq"].as_u64().unwrap_or(0);
        let messages = if after == 0 { vec![card.clone()] } else { Vec::new() };
        let result = json!({ "messages": messages, "last_seq": 1, "kind": "direct" });
        Ok(json!({ "result": result }).to_string())
    });
    let read = || SyncInput { conversation: CONVERSATION.to_string(), full: false };

    assert!(sync_at(&node.fix.host, read(), DealFixture::now()).await.is_err());
    assert!(node.received(&asker, &payload.question_id).await.is_none());

    sync_at(&node.fix.host, read(), DealFixture::now()).await.unwrap();
    assert!(node.received(&asker, &payload.question_id).await.is_some());
}
