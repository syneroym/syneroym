//! The answers of the contact question methods.

use serde_json::json;
use syneroym_roym_core::{
    deal::CommitmentKind, services, testing::deal::DealFixture, transaction::DealRole,
};

use super::{
    contact_fixtures::contact,
    evidence_fixtures::seed_formed_deal,
    helpers::{did_for_service, harness},
    shapes::{assert_shape, rpc},
};

#[tokio::test]
async fn contact_question_shapes() {
    let h = harness().await;
    let person = contact(&h).await;
    let home = did_for_service(services::EXCHANGE.name);
    let deal = seed_formed_deal(&h, DealRole::QuoteAuthor, &home).await;
    let subject = deal.counterparty.did.clone();
    assert_shape(
        "transaction_contact_settings",
        &rpc(&h, "transaction.contact-settings", json!({})).await,
    );

    // The person asks the contact, and the contact answers.
    let params = json!({ "subject_did": subject, "contact_did": person.party.did });
    let asked = rpc(&h, "transaction.ask-contact", params).await;
    assert_shape("transaction_ask_contact", &asked);
    let question_id = asked["question_id"].as_str().unwrap().to_string();
    // A deal between the contact and the subject, whose halves answer it.
    let owed = [(DealRole::QuoteAuthor, CommitmentKind::Fulfilment)];
    let theirs =
        DealFixture::between(person.party.clone(), deal.counterparty.clone(), "", &owed, 1);
    person.answers(&h, "answer-1", &question_id, &theirs).await;
    let about = json!({ "subject_did": subject });
    assert_shape("transaction_asked_contacts", &rpc(&h, "transaction.asked-contacts", about).await);
    let read = json!({ "question_id": question_id });
    assert_shape(
        "transaction_contact_answers",
        &rpc(&h, "transaction.contact-answers", read).await,
    );

    // The contact asks the person about the other party of their deal.
    let question_id = person.asks(&h, &subject, 1).await;
    let key = json!({ "asker_did": person.party.did, "question_id": question_id });
    assert_shape(
        "transaction_contact_questions",
        &rpc(&h, "transaction.contact-questions", json!({})).await,
    );
    let mut answer = key.clone();
    answer["item"] = json!({ "kind": "deal", "agreement": deal.agreement });
    answer["of"] = json!(2);
    assert_shape(
        "transaction_answer_contact",
        &rpc(&h, "transaction.answer-contact", answer).await,
    );
    assert_shape(
        "transaction_contact_question",
        &rpc(&h, "transaction.contact-question", key.clone()).await,
    );
    assert_shape("transaction_decline_contact", &rpc(&h, "transaction.decline-contact", key).await);
}
