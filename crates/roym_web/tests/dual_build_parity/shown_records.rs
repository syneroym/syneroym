//! Scenarios 361 and 362: showing a deal and a standing card, and reading what
//! another person showed, on both builds.

use serde_json::{Value, json};
use syneroym_roym_core::{
    deal::CommitmentKind,
    presentation::{PRESENTATION_VERSION, Presentation},
    record::{RECORD_SHOWN_DEAL, RECORD_STANDING_CARD},
    reputation::show::{
        SHOWN_DEAL_VERSION, STANDING_CARD_VERSION, ShownDealPayload, StandingCardPayload,
        StandingTotal,
    },
    services,
    testing::deal::{DealFixture, Party},
    transaction::DealRole,
};

use super::{
    contact_fixtures::{Contact, contact},
    evidence::comparable,
    evidence_fixtures::seed_formed_deal,
    fixtures::{both_rpc, deliver_peer_card, env, peer_did},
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

/// The contact's card arrives, and the owner's node files it.
async fn arrives(h: &Harness, person: &Contact, card_type: &str, version: u32, payload: Value) {
    let signer = &person.party.did;
    let envelope = person.party.sign(card_type, version, signer, payload);
    let conversation = &person.conversation;
    let message = format!("{card_type}-1");
    deliver_peer_card(h, &message, conversation, &peer_did(), card_type, version, &envelope).await;
    both_rpc(h, "transaction.sync", json!({ "conversation": conversation })).await;
}

async fn shown_by(h: &Harness, person: &Contact) -> Value {
    same(h, "transaction.shown-records", json!({ "subject_did": person.party.did })).await
}

#[tokio::test]
async fn scenario_361_a_deal_is_shown_and_one_is_read_parity() {
    let h = harness().await;
    let person = contact(&h).await;
    let home = did_for_service(services::EXCHANGE.name);
    let deal = seed_formed_deal(&h, DealRole::QuoteAuthor, &home).await;

    let listed = same(&h, "transaction.showable-deals", json!({})).await;
    assert_eq!(listed["deals"][0]["agreement"], deal.agreement, "{listed}");

    let item = json!({ "kind": "deal", "agreement": deal.agreement });
    let params = json!({ "conversation": person.conversation, "item": item });
    let sent = same(&h, "transaction.show", params).await;
    assert_eq!(sent["sent"], true, "{sent}");

    let unknown = json!({ "kind": "deal", "agreement": "rec_none" });
    let params = json!({ "conversation": person.conversation, "item": unknown });
    let (w, n) = both_rpc(&h, "transaction.show", params).await;
    assert_eq!(w["error"]["data"], n["error"]["data"], "refusal parity");
    assert_eq!(w["error"]["data"]["code"], "deal-not-formed", "{w}");

    let owed = [(DealRole::QuoteAuthor, CommitmentKind::Fulfilment)];
    let theirs = DealFixture::between(person.party.clone(), Party::new(), "", &owed, 1);
    let payload = ShownDealPayload {
        conversation: person.conversation.clone(),
        presentation: Presentation {
            presentation_version: PRESENTATION_VERSION,
            records: theirs.halves().to_vec(),
            disclosures: Vec::new(),
        },
    };
    arrives(&h, &person, RECORD_SHOWN_DEAL, SHOWN_DEAL_VERSION, json!(payload)).await;
    let read = shown_by(&h, &person).await;
    assert_eq!(read["deals"][0]["view"]["deal"]["agreement"], theirs.agreement, "{read}");

    let call = env("transaction.show", json!({}));
    let (w, n) = h.wire_invoke(services::TRANSACTION, &call).await;
    assert_eq!(w["error"]["code"], -32013, "{w}");
    assert_eq!(n["error"]["code"], -32013, "{n}");
}

#[tokio::test]
async fn scenario_362_a_standing_card_is_shown_and_one_is_read_parity() {
    let h = harness().await;
    let person = contact(&h).await;
    let (w, n) = both_rpc(&h, "transaction.standing-card", json!({})).await;
    assert_eq!(w["error"]["data"], n["error"]["data"], "refusal parity");
    assert_eq!(w["error"]["data"]["code"], "nothing-to-show", "{w}");

    let home = did_for_service(services::EXCHANGE.name);
    seed_formed_deal(&h, DealRole::QuoteAuthor, &home).await;
    let numbers = same(&h, "transaction.standing-card", json!({})).await;
    assert_eq!(numbers["agreements"], 1, "{numbers}");
    assert_eq!(numbers["distinct_counterparties"], 1, "{numbers}");
    let item = json!({ "kind": "standing-card" });
    let params = json!({ "conversation": person.conversation, "item": item });
    let sent = same(&h, "transaction.show", params).await;
    assert_eq!(sent["sent"], true, "{sent}");

    let payload = StandingCardPayload {
        conversation: person.conversation.clone(),
        first_agreement_at_secs: DealFixture::now(),
        agreements: 3,
        distinct_counterparties: 2,
        outstanding: vec![StandingTotal { currency: "INR".to_string(), total_minor: 500 }],
    };
    arrives(&h, &person, RECORD_STANDING_CARD, STANDING_CARD_VERSION, json!(payload)).await;
    let read = shown_by(&h, &person).await;
    assert_eq!(read["standing_card"]["agreements"], 3, "{read}");
    assert_eq!(read["standing_card"]["outstanding"][0]["total_minor"], 500, "{read}");
}
