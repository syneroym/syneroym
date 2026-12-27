//! A presentation that carries commitment failures and steps.

use syneroym_roym_core::{
    commitment_failure::{COMMITMENT_FAILURE_VERSION, CommitmentFailurePayload, FailureReason},
    record::{Envelope, RECORD_COMMITMENT_FAILURE, RecordDraft},
    transaction::DealRole,
};

use super::step::{StepDeal, slot_deal, started, step_row};
use crate::app::{
    LEDGER, STEPS, SendState,
    ledger::{FailureRow, LedgerKind, failure_id},
    present_ops::{self, PresentInclude, PresentInput},
    put_row, step_ops,
};

/// The failure of `c1`, signed by the node, which gives the slot.
fn failure_envelope(deal: &StepDeal) -> (String, String) {
    let payload = CommitmentFailurePayload {
        agreement: deal.agreement.clone(),
        conversation: "conv_1".to_string(),
        commitment_id: "c1".to_string(),
        reason: FailureReason::ReservationLost,
    };
    let draft = RecordDraft {
        version: COMMITMENT_FAILURE_VERSION,
        record_type: RECORD_COMMITMENT_FAILURE.to_string(),
        subject: deal.agreement.clone(),
        payload: serde_json::to_value(&payload).unwrap(),
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut env, bytes) =
        Envelope::unsigned(draft, deal.fix.master_did.clone(), None, deal.agreed_at + 40).unwrap();
    env.attach_signature(z32::encode(&deal.fix.master.sign(&bytes).to_bytes())).unwrap();
    (env.record_id().unwrap(), env.to_json().unwrap())
}

/// A formed deal with one sent step and the failure of `c1`.
async fn deal_with_a_step_and_a_failure() -> (StepDeal, String, String) {
    let deal = slot_deal(DealRole::QuoteAuthor).await;
    let step = step_ops::add_at(&deal.fix.host, started(&deal.agreement), deal.agreed_at + 10)
        .await
        .expect("step");
    let (failure_record_id, envelope) = failure_envelope(&deal);
    let row = FailureRow {
        kind: LedgerKind::Failure,
        agreement: deal.agreement.clone(),
        commitment_id: "c1".to_string(),
        conversation: "conv_1".to_string(),
        record_id: failure_record_id.clone(),
        envelope,
        created_at_secs: deal.agreed_at + 40,
        message_id: None,
    };
    put_row(&deal.fix.host, LEDGER, &failure_id(&deal.agreement, "c1"), &row).await.unwrap();
    (deal, step.record_id, failure_record_id)
}

fn input(deal: &StepDeal, later: bool, show: Vec<String>) -> PresentInput {
    let include = PresentInclude { failures: later, steps: later, ..PresentInclude::default() };
    PresentInput { record_id: deal.agreement.clone(), include, show }
}

#[tokio::test]
async fn the_stored_failure_and_steps_are_shown_and_verify() {
    let (deal, step_record_id, failure_record_id) = deal_with_a_step_and_a_failure().await;
    let unsent = step_row(&deal, "rec_never_sent", SendState::NotSent);
    put_row(&deal.fix.host, STEPS, "unsent", &unsent).await.unwrap();

    let presentation =
        present_ops::present(&deal.fix.host, input(&deal, true, vec![])).await.expect("present");
    let view = present_ops::verify_presentation(&deal.fix.host, presentation)
        .await
        .expect("verify presentation");

    assert_eq!(view.failures.len(), 1);
    assert_eq!(view.failures[0].record_id, failure_record_id);
    assert_eq!(view.steps.len(), 1);
    assert_eq!(view.steps[0].record_id, step_record_id);
}

#[tokio::test]
async fn failures_and_steps_are_left_out_unless_asked_for() {
    let (deal, _, _) = deal_with_a_step_and_a_failure().await;

    let presentation =
        present_ops::present(&deal.fix.host, input(&deal, false, vec![])).await.expect("present");
    let view = present_ops::verify_presentation(&deal.fix.host, presentation)
        .await
        .expect("verify presentation");

    assert!(view.failures.is_empty());
    assert!(view.steps.is_empty());
}

#[tokio::test]
async fn the_data_of_a_step_cannot_be_shown() {
    let (deal, step_record_id, _) = deal_with_a_step_and_a_failure().await;
    let path = format!("{step_record_id}.data");

    let refused = present_ops::present(&deal.fix.host, input(&deal, true, vec![path.clone()]))
        .await
        .expect_err("step data stays hidden");

    assert_eq!(refused.error.expect("error").data.expect("data")["field"], path);
}

#[tokio::test]
async fn more_steps_than_a_presentation_holds_give_record_count() {
    let deal = slot_deal(DealRole::QuoteAuthor).await;
    // With the quote and both halves this makes 65 records.
    for n in 0..62 {
        let row = step_row(&deal, &format!("rec_step_{n}"), SendState::Delivered);
        put_row(&deal.fix.host, STEPS, &format!("step_{n}"), &row).await.unwrap();
    }

    let refused = present_ops::present(&deal.fix.host, input(&deal, true, vec![]))
        .await
        .expect_err("too many records");

    assert_eq!(refused.error.expect("error").message, "record-count");
}
