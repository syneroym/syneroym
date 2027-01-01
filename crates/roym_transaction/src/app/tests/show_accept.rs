//! What the reader's node keeps of a card that somebody showed.

use serde_json::{Value, json};
use syneroym_roym_core::{
    deal::{CommitmentKind, transition::CommitmentState},
    paging,
    presentation::{PRESENTATION_VERSION, Presentation},
    record::{RECORD_SHOWN_DEAL, RECORD_STANDING_CARD},
    reputation::show::{
        SHOWN_DEAL_VERSION, STANDING_CARD_VERSION, ShownDealPayload, StandingCardPayload,
    },
    testing::deal::{CONVERSATION, DealFixture, Party},
    transaction::DealRole,
};

use super::contact_fixture::{ContactFixture, address_of, contact_fixture, message};
use crate::app::{
    self, CARDS, CardRow, get_row, put_row,
    show_ops::store::{
        MAX_DEALS_PER_SIGNER, MAX_SHOWN_DEALS, MAX_STANDING_CARDS, SHOWN_DEALS, STANDING_CARDS,
        ShownDealRow, StandingRow, deal_row_id,
    },
    sync::FileCardResult,
};

/// A deal between `subject` and a third person, which nobody else holds.
fn deal_of(subject: &Party, sequence: u32) -> DealFixture {
    let owed = [(DealRole::QuoteAuthor, CommitmentKind::Fulfilment)];
    let exchange = Party::new().did;
    DealFixture::between(subject.clone(), Party::new(), &exchange, &owed, sequence)
}

fn shown_card(signer: &Party, deal: &DealFixture, conversation: &str) -> String {
    let mut records = deal.halves().to_vec();
    records.push(deal.snapshot(1, &deal.all(CommitmentState::Promised)));
    let presentation = Presentation {
        presentation_version: PRESENTATION_VERSION,
        records,
        disclosures: Vec::new(),
    };
    let payload = ShownDealPayload { conversation: conversation.to_string(), presentation };
    signer.sign(RECORD_SHOWN_DEAL, SHOWN_DEAL_VERSION, &signer.did, json!(payload))
}

fn standing_payload(agreements: u32) -> StandingCardPayload {
    StandingCardPayload {
        conversation: CONVERSATION.to_string(),
        first_agreement_at_secs: 5,
        agreements,
        distinct_counterparties: 1,
        outstanding: Vec::new(),
    }
}

fn standing_card(signer: &Party, agreements: u32) -> String {
    let payload = json!(standing_payload(agreements));
    signer.sign(RECORD_STANDING_CARD, STANDING_CARD_VERSION, &signer.did, payload)
}

/// The message that brings `envelope` to the reader, at its own arrival time.
async fn deliver(reader: &ContactFixture, id: &str, envelope: &str, now: u64) -> FileCardResult {
    reader.deliver(&message(id, "address", envelope), now).await
}

async fn deal_row(
    reader: &ContactFixture,
    signer: &Party,
    agreement: &str,
) -> Option<ShownDealRow> {
    let id = deal_row_id(&signer.did, agreement);
    get_row(&reader.fix.host, SHOWN_DEALS, &id).await.unwrap()
}

async fn card_row(reader: &ContactFixture, id: &str) -> CardRow {
    get_row(&reader.fix.host, CARDS, id).await.unwrap().expect("a card row")
}

async fn rows_in(reader: &ContactFixture, collection: &str) -> usize {
    paging::count(&reader.fix.host, collection, None).await.unwrap()
}

#[tokio::test]
async fn a_shown_deal_is_checked_and_kept_without_its_signed_text() {
    let reader = contact_fixture();
    let subject = Party::new();
    let deal = deal_of(&subject, 1);
    let card = shown_card(&subject, &deal, CONVERSATION);

    let filed = deliver(&reader, "m1", &card, DealFixture::now()).await;

    assert!(!filed.refused);
    let row = deal_row(&reader, &subject, &deal.agreement).await.expect("a kept deal");
    assert_eq!(row.signer_did, subject.did);
    assert_eq!(row.view.deal.agreement, deal.agreement);
    let text = serde_json::to_string(&row).unwrap();
    assert!(!text.contains("signature"), "no signed text is kept: {text}");
    let shown = card_row(&reader, "m1").await;
    assert!(shown.verified);
    assert_eq!(shown.data, Some(json!({ "kind": "deal" })));
    assert_eq!(shown.issuer.as_deref(), Some(subject.did.as_str()));
}

#[tokio::test]
async fn a_card_that_must_not_be_shown_is_refused_and_keeps_nothing() {
    let reader = contact_fixture();
    let subject = Party::new();
    let deal = deal_of(&subject, 1);
    let passed_on = shown_card(&subject, &deal, "conv_another");
    let stranger = shown_card(&Party::new(), &deal, CONVERSATION);

    for (id, card, code) in [("m1", passed_on, "record-refused"), ("m2", stranger, "not-a-party")] {
        assert!(deliver(&reader, id, &card, DealFixture::now()).await.refused);
        assert_eq!(card_row(&reader, id).await.reason.as_deref(), Some(code));
    }
    assert_eq!(rows_in(&reader, SHOWN_DEALS).await, 0);
}

/// Whether the card from `signer` that came from `author` was taken.
async fn taken(reader: &ContactFixture, id: &str, signer: &Party, author: &str) -> bool {
    let card = standing_card(signer, 3);
    let filed = reader.deliver(&message(id, author, &card), DealFixture::now()).await;
    if filed.refused {
        assert_eq!(card_row(reader, id).await.reason.as_deref(), Some("signer-not-sender"));
    }
    !filed.refused
}

/// A card that the other side sent in this chat, as this node filed it.
async fn hold_card(reader: &ContactFixture, card_type: &str, signer: &Party, verified: bool) {
    let like = standing_card(&Party::new(), 1);
    reader.deliver(&message("held", "address", &like), DealFixture::now()).await;
    let mut row = card_row(reader, "held").await;
    row.card_type = card_type.to_string();
    row.issuer = Some(signer.did.clone());
    row.verified = verified;
    put_row(&reader.fix.host, CARDS, "held", &row).await.unwrap();
}

#[tokio::test]
async fn a_card_of_a_contact_who_writes_from_elsewhere_is_refused() {
    let reader = contact_fixture();
    let (friend, stranger) = (Party::new(), Party::new());
    reader.add_contact(&friend);

    assert!(!taken(&reader, "m1", &friend, "address").await);
    assert!(taken(&reader, "m2", &friend, &address_of(&friend)).await);
    assert!(taken(&reader, "m3", &stranger, "address").await);
    assert_eq!(rows_in(&reader, STANDING_CARDS).await, 2);
}

#[tokio::test]
async fn a_card_from_the_address_of_a_contact_with_another_signer_is_refused() {
    let reader = contact_fixture();
    let friend = Party::new();
    reader.add_contact(&friend);

    assert!(!taken(&reader, "m1", &Party::new(), &address_of(&friend)).await);
    assert_eq!(rows_in(&reader, STANDING_CARDS).await, 0);
}

#[tokio::test]
async fn a_card_that_another_signer_than_the_enquiry_or_quote_made_is_refused() {
    for card_type in ["enquiry", "quote"] {
        let reader = contact_fixture();
        let partner = Party::new();
        hold_card(&reader, card_type, &partner, true).await;

        assert!(!taken(&reader, "m1", &Party::new(), "address").await, "{card_type}");
        assert!(taken(&reader, "m2", &partner, "address").await, "{card_type}");
    }
}

#[tokio::test]
async fn a_card_that_was_not_checked_does_not_say_who_the_partner_is() {
    let reader = contact_fixture();
    hold_card(&reader, "quote", &Party::new(), false).await;

    assert!(taken(&reader, "m1", &Party::new(), "address").await);
}

#[tokio::test]
async fn of_two_cards_about_one_deal_the_one_signed_later_stays() {
    let reader = contact_fixture();
    let subject = Party::new();
    let deal = deal_of(&subject, 1);
    let older = shown_card(&subject, &deal, CONVERSATION);
    let later = subject.clone().signing_at(subject.signed_at() + 30);
    let newer = shown_card(&later, &deal, CONVERSATION);
    let now = DealFixture::now() + 60;

    deliver(&reader, "m1", &newer, now).await;
    let kept = deal_row(&reader, &subject, &deal.agreement).await.unwrap();
    deliver(&reader, "m2", &older, now + 1).await;
    let after = deal_row(&reader, &subject, &deal.agreement).await.unwrap();
    deliver(&reader, "m3", &newer, now + 2).await;

    assert_eq!(after.record_id, kept.record_id);
    assert!(card_row(&reader, "m3").await.repeat);
    let last = deal_row(&reader, &subject, &deal.agreement).await.unwrap();
    assert_eq!(last.arrived_at_secs, kept.arrived_at_secs);
}

#[tokio::test]
async fn a_stop_between_the_two_rows_is_repaired_by_the_next_sync() {
    let reader = contact_fixture();
    let subject = Party::new();
    let deal = deal_of(&subject, 1);
    let card = shown_card(&subject, &deal, CONVERSATION);
    deliver(&reader, "m1", &card, DealFixture::now()).await;
    let kept = deal_row(&reader, &subject, &deal.agreement).await.unwrap();
    app::delete_row(&reader.fix.host, CARDS, "m1").await.unwrap();

    deliver(&reader, "m1", &card, DealFixture::now() + 5).await;

    assert!(card_row(&reader, "m1").await.verified);
    let after = deal_row(&reader, &subject, &deal.agreement).await.unwrap();
    assert_eq!(after.arrived_at_secs, kept.arrived_at_secs);
}

#[tokio::test]
async fn the_newest_standing_card_of_a_person_wins_also_when_it_arrives_first() {
    let reader = contact_fixture();
    let subject = Party::new();
    let older = standing_card(&subject, 3);
    let newer = standing_card(&subject.clone().signing_at(subject.signed_at() + 30), 7);
    let now = DealFixture::now() + 60;

    deliver(&reader, "m1", &newer, now).await;
    deliver(&reader, "m2", &older, now + 1).await;

    let row: StandingRow =
        get_row(&reader.fix.host, STANDING_CARDS, &subject.did).await.unwrap().unwrap();
    assert_eq!(row.agreements, 7);
    assert_eq!(card_row(&reader, "m2").await.data, Some(json!({ "kind": "standing-card" })));
}

#[tokio::test]
async fn one_person_keeps_at_most_fifty_deals() {
    let reader = contact_fixture();
    let subject = Party::new();
    let now = DealFixture::now();
    let mut agreements = Vec::new();
    for sequence in 0..=MAX_DEALS_PER_SIGNER as u32 {
        let deal = deal_of(&subject, sequence + 1);
        let card = shown_card(&subject, &deal, CONVERSATION);
        deliver(&reader, &format!("m{sequence}"), &card, now + u64::from(sequence)).await;
        agreements.push(deal.agreement);
    }

    assert_eq!(rows_in(&reader, SHOWN_DEALS).await, MAX_DEALS_PER_SIGNER);
    assert!(deal_row(&reader, &subject, &agreements[0]).await.is_none());
    assert!(deal_row(&reader, &subject, &agreements[1]).await.is_some());
}

/// A row of a deal that `signer` showed, built from a kept one.
async fn hold_deal_row(reader: &ContactFixture, like: &ShownDealRow, signer: &str, number: u64) {
    let row = ShownDealRow {
        signer_did: signer.to_string(),
        agreement: format!("rec_{number}"),
        arrived_at_secs: number,
        ..like.clone()
    };
    let id = deal_row_id(&row.signer_did, &row.agreement);
    put_row(&reader.fix.host, SHOWN_DEALS, &id, &row).await.unwrap();
}

#[tokio::test]
async fn a_full_store_still_takes_the_deal_of_a_new_person() {
    let reader = contact_fixture();
    let subject = Party::new();
    let deal = deal_of(&subject, 1);
    let card = shown_card(&subject, &deal, CONVERSATION);
    deliver(&reader, "m0", &card, DealFixture::now()).await;
    let like = deal_row(&reader, &subject, &deal.agreement).await.unwrap();
    app::delete_row(&reader.fix.host, SHOWN_DEALS, &deal_row_id(&subject.did, &deal.agreement))
        .await
        .unwrap();
    // 40 people with 50 deals each, and the first of them holds the oldest.
    for number in 0..MAX_SHOWN_DEALS {
        hold_deal_row(&reader, &like, &format!("did:key:z{:02}", number / 50), number).await;
    }

    let newcomer = Party::new();
    let other = deal_of(&newcomer, 2);
    let card = shown_card(&newcomer, &other, CONVERSATION);
    deliver(&reader, "m1", &card, DealFixture::now()).await;

    assert_eq!(rows_in(&reader, SHOWN_DEALS).await as u64, MAX_SHOWN_DEALS);
    assert!(deal_row(&reader, &newcomer, &other.agreement).await.is_some());
    let gone: Option<ShownDealRow> =
        get_row(&reader.fix.host, SHOWN_DEALS, &deal_row_id("did:key:z00", "rec_0")).await.unwrap();
    assert!(gone.is_none(), "the oldest deal of the people who hold the most goes");
}

#[tokio::test]
async fn with_one_deal_each_the_oldest_deal_goes() {
    let reader = contact_fixture();
    let subject = Party::new();
    let deal = deal_of(&subject, 1);
    let card = shown_card(&subject, &deal, CONVERSATION);
    deliver(&reader, "m0", &card, DealFixture::now()).await;
    let like = deal_row(&reader, &subject, &deal.agreement).await.unwrap();
    for number in 1..MAX_SHOWN_DEALS {
        hold_deal_row(&reader, &like, &format!("did:key:y{number}"), number).await;
    }

    let newcomer = Party::new();
    let other = deal_of(&newcomer, 2);
    let card = shown_card(&newcomer, &other, CONVERSATION);
    deliver(&reader, "m1", &card, DealFixture::now() + 1).await;

    assert_eq!(rows_in(&reader, SHOWN_DEALS).await as u64, MAX_SHOWN_DEALS);
    assert!(deal_row(&reader, &newcomer, &other.agreement).await.is_some());
    let gone: Option<ShownDealRow> =
        get_row(&reader.fix.host, SHOWN_DEALS, &deal_row_id("did:key:y1", "rec_1")).await.unwrap();
    assert!(gone.is_none());
}

#[tokio::test]
async fn one_standing_card_too_many_removes_the_oldest() {
    let reader = contact_fixture();
    let first = Party::new();
    let like = StandingRow {
        signer_did: first.did.clone(),
        record_id: "rec_s".to_string(),
        signed_at_secs: 1,
        arrived_at_secs: 1,
        first_agreement_at_secs: 1,
        agreements: 1,
        distinct_counterparties: 1,
        outstanding: Vec::new(),
    };
    for number in 0..MAX_STANDING_CARDS {
        let row = StandingRow {
            signer_did: format!("did:key:s{number}"),
            arrived_at_secs: number + 1,
            ..like.clone()
        };
        put_row(&reader.fix.host, STANDING_CARDS, &row.signer_did, &row).await.unwrap();
    }

    let newcomer = Party::new();
    deliver(&reader, "m1", &standing_card(&newcomer, 2), DealFixture::now()).await;

    assert_eq!(rows_in(&reader, STANDING_CARDS).await as u64, MAX_STANDING_CARDS);
    let oldest: Option<StandingRow> =
        get_row(&reader.fix.host, STANDING_CARDS, "did:key:s0").await.unwrap();
    assert!(oldest.is_none());
    let newest: Option<Value> =
        get_row(&reader.fix.host, STANDING_CARDS, &newcomer.did).await.unwrap();
    assert!(newest.is_some());
}
