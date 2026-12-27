//! Which EEP records belong to a deal: each tie to the two parties.

use std::slice;

use super::support::eep_deal;
use crate::{
    eep::{Cause, Origin, eep_id},
    presentation::{PRESENTATION_VERSION, Presentation, PresentationView, verify_presentation},
    reputation::eep_records::check_eep_records,
    testing::deal::{DealFixture, Party},
    transaction::DealRole,
};

fn view(deal: &DealFixture) -> PresentationView {
    let presentation = Presentation {
        presentation_version: PRESENTATION_VERSION,
        records: deal.halves().to_vec(),
        disclosures: Vec::new(),
    };
    verify_presentation(&presentation, DealFixture::now()).expect("the halves verify")
}

fn code(deal: &DealFixture, records: &[String]) -> Option<&'static str> {
    check_eep_records(records, &view(deal), DealFixture::now()).err().map(|e| e.code())
}

fn issued_cause(deal: &DealFixture, index: usize) -> (Cause, String) {
    let commitment_id = deal.commitment_id(index);
    let origin = Origin::Issued { agreement: &deal.agreement, commitment_id: &commitment_id };
    let id = eep_id(&deal.author.did, &origin).unwrap();
    (Cause::Issued { agreement: deal.agreement.clone(), commitment_id }, id)
}

#[test]
fn each_cause_of_the_deal_is_accepted() {
    let deal = eep_deal();
    let records = [deal.issued_eep(0), deal.returned_eep(1, false), deal.returned_eep(1, true)];
    let checked =
        check_eep_records(&records, &view(&deal), DealFixture::now()).expect("all related");

    assert_eq!(checked.versions.len(), 3);
}

#[test]
fn a_demand_needs_its_version_and_a_decline_needs_its_demand() {
    let deal = eep_deal();
    let version = deal.issued_eep(0);
    let demand = deal.demand(&deal.counterparty, &version, None);
    let decline = deal.decline(&deal.author, &demand, None);

    assert_eq!(code(&deal, &[demand.clone(), version.clone()]), None);
    assert_eq!(code(&deal, &[decline.clone(), demand.clone(), version.clone()]), None);
    assert_eq!(code(&deal, slice::from_ref(&demand)), Some("eep-record-unrelated"));
    assert_eq!(code(&deal, &[decline, version]), Some("eep-record-unrelated"));
}

#[test]
fn a_demand_or_a_decline_with_text_is_refused() {
    let deal = eep_deal();
    let version = deal.issued_eep(0);
    let noted = deal.demand(&deal.counterparty, &version, Some("please"));
    let demand = deal.demand(&deal.counterparty, &version, None);
    let reasoned = deal.decline(&deal.author, &demand, Some("no"));

    assert_eq!(code(&deal, &[version.clone(), noted]), Some("eep-record-has-text"));
    assert_eq!(code(&deal, &[version, demand, reasoned]), Some("eep-record-has-text"));
}

#[test]
fn a_version_is_tied_to_the_parties_in_the_roles_of_its_commitment() {
    let deal = eep_deal();
    let stranger = Party::new();
    let (cause, id) = issued_cause(&deal, 0);
    let other_holder = deal.eep_version_by(&deal.author, &stranger.did, cause.clone(), 1, &id);
    // The issuer of an `eep-issue` is its giver, so the id is derived for the
    // other party.
    let commitment_id = deal.commitment_id(0);
    let origin = Origin::Issued { agreement: &deal.agreement, commitment_id: &commitment_id };
    let other_id = eep_id(&deal.counterparty.did, &origin).unwrap();
    let wrong_giver =
        deal.eep_version_by(&deal.counterparty, &deal.author.did, cause, 1, &other_id);
    let (work_cause, work_id) = issued_cause(&deal, 2);
    let wrong_kind =
        deal.eep_version_by(&deal.author, &deal.counterparty.did, work_cause, 1, &work_id);

    for record in [other_holder, wrong_giver, wrong_kind] {
        assert_eq!(code(&deal, &[record]), Some("eep-record-unrelated"));
    }
}

#[test]
fn only_the_holder_demands_and_only_the_issuer_declines() {
    let deal = eep_deal();
    let second = Party::new();
    let version = deal.issued_eep(0);
    let by_stranger = deal.demand(&second, &version, None);
    let demand = deal.demand(&deal.counterparty, &version, None);
    let by_second_key = deal.decline(&second, &demand, None);
    let elsewhere = deal.demand(&deal.counterparty, &deal.returned_eep(1, false), None);
    let answers_nothing = deal.decline(&deal.author, &elsewhere, None);

    assert_eq!(code(&deal, &[version.clone(), by_stranger]), Some("eep-record-unrelated"));
    assert_eq!(
        code(&deal, &[version.clone(), demand.clone(), by_second_key]),
        Some("eep-record-unrelated")
    );
    assert_eq!(code(&deal, &[version, demand, answers_nothing]), Some("eep-record-unrelated"));
}

#[test]
fn other_records_and_broken_records_are_refused() {
    let deal = eep_deal();

    assert_eq!(code(&deal, &[deal.half(DealRole::QuoteAuthor)]), Some("eep-record-unrelated"));
    assert_eq!(code(&deal, &["{}".to_string()]), Some("record-refused"));
}
