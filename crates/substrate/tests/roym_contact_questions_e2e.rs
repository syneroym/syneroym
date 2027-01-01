#![allow(
    clippy::cognitive_complexity,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    dead_code
)]
//! Asking a contact about a person, on three nodes with real signatures and
//! addresses.

use std::time::Duration;

use rustls::crypto::aws_lc_rs;
use serde_json::{Value, json};

mod common;

use common::{
    roym::{RoymNode as Node, boot_pair, roym_artifacts_present, wait_until},
    roym_contacts::{formed_deal, saves_contact},
    roym_want::{boot_third, open_direct, profile_set, sync},
};

/// The question that `asker` sends `contact` about `subject`.
async fn asks(asker: &Node, contact: &Node, subject: &Node) -> String {
    let params = json!({
        "subject_did": subject.owner_did(),
        "contact_did": contact.owner_did(),
    });
    let asked = asker.rpc_ok("transaction.ask-contact", params).await;
    assert_eq!(asked["state"], "sent", "{asked}");
    asked["question_id"].as_str().unwrap().to_string()
}

/// Bob answers Alice's question with the deal and the opinion.
async fn answers_both(bob: &Node, alice: &Node, question_id: &str, agreement: &str) {
    let conv = open_direct(bob, alice).await;
    let filed = wait_until(Duration::from_secs(60), || async {
        sync(bob, &conv).await;
        let listed = bob.rpc_ok("transaction.contact-questions", json!({})).await;
        listed["questions"].as_array().is_some_and(|rows| !rows.is_empty())
    })
    .await;
    assert!(filed, "Bob has the question");

    let key = json!({ "asker_did": alice.owner_did(), "question_id": question_id });
    let offered = bob.rpc_ok("transaction.contact-question", key.clone()).await;
    assert_eq!(offered["deals"][0]["agreement"], agreement, "{offered}");
    assert_eq!(offered["deals"][0]["opinion"]["at"], "kept", "{offered}");

    let (_, _, before) = bob.rpc_sized("conversation.export", json!({})).await;
    for (part, kind) in [(1, "deal"), (2, "opinion")] {
        let mut answer = key.clone();
        answer["item"] = json!({ "kind": kind, "agreement": agreement });
        answer["of"] = json!(2);
        let sent = bob.rpc_ok("transaction.answer-contact", answer).await;
        assert_eq!(sent, json!({ "part": part, "of": 2, "sent": true }), "{kind}");
    }
    let (_, _, after) = bob.rpc_sized("conversation.export", json!({})).await;
    eprintln!("conversation.export: {before} bytes before the two answer cards, {after} after");
}

/// What Alice reads, once both cards arrived.
async fn reads_both(alice: &Node, bob: &Node, question_id: &str) -> Vec<Value> {
    let conv = open_direct(alice, bob).await;
    let params = json!({ "question_id": question_id });
    let arrived = wait_until(Duration::from_secs(60), || async {
        sync(alice, &conv).await;
        let read = alice.rpc_ok("transaction.contact-answers", params.clone()).await;
        read["answers"].as_array().is_some_and(|rows| rows.len() == 2)
    })
    .await;
    assert!(arrived, "Alice has both answers");
    let read = alice.rpc_ok("transaction.contact-answers", params).await;
    read["answers"].as_array().unwrap().clone()
}

/// Chitra is not in Bob's contacts, so her question stops at his node.
async fn a_stranger_gets_nothing(chitra: &Node, bob: &Node, alice: &Node) {
    saves_contact(chitra, bob, "Bob").await;
    let question_id = asks(chitra, bob, alice).await;
    let conv = open_direct(bob, chitra).await;
    let refused = wait_until(Duration::from_secs(60), || async {
        sync(bob, &conv).await;
        let thread = bob.rpc_ok("transaction.thread", json!({ "conversation": conv })).await;
        thread["cards"].as_array().unwrap().iter().any(|card| {
            card["card_type"] == "reputation-question"
                && card["data"]["standing"] == "not-a-contact"
        })
    })
    .await;
    assert!(refused, "Bob's card says not-a-contact");
    let listed = bob.rpc_ok("transaction.contact-questions", json!({})).await;
    let rows = listed["questions"].as_array().unwrap();
    assert!(!rows.iter().any(|row| row["question_id"] == question_id.as_str()), "{listed}");
    let read = json!({ "question_id": question_id });
    let answers = chitra.rpc_ok("transaction.contact-answers", read).await;
    assert_eq!(answers["answers"], json!([]), "{answers}");
}

#[tokio::test]
async fn a_contact_shows_a_deal_and_an_opinion_and_a_stranger_gets_nothing() {
    let _guard = common::serial_guard().await;
    let _ = aws_lc_rs::default_provider().install_default();
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let (alice, bob) = boot_pair().await;
    profile_set(&alice, "Alice").await;
    profile_set(&bob, "Bob").await;
    let chitra = boot_third(&alice.registry_url, "Chitra").await;

    let agreement = formed_deal(&bob, &chitra).await;
    let opinion = json!({
        "agreement": agreement, "rating": 2,
        "text": { "lang": "en", "text": "Paid on time." },
    });
    bob.rpc_ok("transaction.write-opinion", opinion).await;
    saves_contact(&alice, &bob, "Bob").await;
    saves_contact(&bob, &alice, "Alice").await;

    let question_id = asks(&alice, &bob, &chitra).await;
    answers_both(&bob, &alice, &question_id, &agreement).await;
    let answers = reads_both(&alice, &bob, &question_id).await;
    assert_eq!(answers[0]["content"]["kind"], "deal", "{answers:?}");
    assert_eq!(answers[1]["content"]["kind"], "opinion", "{answers:?}");
    assert_eq!(answers[1]["content"]["rating"], 2, "{answers:?}");

    a_stranger_gets_nothing(&chitra, &bob, &alice).await;
}
