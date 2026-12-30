//! What a backup of this service holds of contact questions.

use std::{collections::BTreeMap, sync::Arc};

use serde_json::{Value, json};
use syneroym_roym_core::{
    backup::{
        Bundle, ImportInput, SECTION_CONTACT_RECEIVED, SECTION_CONTACT_SENT,
        SECTION_CONTACT_SETTINGS,
    },
    method::NoParams,
    reputation::contact::AnswerKind,
    signing,
    testing::deal::{DealFixture, Party},
};

use crate::app::{
    CARDS, CardRow, SCHEMA_VERSION,
    backup::{export, import},
    contact_ops::{
        settings::{AnswerContacts, ContactSettingsInput, contact_settings},
        store::{
            ANSWERS, AnswerRow, RECEIVED, ReceivedState, SENT, SentRow, SentState, answer_is_lost,
        },
    },
    ensure_collections, get_row, put_row,
    tests::{
        contact_fixture::{ContactFixture, contact_fixture, payload_about, question_from},
        contact_send_fixture::Sender,
        fixture_with_master,
    },
};

/// One edit of one exported row.
type Change = fn(&mut Value);

async fn exported(node: &ContactFixture) -> Bundle {
    export(&node.fix.host, NoParams {}).await.expect("export")
}

fn rows<'a>(bundle: &'a Bundle, section: &str) -> &'a [Value] {
    bundle.sections.get(section).map_or(&[], Vec::as_slice)
}

fn question_id(index: u32) -> String {
    format!("{index:032x}")
}

fn sent(index: u32, asked_at_secs: u64, arrived: Vec<u32>) -> SentRow {
    SentRow {
        question_id: question_id(index),
        record_id: "rec_q".to_string(),
        conversation: "conv".to_string(),
        subject_did: "did:key:zSubject".to_string(),
        contact_did: "did:key:zContact".to_string(),
        asked_at_secs,
        expires_at_secs: asked_at_secs + 100,
        state: SentState::Sent,
        of: None,
        arrived,
        own_cards: Vec::new(),
        cards_done: false,
    }
}

#[tokio::test]
async fn a_waiting_question_can_be_answered_after_a_restore() {
    let mut sender = Sender::new(false).await;
    let before = sender.question().await;

    sender.restore().await;

    let after = sender.question().await;
    assert_eq!((after.state, after.subject_did), (before.state, before.subject_did));
    let agreement = sender.deal.agreement.clone();
    assert_eq!(sender.answer(AnswerKind::Deal, &agreement, 1).await, Ok((1, 1, true)));
}

#[tokio::test]
async fn a_restored_node_keeps_the_setting_and_no_answer() {
    let node = contact_fixture();
    let asker = Party::new();
    node.add_contact(&asker);
    let payload = payload_about("did:key:zSubject", 1);
    node.deliver(&question_from(&asker, "m1", &payload), DealFixture::now()).await;
    let host = &node.fix.host;
    put_row(host, SENT, &question_id(7), &sent(7, 1, vec![1])).await.unwrap();
    let answer = AnswerRow {
        question_id: question_id(7),
        record_id: "rec_a".to_string(),
        part: 1,
        of: 1,
        kind: AnswerKind::Deal,
        agreement: "rec_d".to_string(),
        received_at_secs: 1,
        content: json!({ "secret": "the answer" }),
    };
    put_row(host, ANSWERS, &answer.id(), &answer).await.unwrap();
    let off = ContactSettingsInput { answer_contacts: Some(AnswerContacts::Off) };
    contact_settings(host, off).await.unwrap();

    let bundle = exported(&node).await;
    let text = json!(bundle).to_string();
    assert!(!text.contains("the answer"), "the view of an answer is in no backup");
    let restored = fixture_with_master(Arc::clone(&node.fix.master));
    import(&restored.host, ImportInput { bundle }).await.expect("import");

    let lost: SentRow = get_row(&restored.host, SENT, &question_id(7)).await.unwrap().unwrap();
    assert!(answer_is_lost(&restored.host, &lost).await.unwrap());
    let read = ContactSettingsInput { answer_contacts: None };
    let settings = contact_settings(&restored.host, read).await.unwrap();
    assert_eq!(settings.answer_contacts, AnswerContacts::Off);
    let card: CardRow = get_row(&restored.host, CARDS, "m1").await.unwrap().unwrap();
    assert!(!card.verified);
    assert_eq!(card.reason.as_deref(), Some("contact-card-from-backup"));
}

#[tokio::test]
async fn an_export_holds_at_most_one_hundred_rows_of_each_kind() {
    let node = contact_fixture();
    let subject = Party::new();
    node.deal_with("d1", &subject.did, true).await;
    let now = DealFixture::now();
    // One question that waits, older than 120 that need nothing more.
    let asker = Party::new();
    node.add_contact(&asker);
    let waiting = payload_about(&subject.did, 1);
    node.deliver(&question_from(&asker, "m1", &waiting), now).await;
    let host = &node.fix.host;
    let mut row = node.received(&asker, &waiting.question_id).await.unwrap();
    for index in 0..120_u32 {
        row.question_id = question_id(1000 + index);
        row.state = ReceivedState::NoMatch;
        row.received_at_secs = now + u64::from(index) + 1;
        let id = format!("{}|{}", row.asker_did, row.question_id);
        put_row(host, RECEIVED, &id, &row).await.unwrap();
    }
    for index in 0..120 {
        let row = sent(index, u64::from(index), Vec::new());
        put_row(host, SENT, &row.question_id, &row).await.unwrap();
    }

    let bundle = exported(&node).await;

    let received = rows(&bundle, SECTION_CONTACT_RECEIVED);
    assert_eq!(received.len(), 100);
    assert_eq!(received[0]["payload"]["question_id"], json!(waiting.question_id));
    let sent_rows = rows(&bundle, SECTION_CONTACT_SENT);
    assert_eq!(sent_rows.len(), 100);
    assert_eq!(sent_rows[0]["id"], json!(question_id(119)));
}

#[tokio::test]
async fn a_bad_row_refuses_the_whole_import() {
    let node = contact_fixture();
    let host = &node.fix.host;
    ensure_collections(host).await.unwrap();
    put_row(host, SENT, &question_id(1), &sent(1, 1, vec![1])).await.unwrap();
    let off = ContactSettingsInput { answer_contacts: Some(AnswerContacts::Off) };
    contact_settings(host, off).await.unwrap();
    let bundle = exported(&node).await;
    let changes: [(&str, Change); 4] = [
        (SECTION_CONTACT_SENT, |row| row["id"] = json!("another")),
        (SECTION_CONTACT_SENT, |row| row["payload"]["arrived"] = json!([9])),
        (SECTION_CONTACT_SENT, |row| row["payload"]["signed_text"] = json!("x")),
        (SECTION_CONTACT_SETTINGS, |row| row["payload"]["answer_contacts"] = json!("all")),
    ];
    for (index, (section, change)) in changes.iter().enumerate() {
        let mut sections: BTreeMap<_, _> = bundle.sections.clone();
        change(&mut sections.get_mut(*section).unwrap()[0]);
        let mut tampered =
            Bundle::new(node.fix.master_did.clone(), SCHEMA_VERSION, sections).unwrap();
        signing::sign_bundle(host, &mut tampered, DealFixture::now()).await.unwrap();

        let target = fixture_with_master(Arc::clone(&node.fix.master));
        let refused = import(&target.host, ImportInput { bundle: tampered }).await;

        let data = refused.expect_err("refused").error.unwrap().data.unwrap();
        assert_eq!(data["code"], json!("bad-contact-row"), "change {index}");
    }
}
