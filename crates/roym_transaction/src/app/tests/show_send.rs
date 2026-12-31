//! What a person can show, and what goes on the wire when they do.

use serde::de::DeserializeOwned;
use syneroym_roym_core::{
    record::{Envelope, RECORD_SHOWN_DEAL, RECORD_STANDING_CARD},
    reputation::show::{ShownDealPayload, StandingCardPayload},
    testing::deal::{DealFixture, Party},
    transaction::DealRole,
};

use super::{
    contact_send_fixture::Chat,
    show_fixture::{Shower, owes},
};
use crate::app::show_ops::send::ShowItem;

fn payload_of<T: DeserializeOwned>(shower: &Shower) -> (String, T) {
    let card = shower.card();
    let envelope = Envelope::from_json(&card.envelope).unwrap();
    (card.card_type, serde_json::from_value(envelope.payload).unwrap())
}

fn deal_item(deal: &DealFixture) -> ShowItem {
    ShowItem::Deal { agreement: deal.agreement.clone() }
}

#[tokio::test]
async fn a_standing_card_counts_the_formed_deals_on_both_sides() {
    let shower = Shower::new();
    let friend = Party::new();
    shower.deal_with(&friend, DealRole::QuoteAuthor, 1).await;
    shower.deal_with(&friend, DealRole::Counterparty, 2).await;
    shower.deal_with(&Party::new(), DealRole::QuoteAuthor, 3).await;
    half_signed(&shower, 4).await;

    let numbers = shower.numbers().await.unwrap();

    assert_eq!(numbers.agreements, 3);
    assert_eq!(numbers.distinct_counterparties, 2);
    assert_eq!(numbers.outstanding.len(), 1);
    assert!(numbers.first_agreement_at_secs > 0);
}

/// A deal that only one party signed.
async fn half_signed(shower: &Shower, sequence: u32) -> DealFixture {
    let deal = shower.deal_with(&Party::new(), DealRole::QuoteAuthor, sequence).await;
    shower.drop_other_half(&deal).await;
    deal
}

#[tokio::test]
async fn a_node_that_cannot_read_its_eeps_states_nothing() {
    let shower = Shower::new();
    shower.deal_with(&Party::new(), DealRole::QuoteAuthor, 1).await;
    *shower.owed.lock().unwrap() = None;

    assert_eq!(shower.numbers().await.unwrap_err(), "outstanding-unknown");
    assert_eq!(shower.show(ShowItem::StandingCard {}).await.unwrap_err(), "outstanding-unknown");
    assert!(shower.cards.lock().unwrap().is_empty());
}

#[tokio::test]
async fn sixteen_currencies_are_signed_and_seventeen_are_refused() {
    let shower = Shower::new();
    shower.deal_with(&Party::new(), DealRole::QuoteAuthor, 1).await;
    let currencies = |count: u8| {
        (0..count).map(|n| owes(&format!("AA{}", (b'A' + n) as char), 1)).collect::<Vec<_>>()
    };

    *shower.owed.lock().unwrap() = Some(currencies(16));
    assert!(shower.show(ShowItem::StandingCard {}).await.unwrap().sent);
    let (kind, payload): (_, StandingCardPayload) = payload_of(&shower);
    assert_eq!(kind, RECORD_STANDING_CARD);
    assert_eq!(payload.outstanding.len(), 16);
    assert!(payload.totals_are_well_formed());

    *shower.owed.lock().unwrap() = Some(currencies(17));
    assert_eq!(shower.numbers().await.unwrap_err(), "too-many-currencies");
    assert_eq!(shower.show(ShowItem::StandingCard {}).await.unwrap_err(), "too-many-currencies");
}

#[tokio::test]
async fn with_no_formed_deal_there_is_nothing_to_show() {
    let shower = Shower::new();
    half_signed(&shower, 1).await;

    assert_eq!(shower.numbers().await.unwrap_err(), "nothing-to-show");
    assert_eq!(shower.show(ShowItem::StandingCard {}).await.unwrap_err(), "nothing-to-show");
}

#[tokio::test]
async fn only_a_direct_chat_and_a_formed_deal_can_be_shown() {
    let shower = Shower::new();
    let deal = shower.deal_with(&Party::new(), DealRole::QuoteAuthor, 1).await;
    let unformed = half_signed(&shower, 2).await;

    let group = shower.show_in("conv_a_group", deal_item(&deal)).await;
    assert_eq!(group.unwrap_err(), "not-a-direct-chat");
    assert_eq!(shower.show(deal_item(&unformed)).await.unwrap_err(), "deal-not-formed");
    let unknown = ShowItem::Deal { agreement: "rec_nothing".to_string() };
    assert_eq!(shower.show(unknown).await.unwrap_err(), "deal-not-formed");
    assert!(shower.cards.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_shown_deal_has_both_halves_and_no_quote() {
    let shower = Shower::new();
    let deal = shower.deal_with(&Party::new(), DealRole::Counterparty, 1).await;

    let out = shower.show(deal_item(&deal)).await.unwrap();

    assert!(out.sent);
    assert!(out.record_id.starts_with("rec_"));
    let (kind, payload): (_, ShownDealPayload) = payload_of(&shower);
    assert_eq!(kind, RECORD_SHOWN_DEAL);
    assert_eq!(payload.presentation.records.len(), 2);
    assert!(payload.presentation.disclosures.is_empty());
    let records = payload.presentation.records.join("");
    assert!(!records.contains("\"quote_id\""), "{records}");
}

#[tokio::test]
async fn a_card_that_does_not_go_is_answered_as_not_sent() {
    let shower = Shower::new();
    let deal = shower.deal_with(&Party::new(), DealRole::QuoteAuthor, 1).await;

    for chat in [Chat::Breaks, Chat::Refuses] {
        *shower.chat.lock().unwrap() = chat;
        assert!(!shower.show(deal_item(&deal)).await.unwrap().sent, "{chat:?}");
    }
}

#[tokio::test]
async fn the_deals_of_the_form_come_newest_first_in_pages() {
    let shower = Shower::new();
    for sequence in 1..=3 {
        shower.deal_with(&Party::new(), DealRole::QuoteAuthor, sequence).await;
    }
    half_signed(&shower, 4).await;

    let first = shower.showable(Some(2), None).await;
    let rest = shower.showable(Some(2), Some(2)).await;

    assert_eq!((first.deals.len(), first.more), (2, true));
    assert_eq!((rest.deals.len(), rest.more), (1, false));
    let times: Vec<u64> = first.deals.iter().chain(&rest.deals).map(|d| d.formed_at_secs).collect();
    assert!(times.windows(2).all(|pair| pair[0] >= pair[1]), "{times:?}");
}

#[tokio::test]
async fn the_card_row_of_the_sender_keeps_what_was_shown() {
    let shower = Shower::new();
    let other = Party::new();
    let deal = shower.deal_with(&other, DealRole::QuoteAuthor, 1).await;
    shower.show(deal_item(&deal)).await.unwrap();
    shower.show(ShowItem::StandingCard {}).await.unwrap();

    let kept = shower.card_row("out_1").await.data.unwrap();
    assert_eq!(kept["agreement"], deal.agreement);
    assert_eq!(kept["other_did"], other.did);
    assert!(kept["formed_at_secs"].as_u64().is_some());
    let numbers = shower.card_row("out_2").await.data.unwrap();
    assert_eq!(numbers["agreements"], 1);
    assert_eq!(numbers["outstanding"][0]["currency"], "INR");
    assert!(numbers.get("conversation").is_none());
}
