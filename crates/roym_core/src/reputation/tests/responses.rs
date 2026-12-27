//! What a response may carry, and what ties it to the record it answers.

use serde_json::json;

use super::support::{EXCHANGE, check_all, eep_deal, resign, work_deal};
use crate::{
    deal::transition::CommitmentState,
    presentation::PresentationView,
    reputation::check::{self, OpenedEvidence},
    testing::deal::{DealFixture, EvidenceOptions, Party, ResponseOptions},
    transaction::DealRole,
};

/// The writer's record about the counterparty.
fn evidence(deal: &DealFixture, records: Vec<String>) -> OpenedEvidence {
    let mut all = vec![deal.snapshot(2, &deal.all(CommitmentState::Claimed))];
    all.extend(records);
    let options = EvidenceOptions { records: all, ..EvidenceOptions::default() };
    let envelope = deal.evidence(DealRole::QuoteAuthor, options);
    check_all(&envelope, DealFixture::now()).expect("the evidence passes");
    check::open_evidence(&envelope, DealFixture::now()).expect("opens")
}

fn check_text(response: &str, against: &OpenedEvidence) -> Result<PresentationView, &'static str> {
    let now = DealFixture::now();
    check::open_response(response, now)
        .and_then(|opened| check::check_response(&opened, against, now))
        .map_err(|e| e.code())
}

/// The code of a response of the counterparty with `options`.
fn code_of(
    deal: &DealFixture,
    against: &OpenedEvidence,
    options: ResponseOptions,
) -> Option<&'static str> {
    check_text(&deal.response(DealRole::Counterparty, options), against).err()
}

fn records(records: Vec<String>) -> ResponseOptions {
    ResponseOptions { records, ..ResponseOptions::default() }
}

#[test]
fn a_response_may_carry_the_subjects_records_and_the_publishers_confirmation() {
    let deal = work_deal();
    let against = evidence(&deal, Vec::new());
    let allowed = [
        ("own claim", deal.claim(1)),
        ("the publisher's confirmation", deal.confirm(1)),
        ("a later report of the writer", deal.snapshot(5, &deal.all(CommitmentState::Fulfilled))),
    ];

    for (name, record) in allowed {
        assert_eq!(code_of(&deal, &against, records(vec![record])), None, "{name}");
    }
}

#[test]
fn a_response_may_carry_a_failure() {
    let deal = eep_deal();
    let against = evidence(&deal, Vec::new());
    let failure = deal.failure(
        1,
        DealRole::QuoteAuthor,
        crate::commitment_failure::FailureReason::EepClaimed,
    );

    assert_eq!(code_of(&deal, &against, records(vec![failure])), None);
}

#[test]
fn a_record_the_subject_may_not_show_is_refused() {
    let deal = work_deal();
    let against = evidence(&deal, Vec::new());
    let cases = [
        ("the publisher's claim", deal.claim(0), "record-not-allowed"),
        ("a quote", deal.quote.clone(), "quote-not-allowed"),
        (
            "a report of the other party",
            deal.snapshot_by(&deal.counterparty, 5, &deal.all(CommitmentState::Fulfilled)),
            "snapshot-not-writer",
        ),
        (
            "an incomplete report",
            deal.snapshot(5, &[CommitmentState::Fulfilled]),
            "snapshot-incomplete",
        ),
    ];

    for (name, record, code) in cases {
        assert_eq!(code_of(&deal, &against, records(vec![record])), Some(code), "{name}");
    }
}

#[test]
fn a_claim_signed_by_the_wrong_party_is_refused() {
    let deal = work_deal();
    let against = evidence(&deal, Vec::new());
    let claim = deal.claim(1);
    let by_author = resign(&deal.author, &claim, |_| {});

    assert_eq!(code_of(&deal, &against, records(vec![by_author])), Some("party-mismatch"));
}

#[test]
fn a_response_to_another_deal_target_or_author_is_refused() {
    let deal = work_deal();
    let against = evidence(&deal, Vec::new());
    let good = deal.response(DealRole::Counterparty, ResponseOptions::default());
    let change = |edit: fn(&mut serde_json::Value)| resign(&deal.counterparty, &good, edit);

    let other_agreement = change(|p| p["agreement"] = json!("rec_other"));
    let opinion = change(|p| p["target"] = json!("opinion"));
    let other_author = change(|p| p["author_did"] = json!("did:key:zSomeone"));

    assert_eq!(check_text(&other_agreement, &against).unwrap_err(), "no-such-record");
    assert_eq!(check_text(&opinion, &against).unwrap_err(), "record-not-allowed");
    assert_eq!(check_text(&other_author, &against).unwrap_err(), "no-such-record");
}

#[test]
fn only_the_subject_answers() {
    let deal = work_deal();
    let against = evidence(&deal, Vec::new());
    let by_publisher = deal.response(DealRole::QuoteAuthor, ResponseOptions::default());

    assert_eq!(check_text(&by_publisher, &against).unwrap_err(), "not-the-subject");

    let stranger = Party::new();
    let good = deal.response(DealRole::Counterparty, ResponseOptions::default());
    let by_stranger = {
        let mut envelope = syneroym_signed_record::Envelope::from_json(&good).unwrap();
        envelope.subject = stranger.did.clone();
        stranger.sign_draft(syneroym_signed_record::RecordDraft {
            version: envelope.version,
            record_type: envelope.record_type,
            subject: envelope.subject,
            payload: envelope.payload,
            expires_at_secs: None,
            supersedes: None,
        })
    };
    assert_eq!(check_text(&by_stranger, &against).unwrap_err(), "not-the-subject");
}

#[test]
fn a_decline_is_shown_with_its_demand_also_when_the_evidence_lacks_the_demand() {
    let deal = eep_deal();
    let version = deal.issued_eep(0);
    let demand = deal.demand(&deal.counterparty, &version, None);
    let decline = deal.decline(&deal.author, &demand, None);
    // The issuer (writer) answers the holder's record.
    let options = EvidenceOptions {
        records: vec![deal.snapshot(2, &deal.all(CommitmentState::Claimed))],
        ..EvidenceOptions::default()
    };
    let envelope = deal.evidence(DealRole::Counterparty, options);
    let against = check::open_evidence(&envelope, DealFixture::now()).unwrap();
    let answer = |eep_records: Vec<String>| {
        let options = ResponseOptions { eep_records, ..ResponseOptions::default() };
        check_text(&deal.response(DealRole::QuoteAuthor, options), &against).err()
    };

    assert_eq!(answer(vec![version.clone(), demand.clone(), decline.clone()]), None);
    assert_eq!(answer(vec![version.clone(), demand.clone()]), Some("record-not-allowed"));
    assert_eq!(answer(vec![version.clone(), decline]), Some("eep-record-unrelated"));
    let reasoned = deal.decline(&deal.author, &demand, Some("no"));
    assert_eq!(answer(vec![version, demand, reasoned]), Some("eep-record-has-text"));
}

#[test]
fn the_publisher_may_not_be_shown_as_the_one_who_declined() {
    // The holder is the subject, so a decline signed by the writer is the
    // publisher's own.
    let deal = eep_deal();
    let against = evidence(&deal, Vec::new());
    let version = deal.issued_eep(0);
    let demand = deal.demand(&deal.counterparty, &version, None);
    let decline = deal.decline(&deal.author, &demand, None);
    let options =
        ResponseOptions { eep_records: vec![version, demand, decline], ..Default::default() };

    assert_eq!(code_of(&deal, &against, options), Some("record-not-allowed"));
}

#[test]
fn a_reinstated_version_counts_with_the_giver_of_its_commitment() {
    // `c2` gives the EEP back: the counterparty is its giver and holds the
    // reinstated version, and the writer signed it. Only the answer of the
    // giver may carry it, also when the writer is the one who signed it.
    let deal = eep_deal();
    let reinstated = deal.returned_eep(1, true);
    let options = ResponseOptions { eep_records: vec![reinstated.clone()], ..Default::default() };

    let against_writer = evidence(&deal, Vec::new());
    assert_eq!(code_of(&deal, &against_writer, options.clone()), None);

    let by_other = EvidenceOptions {
        records: vec![deal.snapshot(2, &deal.all(CommitmentState::Claimed))],
        ..EvidenceOptions::default()
    };
    let envelope = deal.evidence(DealRole::Counterparty, by_other);
    let against_holder = check::open_evidence(&envelope, DealFixture::now()).unwrap();
    let answer = deal.response(DealRole::QuoteAuthor, options);
    assert_eq!(check_text(&answer, &against_holder).unwrap_err(), "record-not-allowed");
}

#[test]
fn a_report_that_is_not_newer_is_refused_on_a_write_only() {
    let deal = work_deal();
    let against = evidence(&deal, Vec::new());
    let evidence_view = check::check_deal(&against, EXCHANGE, DealFixture::now()).unwrap();
    let older = deal.snapshot(2, &deal.all(CommitmentState::Fulfilled));
    let answer = check_text(&deal.response(DealRole::Counterparty, records(vec![older])), &against)
        .expect("a reader accepts an older report");

    assert_eq!(
        check::check_newer_snapshot(&answer, &evidence_view).unwrap_err().code(),
        "older-record"
    );
}

#[test]
fn the_limits_of_a_response() {
    let deal = work_deal();
    let against = evidence(&deal, Vec::new());
    let many = records(vec![deal.claim(1); 17]);

    assert_eq!(code_of(&deal, &against, many), Some("too-many-records"));
}
