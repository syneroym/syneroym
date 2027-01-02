use serde_json::json;

use crate::{
    deal::{
        Commitment, CommitmentKind, DealRole, DealTerms, LocalText, ResourceKind,
        transition::{
            CommitmentEvent, CommitmentState, RESOLUTION_WINDOW_SECS, Step, TRACK_WINDOW_SECS,
            commitment_track_end, step,
        },
    },
    lang::LangTag,
    progress::{AgreementEvent, AgreementState, FormedAs, open},
    transaction::TimeWindow,
};

fn lang() -> LangTag {
    LangTag::parse("en").expect("valid tag")
}

fn return_commitment(id: &str, giver: DealRole) -> Commitment {
    Commitment {
        commitment_id: id.to_string(),
        giver,
        resource_kind: ResourceKind::Eep,
        kind: CommitmentKind::EepReturn,
        extension: None,
        after: Vec::new(),
        description: LocalText::plain(lang(), "Return EEP"),
        declared_value_minor: 100,
        details: None,
        window: None,
        location: None,
        payee: None,
        payment_methods: None,
        tax_minor: None,
        fees_minor: None,
        eep: Some(json!({
            "eep_id": "eep_1",
            "version": 1,
            "eep_record": "rec_1",
            "face_value_minor": 100,
        })),
    }
}

fn fulfilment_commitment(id: &str, giver: DealRole, window: Option<TimeWindow>) -> Commitment {
    Commitment {
        commitment_id: id.to_string(),
        giver,
        resource_kind: ResourceKind::GoodsOrService,
        kind: CommitmentKind::Fulfilment,
        extension: None,
        after: Vec::new(),
        description: LocalText::plain(lang(), "Lesson"),
        declared_value_minor: 100,
        details: None,
        window,
        location: None,
        payee: None,
        payment_methods: None,
        tax_minor: None,
        fees_minor: None,
        eep: None,
    }
}

fn deal(commitments: Vec<Commitment>) -> DealTerms {
    DealTerms {
        currency: "INR".to_string(),
        quote_expires_at_secs: 2_000_000,
        home_exchange: None,
        category: None,
        commitments,
        intent_id: None,
        scope: LocalText::plain(lang(), "Scope"),
        cancellation_terms: LocalText::plain(lang(), "Cancel"),
        refund_terms: LocalText::plain(lang(), "Refund"),
        dispute_path: LocalText::plain(lang(), "Dispute"),
    }
}

#[test]
fn eep_return_waits_for_the_issuers_other_commitments_then_resolution_window() {
    let agreed_at = 1_000_000;
    let late_end = 1_500_000;
    let terms = deal(vec![
        return_commitment("c1", DealRole::Counterparty),
        fulfilment_commitment(
            "c2",
            DealRole::QuoteAuthor,
            Some(TimeWindow { earliest_secs: 1_200_000, latest_secs: late_end }),
        ),
        // The holder's own fulfilment does not extend the issuer's resolution wait.
        fulfilment_commitment(
            "c3",
            DealRole::Counterparty,
            Some(TimeWindow { earliest_secs: 1_800_000, latest_secs: 2_000_000 }),
        ),
    ]);

    assert_eq!(
        commitment_track_end(&terms, &terms.commitments[0], agreed_at),
        late_end + TRACK_WINDOW_SECS + RESOLUTION_WINDOW_SECS
    );
    assert_eq!(
        commitment_track_end(&terms, &terms.commitments[1], agreed_at),
        late_end + TRACK_WINDOW_SECS
    );
}

#[test]
fn eep_return_with_no_other_issuer_commitments_uses_agreed_plus_track_and_resolution() {
    let agreed_at = 1_000_000;
    let one_way = deal(vec![return_commitment("c1", DealRole::QuoteAuthor)]);
    assert_eq!(
        commitment_track_end(&one_way, &one_way.commitments[0], agreed_at),
        agreed_at + TRACK_WINDOW_SECS + RESOLUTION_WINDOW_SECS
    );
}

#[test]
fn two_returns_in_a_set_off_do_not_wait_on_each_other() {
    let agreed_at = 1_000_000;
    let set_off = deal(vec![
        return_commitment("c1", DealRole::QuoteAuthor),
        return_commitment("c2", DealRole::Counterparty),
    ]);
    let expected = agreed_at + TRACK_WINDOW_SECS + RESOLUTION_WINDOW_SECS;
    assert_eq!(commitment_track_end(&set_off, &set_off.commitments[0], agreed_at), expected);
    assert_eq!(commitment_track_end(&set_off, &set_off.commitments[1], agreed_at), expected);
}

fn transfer_commitment(id: &str, giver: DealRole, after: Vec<String>) -> Commitment {
    Commitment {
        commitment_id: id.to_string(),
        giver,
        resource_kind: ResourceKind::Eep,
        kind: CommitmentKind::EepTransfer,
        extension: None,
        after,
        description: LocalText::plain(lang(), "Transfer EEP"),
        declared_value_minor: 100,
        details: None,
        window: None,
        location: None,
        payee: None,
        payment_methods: None,
        tax_minor: None,
        fees_minor: None,
        eep: Some(json!({
            "eep_id": "eep_1",
            "version": 1,
            "eep_record": "rec_1",
            "issuer_did": "did:key:zIssuer",
            "face_value_minor": 100,
            "version_envelope": "{}",
            "refusals": [],
        })),
    }
}

fn payment_commitment(id: &str, giver: DealRole, after: Vec<String>) -> Commitment {
    Commitment {
        commitment_id: id.to_string(),
        giver,
        resource_kind: ResourceKind::Currency,
        kind: CommitmentKind::Currency,
        extension: None,
        after,
        description: LocalText::plain(lang(), "Payment"),
        declared_value_minor: 100,
        details: None,
        window: None,
        location: None,
        payee: Some("A".to_string()),
        payment_methods: None,
        tax_minor: None,
        fees_minor: None,
        eep: None,
    }
}

#[test]
fn transfer_and_after_chain_ends_follow_the_table() {
    let agreed = 1_000_000;
    let transfer = transfer_commitment("c1", DealRole::QuoteAuthor, vec![]);
    let lease = fulfilment_commitment("c2", DealRole::QuoteAuthor, None);
    let mut lesson = fulfilment_commitment("c3", DealRole::QuoteAuthor, None);
    lesson.after = vec!["c2".to_string()];
    let mut payment = payment_commitment("c4", DealRole::Counterparty, vec!["c1".to_string()]);
    payment.after = vec!["c1".to_string()];
    let terms = deal(vec![transfer, lease.clone(), lesson.clone(), payment.clone()]);

    let transfer_end = agreed + TRACK_WINDOW_SECS + RESOLUTION_WINDOW_SECS;
    assert_eq!(commitment_track_end(&terms, &terms.commitments[0], agreed), transfer_end);
    let payment_end = commitment_track_end(&terms, &terms.commitments[3], agreed);
    assert_eq!(payment_end, transfer_end + RESOLUTION_WINDOW_SECS);
    // The lesson names the payment, not the transfer, so it keeps its own end.
    assert_eq!(
        commitment_track_end(&terms, &terms.commitments[2], agreed),
        agreed + TRACK_WINDOW_SECS
    );
    // A commitment whose after chain reaches a transfer waits seven days past
    // the latest named end.
    let mut after_payment = lesson.clone();
    after_payment.after = vec!["c4".to_string()];
    let terms2 = deal(vec![
        transfer_commitment("c1", DealRole::QuoteAuthor, vec![]),
        lease.clone(),
        after_payment,
        payment.clone(),
    ]);
    assert_eq!(
        commitment_track_end(&terms2, &terms2.commitments[2], agreed),
        payment_end + RESOLUTION_WINDOW_SECS
    );
}

#[test]
fn a_transfer_that_waits_for_a_window_ends_after_it_with_37_days() {
    let agreed = 1_000_000;
    let mut waiting = fulfilment_commitment(
        "c1",
        DealRole::QuoteAuthor,
        Some(TimeWindow { earliest_secs: 1_100_000, latest_secs: 1_500_000 }),
    );
    waiting.kind = CommitmentKind::Fulfilment;
    let transfer = transfer_commitment("c2", DealRole::QuoteAuthor, vec!["c1".to_string()]);
    let terms = deal(vec![waiting, transfer]);
    let first_end = commitment_track_end(&terms, &terms.commitments[0], agreed);
    assert_eq!(
        commitment_track_end(&terms, &terms.commitments[1], agreed),
        first_end + TRACK_WINDOW_SECS + RESOLUTION_WINDOW_SECS
    );
}

#[test]
fn settle_waiting_cascades_a_chain_of_three() {
    let agreed = 1_000_000;
    let terms = deal(vec![
        transfer_commitment("c1", DealRole::QuoteAuthor, vec![]),
        payment_commitment("c2", DealRole::Counterparty, vec!["c1".to_string()]),
        {
            let mut lesson = fulfilment_commitment("c3", DealRole::QuoteAuthor, None);
            lesson.after = vec!["c2".to_string()];
            lesson
        },
    ]);
    let mut snap = open(
        "rec_agr".to_string(),
        "conv_1".to_string(),
        "did:key:cp".to_string(),
        "did:key:author".to_string(),
        &terms,
        FormedAs::Quote,
        None,
    );
    // Transfer refused, then settle_waiting cancels payment and lesson.
    let after = crate::progress::apply(
        &snap,
        &terms,
        agreed,
        &AgreementEvent::Refusal {
            commitment_id: "c1".to_string(),
            reason: "eep-claimed",
            record_id: "rec_ref".to_string(),
        },
    )
    .unwrap()
    .unwrap();
    assert_eq!(after.commitments[0].state, CommitmentState::Refused);
    assert_eq!(after.commitments[1].state, CommitmentState::Cancelled);
    assert_eq!(after.commitments[1].reason.as_deref(), Some("transfer-not-done"));
    assert_eq!(after.commitments[2].state, CommitmentState::Cancelled);
    assert_eq!(after.commitments[2].reason.as_deref(), Some("awaited-not-settled"));
    assert_eq!(after.state, AgreementState::Closed);

    // Tick of the transfer in one snapshot ends the payment with it.
    snap.commitments[0].state = CommitmentState::Promised;
    let ticked = crate::progress::apply(
        &snap,
        &terms,
        agreed,
        &AgreementEvent::Tick { now_secs: agreed + TRACK_WINDOW_SECS + RESOLUTION_WINDOW_SECS },
    )
    .unwrap()
    .unwrap();
    assert_eq!(ticked.commitments[0].state, CommitmentState::EndedUnconfirmed);
    assert_eq!(ticked.commitments[0].reason.as_deref(), Some("not-endorsed"));
    assert_eq!(ticked.commitments[1].state, CommitmentState::Cancelled);
    assert_eq!(ticked.commitments[1].reason.as_deref(), Some("transfer-not-done"));
}

#[test]
fn a_reissued_transfer_does_not_cancel_a_payment() {
    let k = CommitmentKind::Currency;
    assert_eq!(
        step(k, CommitmentState::Promised, CommitmentEvent::TransfersEnded),
        Step::To {
            state: CommitmentState::Cancelled,
            reason: Some("transfer-not-done"),
            claimed: None,
        }
    );
    // The waiting rule itself only fires when none is reissued; a payment
    // already claimed stays claimed as well.
    assert_eq!(step(k, CommitmentState::Claimed, CommitmentEvent::TransfersEnded), Step::NoChange);
}
