//! The answers of the methods that show a deal or a standing card.

use serde_json::json;
use syneroym_roym_core::{
    deal::CommitmentKind,
    presentation::{PRESENTATION_VERSION, Presentation},
    record::RECORD_SHOWN_DEAL,
    reputation::show::{SHOWN_DEAL_VERSION, ShownDealPayload},
    services,
    testing::deal::{DealFixture, Party},
    transaction::DealRole,
};

use super::{
    contact_fixtures::contact,
    evidence_fixtures::seed_formed_deal,
    fixtures::{deliver_peer_card, peer_did},
    helpers::{did_for_service, harness},
    shapes::{assert_shape, rpc},
};

#[tokio::test]
async fn shown_record_shapes() {
    let h = harness().await;
    let person = contact(&h).await;
    let home = did_for_service(services::EXCHANGE.name);
    let deal = seed_formed_deal(&h, DealRole::QuoteAuthor, &home).await;

    assert_shape(
        "transaction_standing_card",
        &rpc(&h, "transaction.standing-card", json!({})).await,
    );
    assert_shape(
        "transaction_showable_deals",
        &rpc(&h, "transaction.showable-deals", json!({})).await,
    );
    let item = json!({ "kind": "deal", "agreement": deal.agreement });
    let params = json!({ "conversation": person.conversation, "item": item });
    assert_shape("transaction_show", &rpc(&h, "transaction.show", params).await);

    // The contact shows a deal of their own.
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
    let signer = &person.party.did;
    let card = person.party.sign(RECORD_SHOWN_DEAL, SHOWN_DEAL_VERSION, signer, json!(payload));
    let conversation = &person.conversation;
    deliver_peer_card(
        &h,
        "shown-1",
        conversation,
        &peer_did(),
        RECORD_SHOWN_DEAL,
        SHOWN_DEAL_VERSION,
        &card,
    )
    .await;
    rpc(&h, "transaction.sync", json!({ "conversation": conversation })).await;
    let about = json!({ "subject_did": signer });
    let shown = rpc(&h, "transaction.shown-records", about).await;
    assert_eq!(shown["deals"].as_array().unwrap().len(), 1, "{shown}");
    assert_shape("transaction_shown_records", &shown);
}
