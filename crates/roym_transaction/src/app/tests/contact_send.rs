//! Choosing what to show for a question, and sending it card by card.

use serde_json::json;
use syneroym_roym_core::{
    deal::LocalText,
    lang::LangTag,
    method::{
        NoParams,
        exchange::{
            opinions::ReadOpinionStateOutput,
            reputation::{CheckState, ReadAttached},
        },
    },
    record::MAX_PAYLOAD_BYTES,
    reputation::{contact::QUESTION_LIFE_SECS, windows::OpinionState},
    testing::deal::{DealFixture, OpinionOptions, Party, signed_at},
    transaction::DealRole,
};

use crate::app::{
    OUTCOMES,
    contact_ops::{
        choose::{ContactQuestionsOutput, OfferedOpinion, contact_questions, decline_contact},
        store::{RECEIVED, ReceivedState, received_id},
    },
    get_row,
    outcome_ops::{
        WriteOpinionInput,
        state::{OutcomeKind, OutcomeRow, OutcomeState, row_id},
        write_opinion,
    },
    put_row,
    tests::{
        contact_fixture::{contact_fixture, payload_about, question_from},
        contact_send_fixture::{AnswerKind, Chat, Sender},
    },
};

const DEAL: AnswerKind = AnswerKind::Deal;
const OPINION: AnswerKind = AnswerKind::Opinion;

async fn state_of(sender: &Sender) -> ReceivedState {
    sender.question().await.state
}

async fn write_kept(sender: &Sender) {
    let input = WriteOpinionInput {
        agreement: sender.deal.agreement.clone(),
        rating: Some(2),
        text: LocalText::plain(LangTag::parse("en").unwrap(), "Good."),
        step: None,
    };
    write_opinion(&sender.node.fix.host, input).await.unwrap();
}

#[tokio::test]
async fn a_shown_deal_has_both_halves_and_nothing_of_the_quote() {
    let sender = Sender::new(false).await;
    let agreement = sender.deal.agreement.clone();

    let sent = sender.answer(DEAL, &agreement, 1).await;

    assert_eq!(sent, Ok((1, 1, true)));
    let payload = sender.payloads().remove(0);
    let records = payload["presentation"]["records"].as_array().unwrap();
    assert_eq!(records.len(), 2);
    let disclosures = payload["presentation"]["disclosures"].as_array();
    assert!(disclosures.is_none_or(Vec::is_empty), "{payload}");
    assert!(!records.iter().any(|r| r.as_str().unwrap().contains("\"quote\"")));
    assert_eq!(state_of(&sender).await, ReceivedState::Answered);
}

#[tokio::test]
async fn a_repeat_of_a_sent_item_sends_no_second_card() {
    let sender = Sender::new(false).await;
    let agreement = sender.deal.agreement.clone();
    sender.answer(DEAL, &agreement, 1).await.unwrap();

    // Also after the question was answered and expired.
    let late = signed_at() + QUESTION_LIFE_SECS + 10;
    let again = sender.answer_at(DEAL, &agreement, 1, late).await;

    assert_eq!(again, Ok((1, 1, true)));
    assert_eq!(sender.payloads().len(), 1);
}

#[tokio::test]
async fn a_failed_send_keeps_the_part_and_the_second_press_sends_it() {
    let sender = Sender::new(false).await;
    write_kept(&sender).await;
    let agreement = sender.deal.agreement.clone();
    *sender.chat.lock().unwrap() = Chat::Breaks;

    assert_eq!(sender.answer(OPINION, &agreement, 2).await, Ok((1, 2, false)));
    let noted = sender.question().await;
    assert_eq!((noted.state, noted.of), (ReceivedState::Begun, Some(2)));
    assert!(!noted.items[0].sent);
    // A later refusal of the same card keeps the part: an earlier try may be
    // in the outbox.
    *sender.chat.lock().unwrap() = Chat::Refuses;
    assert_eq!(sender.answer(OPINION, &agreement, 2).await, Ok((1, 2, false)));
    assert_eq!(sender.question().await.items.len(), 1);
    // Another item takes the next part while the first waits.
    *sender.chat.lock().unwrap() = Chat::Delivers;
    assert_eq!(sender.answer(DEAL, &agreement, 2).await, Ok((2, 2, true)));
    assert_eq!(sender.answer(OPINION, &agreement, 2).await, Ok((1, 2, true)));
    assert_eq!(state_of(&sender).await, ReceivedState::Answered);
    assert_eq!(sender.payloads()[1]["part"], json!(1));
}

#[tokio::test]
async fn a_refused_first_card_frees_the_number_of_cards() {
    let sender = Sender::new(false).await;
    let agreement = sender.deal.agreement.clone();
    *sender.chat.lock().unwrap() = Chat::Refuses;

    assert_eq!(sender.answer(DEAL, &agreement, 3).await, Ok((1, 3, false)));

    let freed = sender.question().await;
    assert_eq!((freed.state, freed.of, freed.items.len()), (ReceivedState::Waiting, None, 0));
    *sender.chat.lock().unwrap() = Chat::Delivers;
    assert_eq!(sender.answer(DEAL, &agreement, 1).await, Ok((1, 1, true)));
}

#[tokio::test]
async fn the_number_of_cards_cannot_change_and_parts_run_out() {
    let sender = Sender::new(false).await;
    write_kept(&sender).await;
    let agreement = sender.deal.agreement.clone();
    for of in [0, 9] {
        let refused = sender.answer(DEAL, &agreement, of).await;
        assert_eq!(refused, Err("bad-count".to_string()), "{of}");
    }
    *sender.chat.lock().unwrap() = Chat::Breaks;
    sender.answer(DEAL, &agreement, 1).await.unwrap();

    assert_eq!(sender.answer(DEAL, &agreement, 2).await, Err("bad-count".to_string()));
    assert_eq!(sender.answer(OPINION, &agreement, 1).await, Err("bad-count".to_string()));
}

#[tokio::test]
async fn nothing_goes_after_the_expiry_or_after_send_nothing_more() {
    let sender = Sender::new(false).await;
    write_kept(&sender).await;
    let agreement = sender.deal.agreement.clone();
    let late = signed_at() + QUESTION_LIFE_SECS + 10;
    let expired = sender.answer_at(DEAL, &agreement, 1, late).await;
    assert_eq!(expired, Err("question-expired".to_string()));

    sender.answer(DEAL, &agreement, 2).await.unwrap();
    decline_contact(&sender.node.fix.host, sender.key()).await.unwrap();

    let closed = sender.answer(OPINION, &agreement, 2).await;
    assert_eq!(closed, Err("question-closed".to_string()));
    assert_eq!(state_of(&sender).await, ReceivedState::Declined);
}

#[tokio::test]
async fn only_a_formed_deal_with_the_person_and_its_opinion_can_go() {
    let sender = Sender::new(false).await;
    let other = sender.answer(DEAL, "rec_other", 1).await;
    assert_eq!(other, Err("item-not-allowed".to_string()));
    let none = sender.answer(OPINION, &sender.deal.agreement, 1).await;
    assert_eq!(none, Err("item-not-allowed".to_string()));
    assert_eq!(sender.question().await.of, None);
}

#[tokio::test]
async fn a_kept_opinion_is_signed_again_after_a_restore() {
    let sender = Sender::new(false).await;
    write_kept(&sender).await;
    let agreement = sender.deal.agreement.clone();
    let id = row_id(&agreement, OutcomeKind::Opinion);
    let host = &sender.node.fix.host;
    let mut row: OutcomeRow = get_row(host, OUTCOMES, &id).await.unwrap().unwrap();
    row.envelope = None;
    put_row(host, OUTCOMES, &id, &row).await.unwrap();

    assert_eq!(sender.answer(OPINION, &agreement, 1).await, Ok((1, 1, true)));

    let restored: OutcomeRow = get_row(host, OUTCOMES, &id).await.unwrap().unwrap();
    assert!(restored.envelope.is_some());
    assert!(sender.payloads()[0]["opinion"].as_str().is_some());
}

#[tokio::test]
async fn an_opinion_of_the_exchange_is_offered_and_goes_when_published() {
    let sender = Sender::new(true).await;
    let agreement = sender.deal.agreement.clone();
    // A change that the exchange refused, and a row that a restore stopped,
    // still show the version before it.
    sender.hold_opinion(OutcomeState::Stopped).await;
    let offered = sender.question().await.deals.remove(0).opinion;
    assert!(matches!(offered, Some(OfferedOpinion::AtExchange { .. })), "{offered:?}");

    let silent = sender.answer(OPINION, &agreement, 1).await;
    assert_eq!(silent, Err("home-exchange-silent".to_string()));
    for state in [OpinionState::Sealed, OpinionState::Revealed] {
        sender.exchange_says(state);
        let refused = sender.answer(OPINION, &agreement, 1).await;
        assert_eq!(refused, Err("opinion-not-published".to_string()), "{state:?}");
    }
    assert_eq!(sender.question().await.of, None, "a failure notes nothing");

    sender.exchange_says(OpinionState::Published);
    assert_eq!(sender.answer(OPINION, &agreement, 1).await, Ok((1, 1, true)));
}

#[tokio::test]
async fn an_opinion_that_cannot_go_does_not_stop_the_deal() {
    let sender = Sender::new(true).await;
    sender.hold_opinion(OutcomeState::Accepted).await;
    let agreement = sender.deal.agreement.clone();
    sender.exchange_says(OpinionState::Published);
    *sender.chat.lock().unwrap() = Chat::Breaks;
    sender.answer(OPINION, &agreement, 2).await.unwrap();
    // The exchange no longer shows it.
    sender.exchange_says(OpinionState::Sealed);
    *sender.chat.lock().unwrap() = Chat::Delivers;
    assert!(sender.answer(OPINION, &agreement, 2).await.is_err());

    assert_eq!(sender.answer(DEAL, &agreement, 2).await, Ok((2, 2, true)));
}

#[tokio::test]
async fn an_opinion_that_was_taken_back_or_removed_does_not_go() {
    let taken_back: fn(&mut ReadOpinionStateOutput) = |read| {
        let mine = read.mine.as_mut().unwrap();
        mine.withdrawal = Some(ReadAttached {
            record_id: "rec_w".to_string(),
            received_at_secs: 1,
            for_record_id: mine.record_id.clone(),
            removed_at_secs: None,
            state: CheckState::Checked,
            code: None,
            content: None,
        });
    };
    let removed: fn(&mut ReadOpinionStateOutput) =
        |read| read.mine.as_mut().unwrap().removed_at_secs = Some(1);
    for (name, change) in [("taken back", taken_back), ("removed", removed)] {
        let sender = Sender::new(true).await;
        sender.hold_opinion(OutcomeState::Accepted).await;
        let agreement = sender.deal.agreement.clone();
        sender.exchange_says(OpinionState::Published);
        // The fake still gives the signed text, so only the node can refuse.
        sender.exchange_changes(change);

        let refused = sender.answer(OPINION, &agreement, 1).await;

        assert_eq!(refused, Err("opinion-withdrawn".to_string()), "{name}");
        assert!(sender.payloads().is_empty(), "{name}");
        assert_eq!(sender.question().await.of, None, "{name}");
    }
}

#[tokio::test]
async fn a_deal_whose_withdrawal_was_accepted_offers_no_opinion() {
    let sender = Sender::new(true).await;
    sender.hold_opinion(OutcomeState::Accepted).await;
    sender.hold_outcome(OutcomeKind::OpinionWithdrawal, OutcomeState::Accepted).await;
    sender.exchange_says(OpinionState::Published);
    let agreement = sender.deal.agreement.clone();

    let offered = sender.question().await.deals.remove(0).opinion;

    assert!(offered.is_none(), "{offered:?}");
    let refused = sender.answer(OPINION, &agreement, 1).await;
    assert_eq!(refused, Err("item-not-allowed".to_string()));
    assert!(sender.payloads().is_empty());
}

#[tokio::test]
async fn the_opinion_of_the_other_party_is_never_sent() {
    let sender = Sender::new(true).await;
    let agreement = sender.deal.agreement.clone();
    let theirs = sender.deal.opinion(DealRole::Counterparty, OpinionOptions::default());
    sender.exchange_says(OpinionState::Published);
    sender.exchange_changes(|read| read.theirs = read.mine.take());

    // The owner wrote nothing.
    assert!(sender.question().await.deals[0].opinion.is_none());
    let none = sender.answer(OPINION, &agreement, 1).await;
    assert_eq!(none, Err("item-not-allowed".to_string()));

    // The owner's own try did not reach the exchange. A text with no checked
    // opinion of the owner does not go, whatever the exchange sends.
    sender.hold_opinion(OutcomeState::Stopped).await;
    sender.exchange_changes(|read| read.mine_signed_text = Some(theirs));
    let other = sender.answer(OPINION, &agreement, 1).await;
    assert_eq!(other, Err("opinion-not-published".to_string()));
    assert!(sender.payloads().is_empty());
}

#[tokio::test]
async fn an_answer_that_is_too_large_is_refused_and_notes_nothing() {
    let sender = Sender::new(true).await;
    sender.hold_opinion(OutcomeState::Accepted).await;
    let agreement = sender.deal.agreement.clone();
    sender.exchange_says(OpinionState::Published);
    sender.exchange_changes(|read| read.mine_signed_text = Some("x".repeat(MAX_PAYLOAD_BYTES)));

    let refused = sender.answer(OPINION, &agreement, 1).await;

    assert_eq!(refused, Err("answer-too-large".to_string()));
    assert!(sender.payloads().is_empty());
    assert_eq!(sender.question().await.of, None);
}

#[tokio::test]
async fn a_deal_that_forms_after_the_question_is_found_when_the_list_is_read() {
    let node = contact_fixture();
    let (asker, subject) = (Party::new(), Party::new());
    node.add_contact(&asker);
    let payload = payload_about(&subject.did, 1);
    node.deliver(&question_from(&asker, "m1", &payload), DealFixture::now()).await;
    let read = || contact_questions(&node.fix.host, NoParams {});
    let count = |out: ContactQuestionsOutput| out.questions.len();
    assert_eq!(count(read().await.unwrap()), 0);

    node.deal_with("d1", &subject.did, true).await;

    let found = read().await.unwrap().questions.remove(0);
    assert_eq!(found.state, ReceivedState::Waiting);
    assert_eq!(found.subject_did, subject.did);
    let row = node.received(&asker, &payload.question_id).await.unwrap();
    assert_eq!(row.state, ReceivedState::Waiting);
    assert_eq!(found.sent, 0);
}

#[tokio::test]
async fn a_row_with_a_bad_salt_does_not_hide_the_other_questions() {
    let sender = Sender::new(false).await;
    let host = &sender.node.fix.host;
    let mut bad = sender.node.received(&sender.asker, &sender.question_id).await.unwrap();
    bad.question_id = "f".repeat(32);
    bad.state = ReceivedState::NoMatch;
    bad.subject_did = None;
    bad.salt = "z".repeat(32);
    let id = received_id(&bad.asker_did, &bad.question_id);
    put_row(host, RECEIVED, &id, &bad).await.unwrap();

    let listed = contact_questions(host, NoParams {}).await.expect("the list").questions;

    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].question_id, sender.question_id);
}
