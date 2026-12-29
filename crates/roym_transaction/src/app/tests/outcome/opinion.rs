//! What this node signs and keeps when its owner writes about the other party
//! of a deal.

use syneroym_roym_core::{
    deal::{CommitmentKind, ExtensionRef, LocalText, SettlementRole, transition::CommitmentState},
    lang::LangTag,
    method::exchange::reputation,
    record::Envelope,
    reputation::records::{
        OpinionPayload, ResponsePayload, Target, WithdrawalLabel, WithdrawalPayload,
    },
    testing::deal::record_id_of,
    transaction::DealRole,
};

use super::{DONE, Rig, code_of, half};
use crate::app::{
    OUTCOMES, STEPS, SendState, get_row,
    outcome_ops::{
        self, DeleteOpinionInput, OutcomeOutput, OutcomeStatusInput, WriteOpinionInput,
        state::{OutcomeKind, OutcomeRow, OutcomeState, row_id},
    },
    put_row,
    step_ops::{self, StepRow},
};

const OWED: [(DealRole, CommitmentKind); 1] = [(DealRole::QuoteAuthor, DONE)];

async fn rig() -> Rig {
    Rig::new(DealRole::Counterparty, &OWED).await
}

fn english(text: &str) -> LocalText {
    LocalText::plain(LangTag::parse("en").unwrap(), text)
}

fn input(rig: &Rig, rating: Option<u8>) -> WriteOpinionInput {
    WriteOpinionInput {
        agreement: rig.deal.agreement.clone(),
        rating,
        text: english("On time."),
        step: None,
    }
}

async fn write(rig: &Rig, input: WriteOpinionInput) -> Result<OutcomeOutput, String> {
    outcome_ops::write_opinion(&rig.fix.host, input).await.map_err(|r| code_of(&r))
}

async fn row(rig: &Rig, kind: OutcomeKind) -> Option<OutcomeRow> {
    let id = row_id(&rig.deal.agreement, kind);
    get_row(&rig.fix.host, OUTCOMES, &id).await.unwrap()
}

/// Lets the exchange accept what this node sent last.
async fn accept(rig: &Rig, record_id: &str) {
    rig.answer_about(record_id, |send| {
        send.state = reputation::SendState::Accepted;
    });
    let mut warnings = Vec::new();
    outcome_ops::state::sync(&rig.fix.host, &mut warnings).await;
    assert_eq!(warnings, Vec::<String>::new());
}

async fn delete(rig: &Rig) -> Result<(), String> {
    let input = DeleteOpinionInput { agreement: rig.deal.agreement.clone() };
    let deleted = outcome_ops::delete_opinion(&rig.fix.host, input).await;
    deleted.map(|_| ()).map_err(|r| code_of(&r))
}

#[tokio::test]
async fn an_opinion_shows_the_deal_and_its_words_are_kept() {
    let rig = rig().await;
    let snapshot = rig.snapshot().await;

    let out = write(&rig, input(&rig, Some(1))).await.unwrap();

    assert_eq!(out.state, OutcomeState::Waiting);
    let payload: OpinionPayload = rig.last_payload();
    assert_eq!(payload.subject_did, rig.other_did());
    assert_eq!(payload.home_exchange, Some(rig.deal.home_exchange.clone()));
    let shown: Vec<String> =
        payload.presentation.records[2..].iter().map(|r| record_id_of(r)).collect();
    assert_eq!(shown, [snapshot]);
    assert_eq!(shown_words(&rig).await, (Some(1), english("On time.")));
}

#[tokio::test]
async fn an_opinion_needs_no_progress_report() {
    let rig = rig().await;

    write(&rig, input(&rig, None)).await.unwrap();

    let payload: OpinionPayload = rig.last_payload();
    assert_eq!(payload.presentation.records.len(), 2);
}

#[tokio::test]
async fn a_second_version_waits_for_the_first_and_replaces_it() {
    let rig = rig().await;
    let first = write(&rig, input(&rig, Some(1))).await.unwrap();
    assert_eq!(write(&rig, input(&rig, Some(2))).await.unwrap_err(), "outcome-in-progress");
    accept(&rig, &first.record_id).await;

    write(&rig, input(&rig, Some(2))).await.unwrap();

    let supersedes = Envelope::from_json(&rig.last_sent()).unwrap().supersedes;
    assert_eq!(supersedes, Some(first.record_id));
}

#[tokio::test]
async fn a_refused_correction_leaves_the_words_that_the_exchange_holds() {
    let rig = rig().await;
    let first = write(&rig, input(&rig, Some(2))).await.unwrap();
    accept(&rig, &first.record_id).await;
    let revenge = WriteOpinionInput { text: english("Revenge."), ..input(&rig, Some(0)) };
    let second = write(&rig, revenge).await.unwrap();
    assert_eq!(shown_words(&rig).await, (Some(2), english("On time.")), "while it waits");
    rig.answer_about(&second.record_id, |send| {
        send.state = reputation::SendState::Stopped;
        send.code = Some("rating-lowered".to_string());
    });
    let mut warnings = Vec::new();

    outcome_ops::state::sync(&rig.fix.host, &mut warnings).await;

    assert_eq!(shown_words(&rig).await, (Some(2), english("On time.")));
    let held = row(&rig, OutcomeKind::Opinion).await.unwrap();
    assert_eq!(held.latest_record_id, Some(first.record_id));
    assert_eq!(held.new_words.expect("the refused words").rating, Some(0));
}

/// The words that the status of the deal shows.
async fn shown_words(rig: &Rig) -> (Option<u8>, LocalText) {
    let input = OutcomeStatusInput { agreement: rig.deal.agreement.clone() };
    let status = outcome_ops::outcome(&rig.fix.host, input).await.unwrap();
    let words = status.opinion.words.expect("words");
    (words.rating, words.text)
}

#[tokio::test]
async fn a_rating_outside_the_three_is_refused_before_it_is_signed() {
    let rig = rig().await;
    assert!(write(&rig, input(&rig, Some(3))).await.is_err());
    let long = WriteOpinionInput { text: english(&"a".repeat(2_001)), ..input(&rig, None) };
    assert!(write(&rig, long).await.is_err());
    assert!(rig.sent.lock().unwrap().is_empty());
}

#[tokio::test]
async fn one_work_step_of_the_deal_can_go_with_an_opinion() {
    let rig = Rig::with(DealRole::Counterparty, &OWED, true, |terms| {
        terms.commitments[0].extension =
            Some(ExtensionRef { id: "future".to_string(), version: 1 });
    })
    .await;
    let envelope = rig.deal.step(0);
    let id = record_id_of(&envelope);
    let step = StepRow {
        agreement: rig.deal.agreement.clone(),
        commitment_id: rig.deal.commitment_id(0),
        conversation: "conv_1".to_string(),
        step_type: "scheduling/started".to_string(),
        role: SettlementRole::Giver,
        half: half(&envelope),
        state: SendState::Delivered,
    };
    let key = step_ops::step_id(
        &rig.deal.agreement,
        &step.commitment_id,
        &step.step_type,
        SettlementRole::Giver,
    );
    put_row(&rig.fix.host, STEPS, &key, &step).await.unwrap();

    let unknown = WriteOpinionInput { step: Some("rec_none".to_string()), ..input(&rig, None) };
    assert_eq!(write(&rig, unknown).await.unwrap_err(), "no-such-record");
    write(&rig, WriteOpinionInput { step: Some(id), ..input(&rig, None) }).await.unwrap();

    let payload: OpinionPayload = rig.last_payload();
    assert_eq!(payload.step, Some(envelope));
}

#[tokio::test]
async fn a_deal_with_no_exchange_keeps_the_opinion_until_it_is_deleted() {
    let rig = Rig::at(DealRole::Counterparty, &OWED, false).await;

    let first = write(&rig, input(&rig, Some(0))).await.unwrap();
    assert_eq!(first.state, OutcomeState::Kept);
    let second = write(&rig, input(&rig, Some(2))).await.unwrap();

    let held = row(&rig, OutcomeKind::Opinion).await.unwrap();
    assert_eq!((held.home_exchange, held.record_id), (None, second.record_id));
    let envelope = held.envelope.expect("the signed text stays on the node");
    assert_eq!(Envelope::from_json(&envelope).unwrap().supersedes, Some(first.record_id));
    assert!(rig.sent.lock().unwrap().is_empty());
    delete(&rig).await.unwrap();
    assert_eq!(row(&rig, OutcomeKind::Opinion).await, None);
}

#[tokio::test]
async fn only_a_kept_opinion_can_be_deleted() {
    let rig = rig().await;
    assert_eq!(delete(&rig).await.unwrap_err(), "record-not-allowed");
    write(&rig, input(&rig, None)).await.unwrap();

    assert_eq!(delete(&rig).await.unwrap_err(), "record-not-allowed");

    assert!(row(&rig, OutcomeKind::Opinion).await.is_some());
}

#[tokio::test]
async fn an_answer_to_an_opinion_holds_text_only() {
    let rig = rig().await;
    rig.claim(0).await;
    let base = rig.response_input();
    let base = outcome_ops::RespondInput { target: Target::Opinion, ..base };

    let with_records =
        outcome_ops::RespondInput { records: Some(vec!["rec".to_string()]), ..base.clone() };
    assert_eq!(rig.respond(with_records).await.unwrap_err(), "record-not-allowed");
    let mine = outcome_ops::RespondInput { author_did: rig.fix.master_did.clone(), ..base.clone() };
    assert_eq!(rig.respond(mine).await.unwrap_err(), "not-a-party");
    rig.respond(base).await.unwrap();

    let payload: ResponsePayload = rig.last_payload();
    assert_eq!(payload.target, Target::Opinion);
    assert!(payload.records.is_empty() && payload.eep_records.is_empty());
    assert!(row(&rig, OutcomeKind::OpinionResponse).await.is_some());
}

#[tokio::test]
async fn a_withdrawal_of_an_opinion_waits_for_the_opinion() {
    let rig = rig().await;
    let opinion = write(&rig, input(&rig, None)).await.unwrap();
    assert_eq!(rig.withdraw(Target::Opinion).await.unwrap_err(), "outcome-in-progress");
    accept(&rig, &opinion.record_id).await;

    rig.withdraw(Target::Opinion).await.unwrap();

    let payload: WithdrawalPayload = rig.last_payload();
    assert_eq!((payload.target, payload.label), (Target::Opinion, WithdrawalLabel::Forgiven));
    assert!(row(&rig, OutcomeKind::OpinionWithdrawal).await.is_some());
}

#[tokio::test]
async fn a_work_report_that_is_not_final_still_goes_with_the_opinion() {
    let rig = rig().await;
    rig.snapshot_of(&[CommitmentState::Claimed]).await;

    write(&rig, input(&rig, None)).await.unwrap();

    let payload: OpinionPayload = rig.last_payload();
    assert_eq!(payload.presentation.records.len(), 3);
}
