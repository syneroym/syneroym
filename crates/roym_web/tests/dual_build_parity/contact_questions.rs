//! Scenarios 357 to 360: asking contacts about a person and answering, on both
//! builds.

use serde_json::{Value, json};
use syneroym_roym_core::{
    deal::CommitmentKind,
    services,
    testing::deal::{DealFixture, Party},
    transaction::DealRole,
};

use super::{
    contact_fixtures::contact,
    evidence::comparable,
    evidence_fixtures::seed_formed_deal,
    fixtures::{both_rpc, env},
    helpers::{Harness, did_for_service, harness},
};

/// The same call on both builds, which must give the same result but for ids
/// and times.
async fn same(h: &Harness, method: &str, params: Value) -> Value {
    let (w, n) = both_rpc(h, method, params).await;
    assert!(w["error"].is_null(), "{method} wasm: {w}");
    assert_eq!(comparable(&w), comparable(&n), "{method} parity");
    w["result"].clone()
}

#[tokio::test]
async fn scenario_357_a_question_is_asked_and_one_is_filed_parity() {
    let h = harness().await;
    let asker = contact(&h).await;
    let home = did_for_service(services::EXCHANGE.name);
    let deal = seed_formed_deal(&h, DealRole::QuoteAuthor, &home).await;

    let params = json!({ "subject_did": "did:key:zSubject", "contact_did": asker.party.did });
    let (w, n) = both_rpc(&h, "transaction.ask-contact", params.clone()).await;
    for answer in [&w, &n] {
        assert_eq!(answer["result"]["state"], "sent", "{answer}");
    }
    let about = json!({ "subject_did": "did:key:zSubject" });
    let (w, n) = both_rpc(&h, "transaction.asked-contacts", about).await;
    for answer in [&w, &n] {
        assert_eq!(answer["result"]["questions"][0]["arrived"], 0, "{answer}");
    }
    // Each build made its own question, so the contact answers both.
    let owed = [(DealRole::QuoteAuthor, CommitmentKind::Fulfilment)];
    let theirs = DealFixture::between(asker.party.clone(), Party::new(), "", &owed, 1);
    let subject = theirs.counterparty.did.clone();
    let params_about = json!({ "subject_did": subject, "contact_did": asker.party.did });
    let (w, n) = both_rpc(&h, "transaction.ask-contact", params_about).await;
    let about_subject = [&w, &n].map(|a| a["result"]["question_id"].as_str().unwrap().to_string());
    for (index, id) in about_subject.iter().enumerate() {
        asker.answers(&h, &format!("answer-{index}"), id, &theirs).await;
    }
    let (w, _) =
        both_rpc(&h, "transaction.contact-answers", json!({ "question_id": about_subject[0] }))
            .await;
    let (_, n) =
        both_rpc(&h, "transaction.contact-answers", json!({ "question_id": about_subject[1] }))
            .await;
    assert_eq!(comparable(&w)["result"]["answers"], comparable(&n)["result"]["answers"]);
    assert_eq!(w["result"]["answers"][0]["content"]["kind"], "deal", "{w}");

    let (w, n) = both_rpc(&h, "transaction.ask-contact", params).await;
    assert_eq!(w["error"]["data"], n["error"]["data"], "refusal parity");
    assert_eq!(w["error"]["data"]["code"], "already-asked", "{w}");

    asker.asks(&h, &deal.counterparty.did, 1).await;
    let listed = same(&h, "transaction.contact-questions", json!({})).await;
    assert_eq!(listed["questions"][0]["state"], "waiting", "{listed}");
    assert_eq!(listed["questions"][0]["subject_did"], deal.counterparty.did, "{listed}");

    let call = env("transaction.ask-contact", json!({}));
    let (w, n) = h.wire_invoke(services::TRANSACTION, &call).await;
    assert_eq!(w["error"]["code"], -32013, "{w}");
    assert_eq!(n["error"]["code"], -32013, "{n}");
}

#[tokio::test]
async fn scenario_358_a_question_is_answered_with_a_deal_parity() {
    let h = harness().await;
    let asker = contact(&h).await;
    let home = did_for_service(services::EXCHANGE.name);
    let deal = seed_formed_deal(&h, DealRole::QuoteAuthor, &home).await;
    let question_id = asker.asks(&h, &deal.counterparty.did, 1).await;
    let key = json!({ "asker_did": asker.party.did, "question_id": question_id });

    let offered = same(&h, "transaction.contact-question", key.clone()).await;
    assert_eq!(offered["deals"][0]["agreement"], deal.agreement, "{offered}");

    let mut answer = key.clone();
    answer["item"] = json!({ "kind": "deal", "agreement": deal.agreement });
    answer["of"] = json!(1);
    let sent = same(&h, "transaction.answer-contact", answer.clone()).await;
    assert_eq!(sent, json!({ "part": 1, "of": 1, "sent": true }));
    assert_eq!(same(&h, "transaction.answer-contact", answer).await, sent);
    let after = same(&h, "transaction.contact-question", key).await;
    assert_eq!(after["state"], "answered", "{after}");
}

#[tokio::test]
async fn scenario_359_a_question_is_answered_with_a_kept_opinion_parity() {
    let h = harness().await;
    let asker = contact(&h).await;
    let deal = seed_formed_deal(&h, DealRole::Counterparty, "").await;
    let words = json!({
        "agreement": deal.agreement, "rating": 2,
        "text": { "lang": "en", "text": "On time." },
    });
    both_rpc(&h, "transaction.write-opinion", words).await;
    let question_id = asker.asks(&h, &deal.author.did, 2).await;

    let mut answer = json!({ "asker_did": asker.party.did, "question_id": question_id });
    answer["item"] = json!({ "kind": "opinion", "agreement": deal.agreement });
    answer["of"] = json!(1);
    let sent = same(&h, "transaction.answer-contact", answer).await;

    assert_eq!(sent["sent"], true, "{sent}");
}

#[tokio::test]
async fn scenario_360_the_setting_and_the_backup_parity() {
    let h = harness().await;
    let asker = contact(&h).await;
    let params = json!({ "subject_did": "did:key:zSubject", "contact_did": asker.party.did });
    both_rpc(&h, "transaction.ask-contact", params).await;
    let off = json!({ "answer_contacts": "off" });
    same(&h, "transaction.contact-settings", off).await;
    asker.asks(&h, "did:key:zSubject", 1).await;
    let listed = same(&h, "transaction.contact-questions", json!({})).await;
    assert_eq!(listed["questions"], json!([]), "{listed}");

    let (w, n) = both_rpc(&h, "transaction.export", json!({})).await;
    for bundle in [&w, &n] {
        let sections = &bundle["result"]["sections"];
        assert_eq!(sections["contact_questions_sent"].as_array().unwrap().len(), 1);
        assert_eq!(sections["contact_questions_received"], json!([]));
        assert_eq!(sections["contact_settings"][0]["payload"]["answer_contacts"], "off");
    }
    let params = json!({ "bundle": w["result"] });
    let (w, _) = both_rpc(&h, "transaction.import", params).await;
    assert_eq!(w["result"]["imported"], true, "{w}");
    let read = same(&h, "transaction.contact-settings", json!({})).await;
    assert_eq!(read["answer_contacts"], "off", "{read}");
}
