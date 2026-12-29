//! What an opinion may hold, and the rule for a rating that changes.

use serde_json::json;
use syneroym_signed_record::{Envelope, RecordDraft};

use super::support::{EXCHANGE, resign, work_deal};
use crate::{
    commitment_failure::FailureReason,
    deal::{CommitmentKind, ExtensionRef, transition::CommitmentState},
    reputation::{check, error::CheckError},
    testing::deal::{DealFixture, OpinionOptions, Party},
    transaction::DealRole::{self, Counterparty, QuoteAuthor},
};

const AUTHOR: DealRole = Counterparty;

fn code_at(envelope: &str, exchange: Option<&str>) -> Result<(), &'static str> {
    let now = DealFixture::now();
    check::open_opinion(envelope, now)
        .and_then(|opened| {
            let view = check::check_opinion(&opened, exchange, now)?;
            check::check_opinion_contents(&opened, view, now)
        })
        .map(|_| ())
        .map_err(|e| e.code())
}

fn code_of(deal: &DealFixture, options: OpinionOptions) -> Result<(), &'static str> {
    code_at(&deal.opinion(AUTHOR, options), Some(EXCHANGE))
}

fn rated(rating: Option<u8>) -> OpinionOptions {
    OpinionOptions { rating, ..OpinionOptions::default() }
}

fn text(text: String) -> OpinionOptions {
    OpinionOptions { text, ..OpinionOptions::default() }
}

/// A deal whose first commitment takes steps of an extension this build does
/// not know.
fn step_deal(exchange: &str) -> DealFixture {
    DealFixture::with_terms(
        Party::new(),
        Party::new(),
        exchange,
        &[(QuoteAuthor, CommitmentKind::Fulfilment), (Counterparty, CommitmentKind::Fulfilment)],
        1,
        |terms| {
            terms.commitments[0].extension =
                Some(ExtensionRef { id: "future".to_string(), version: 1 });
        },
    )
}

#[test]
fn an_opinion_needs_only_the_two_halves() {
    let deal = work_deal();

    assert_eq!(code_of(&deal, rated(Some(1))), Ok(()));
    let writer = deal.opinion(QuoteAuthor, rated(None));
    assert_eq!(code_at(&writer, Some(EXCHANGE)), Ok(()));
}

#[test]
fn a_rating_is_0_1_2_or_none() {
    let deal = work_deal();
    for rating in [None, Some(0), Some(1), Some(2)] {
        assert_eq!(code_of(&deal, rated(rating)), Ok(()), "{rating:?}");
    }
    assert_eq!(code_of(&deal, rated(Some(3))), Err("record-refused"));
}

#[test]
fn the_text_limit_counts_bytes() {
    let deal = work_deal();

    assert_eq!(code_of(&deal, text("a".repeat(2_000))), Ok(()));
    assert_eq!(code_of(&deal, text("a".repeat(2_001))), Err("record-refused"));
    // Two bytes each.
    assert_eq!(code_of(&deal, text("é".repeat(1_000))), Ok(()));
    assert_eq!(code_of(&deal, text("é".repeat(1_001))), Err("record-refused"));
}

#[test]
fn the_envelope_subject_is_the_subject_of_the_opinion() {
    let deal = work_deal();
    let other = deal.opinion(AUTHOR, rated(None));
    let changed = resign(deal.party(AUTHOR), &other, |payload| {
        payload["subject_did"] = json!("did:key:zSomeoneElse");
    });

    assert_eq!(code_at(&changed, Some(EXCHANGE)), Err("record-refused"));
}

#[test]
fn only_the_halves_and_the_report_go_in() {
    let deal = work_deal();
    let with = |records| OpinionOptions { records, ..OpinionOptions::default() };

    let report = deal.snapshot(2, &deal.all(CommitmentState::Claimed));
    assert_eq!(code_of(&deal, with(vec![report])), Ok(()));
    for (name, record) in [("a claim", deal.claim(1)), ("a confirmation", deal.confirm(1))] {
        assert_eq!(code_of(&deal, with(vec![record])), Err("record-not-allowed"), "{name}");
    }

    let stepped = step_deal(EXCHANGE);
    let failure = stepped.failure(0, QuoteAuthor, FailureReason::ReservationLost);
    for (name, record) in [("a step", stepped.step(0)), ("a failure", failure)] {
        assert_eq!(code_of(&stepped, with(vec![record])), Err("record-not-allowed"), "{name}");
    }
}

#[test]
fn a_step_of_the_same_deal_may_be_named() {
    let deal = step_deal(EXCHANGE);
    let named = |step: String| OpinionOptions { step: Some(step), ..OpinionOptions::default() };

    assert_eq!(code_of(&deal, named(deal.step(0))), Ok(()));

    let other = step_deal(EXCHANGE);
    assert_eq!(code_of(&deal, named(other.step(0))), Err("multiple-deals"));
    assert_eq!(code_of(&deal, named(deal.claim(1))), Err("record-not-allowed"));
    assert_eq!(code_of(&deal, named("not a record".to_string())), Err("record-not-allowed"));
}

/// The step's data stays hidden: an opinion that carries a disclosure is
/// refused like every other record about a deal.
#[test]
fn a_step_may_not_show_its_data() {
    let deal = step_deal(EXCHANGE);
    let options = OpinionOptions { step: Some(deal.step(0)), ..OpinionOptions::default() };
    let shown = resign(deal.party(AUTHOR), &deal.opinion(AUTHOR, options), |payload| {
        payload["presentation"]["disclosures"] = json!(["d"]);
    });

    assert_eq!(code_at(&shown, Some(EXCHANGE)), Err("disclosure-not-allowed"));
}

#[test]
fn the_exchange_and_the_parties_are_those_of_the_deal() {
    let deal = work_deal();
    let opinion = deal.opinion(AUTHOR, rated(None));
    assert_eq!(code_at(&opinion, Some("did:key:zOther")), Err("not-home-exchange"));
    assert_eq!(code_at(&opinion, None), Err("not-home-exchange"));

    let stranger = Party::new();
    let parsed = Envelope::from_json(&opinion).unwrap();
    let theirs = stranger.sign_draft(RecordDraft {
        version: parsed.version,
        record_type: parsed.record_type,
        subject: parsed.subject,
        payload: parsed.payload,
        expires_at_secs: None,
        supersedes: None,
    });
    assert_eq!(code_at(&theirs, Some(EXCHANGE)), Err("not-a-party"));
}

#[test]
fn a_deal_with_no_home_exchange_takes_no_exchange() {
    let deal = DealFixture::with_terms(
        Party::new(),
        Party::new(),
        EXCHANGE,
        &[(QuoteAuthor, CommitmentKind::Fulfilment)],
        1,
        |terms| terms.home_exchange = None,
    );
    let kept = deal
        .opinion(AUTHOR, OpinionOptions { no_home_exchange: true, ..OpinionOptions::default() });

    assert_eq!(code_at(&kept, None), Ok(()));
    assert_eq!(code_at(&kept, Some(EXCHANGE)), Err("not-home-exchange"));
}

#[test]
fn a_rating_only_goes_up_and_no_rating_only_becomes_the_best() {
    const VALUES: [Option<u8>; 4] = [None, Some(0), Some(1), Some(2)];
    // One row for each old value, in the order of VALUES for the new one.
    let allowed = [
        [true, false, false, true],
        [false, true, true, true],
        [false, false, true, true],
        [false, false, false, true],
    ];
    for (old, row) in VALUES.iter().zip(allowed) {
        for (new, allowed) in VALUES.iter().zip(row) {
            let checked = check::check_revision(*old, *new);
            let expected = if allowed { Ok(()) } else { Err(CheckError::RatingLowered) };
            assert_eq!(checked, expected, "{old:?} to {new:?}");
        }
    }
}
