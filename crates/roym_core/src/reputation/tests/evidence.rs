//! Each refusal of an evidence record that needs no store, and the order in
//! which the checks give their codes.

use serde_json::json;

use super::support::{EXCHANGE, check_all, code_of, eep_deal, resign, work_deal};
use crate::{
    deal::{CommitmentKind, transition::CommitmentState},
    reputation::{check, records::EvidencePayload},
    testing::deal::{DealFixture, EvidenceOptions, Party},
    transaction::DealRole,
};

fn writer_report(deal: &DealFixture) -> EvidenceOptions {
    EvidenceOptions {
        records: vec![deal.snapshot(1, &deal.all(CommitmentState::Claimed))],
        ..EvidenceOptions::default()
    }
}

#[test]
fn a_good_record_passes_from_either_party() {
    let deal = work_deal();
    let now = DealFixture::now();
    let by_writer = deal.evidence(DealRole::QuoteAuthor, writer_report(&deal));
    check_all(&by_writer, now).expect("the writer's record");

    let by_other = deal.evidence(DealRole::Counterparty, EvidenceOptions::default());
    let view = check_all(&by_other, now).expect("a record with no report");
    assert!(view.snapshot.is_none());
}

#[test]
fn an_envelope_that_is_not_an_evidence_record_is_refused() {
    let deal = work_deal();
    let now = DealFixture::now();
    let good = deal.evidence(DealRole::QuoteAuthor, writer_report(&deal));
    let other_type = deal.half(DealRole::QuoteAuthor);
    let changed = good.replace("my side", "their side").replace("agriculture", "culture");
    let expiring = {
        let mut envelope = syneroym_signed_record::Envelope::from_json(&good).unwrap();
        envelope.expires_at_secs = Some(now + 100);
        envelope.to_json().unwrap()
    };
    let wrong_subject = resign(&deal.author, &good, |p| p["subject_did"] = json!("did:key:zOther"));

    for envelope in [other_type, changed, expiring, wrong_subject, "{}".to_string()] {
        let code = check::open_evidence(&envelope, now).expect_err("refused").code();
        assert_eq!(code, "record-refused");
    }
}

#[test]
fn each_check_of_the_deal_has_its_own_code() {
    let deal = work_deal();
    let now = DealFixture::now();
    let good = deal.evidence(DealRole::QuoteAuthor, writer_report(&deal));
    let refused = |envelope: &str| check_all(envelope, now).expect_err("refused").code();

    let disclosure = resign(&deal.author, &good, |p| {
        p["presentation"]["disclosures"] = json!(["anything"]);
    });
    assert_eq!(refused(&disclosure), "disclosure-not-allowed");

    let one_half = resign(&deal.author, &good, |p| {
        p["presentation"]["records"].as_array_mut().unwrap().remove(1);
    });
    assert_eq!(refused(&one_half), "agreement-not-proved");

    let with_quote = resign(&deal.author, &good, |p| {
        p["presentation"]["records"].as_array_mut().unwrap().push(json!(deal.quote));
    });
    assert_eq!(refused(&with_quote), "quote-not-allowed");

    let other_agreement = resign(&deal.author, &good, |p| p["agreement"] = json!("rec_other"));
    assert_eq!(refused(&other_agreement), "record-refused");

    let other_exchange = resign(&deal.author, &good, |p| {
        p["home_exchange"] = json!("did:key:zElsewhere");
    });
    assert_eq!(refused(&other_exchange), "not-home-exchange");
}

#[test]
fn the_report_must_be_the_writers_and_complete() {
    let deal = work_deal();
    let by_counterparty =
        deal.snapshot_by(&deal.counterparty, 1, &deal.all(CommitmentState::Claimed));
    let partial = deal.snapshot(1, &[CommitmentState::Claimed]);
    let report =
        |record: String| EvidenceOptions { records: vec![record], ..EvidenceOptions::default() };

    assert_eq!(code_of(&deal, report(by_counterparty)), "snapshot-not-writer");
    assert_eq!(code_of(&deal, report(partial)), "snapshot-incomplete");
    assert_eq!(code_of(&deal, EvidenceOptions::default()), "snapshot-missing");
}

#[test]
fn a_publisher_who_is_not_a_party_is_refused() {
    let deal = work_deal();
    let good = deal.evidence(DealRole::Counterparty, EvidenceOptions::default());
    let stranger = Party::new();
    let by_stranger = resign(&stranger, &good, |_| {});
    let now = DealFixture::now();

    assert_eq!(check_all(&by_stranger, now).expect_err("refused").code(), "not-a-party");

    let about_self = resign(&deal.counterparty, &good, |p| {
        p["subject_did"] = json!(deal.counterparty.did);
    });
    assert_eq!(check_all(&about_self, now).expect_err("refused").code(), "record-refused");
}

#[test]
fn a_record_of_another_deal_in_the_presentation_is_refused() {
    let deal = work_deal();
    let other = work_deal();
    let options = EvidenceOptions { records: vec![other.claim(0)], ..writer_report(&deal) };

    assert_eq!(code_of(&deal, options), "multiple-deals");
}

#[test]
fn a_disclosure_is_reported_before_a_wrong_exchange() {
    let deal = work_deal();
    let good = deal.evidence(DealRole::QuoteAuthor, writer_report(&deal));
    let both = resign(&deal.author, &good, |p| {
        p["presentation"]["disclosures"] = json!(["anything"]);
        p["home_exchange"] = json!("did:key:zElsewhere");
    });

    assert_eq!(
        check_all(&both, DealFixture::now()).expect_err("refused").code(),
        "disclosure-not-allowed"
    );
}

#[test]
fn at_most_one_settlement_record_and_the_limits_of_the_lists() {
    let deal = work_deal();
    let mut both_halves = writer_report(&deal);
    both_halves.records.extend([deal.claim(0), deal.confirm(0)]);
    assert_eq!(code_of(&deal, both_halves), "too-many-records");

    let mut eeps = writer_report(&deal);
    eeps.eep_records = vec![deal.half(DealRole::QuoteAuthor); 9];
    assert_eq!(code_of(&deal, eeps), "too-many-records");

    let mut listed = writer_report(&deal);
    listed.not_received = (0..17).map(|n| format!("c{n}")).collect();
    assert_eq!(code_of(&deal, listed), "too-many-records");
}

#[test]
fn a_step_is_not_part_of_evidence() {
    let deal = DealFixture::with_terms(
        Party::new(),
        Party::new(),
        EXCHANGE,
        &[(DealRole::QuoteAuthor, CommitmentKind::Fulfilment)],
        1,
        |terms| {
            terms.commitments[0].extension =
                Some(crate::deal::ExtensionRef { id: "future".to_string(), version: 1 });
        },
    );
    let mut options = writer_report(&deal);
    options.records.push(deal.step(0));

    assert_eq!(code_of(&deal, options), "record-not-allowed");
}

#[test]
fn not_received_ids_are_checked_and_may_not_repeat() {
    let deal = work_deal();
    let list = |ids: &[&str]| EvidenceOptions {
        not_received: ids.iter().map(ToString::to_string).collect(),
        ..writer_report(&deal)
    };
    check_all(&deal.evidence(DealRole::QuoteAuthor, list(&["c2"])), DealFixture::now())
        .expect("the other party's claim may be listed");

    assert_eq!(code_of(&deal, list(&["c1"])), "not-received-invalid");
    assert_eq!(code_of(&deal, list(&["c9"])), "not-received-invalid");
    assert_eq!(code_of(&deal, list(&["c2", "c2"])), "not-received-invalid");
}

#[test]
fn an_eep_record_of_another_deal_is_refused() {
    let deal = eep_deal();
    let other = eep_deal();
    let mut options = writer_report(&deal);
    options.eep_records = vec![other.issued_eep(0)];

    assert_eq!(code_of(&deal, options), "eep-record-unrelated");
}

#[test]
fn the_payload_refuses_a_field_it_does_not_know() {
    let deal = work_deal();
    let good = deal.evidence(DealRole::QuoteAuthor, writer_report(&deal));
    let extra = resign(&deal.author, &good, |p| p["quote"] = json!("x"));

    assert!(
        serde_json::from_value::<EvidencePayload>(
            syneroym_signed_record::Envelope::from_json(&extra).unwrap().payload
        )
        .is_err()
    );
}
