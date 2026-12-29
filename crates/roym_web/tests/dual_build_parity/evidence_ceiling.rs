//! The largest page of evidence, read by a guest that has 70 % of the default
//! instruction budget.

use serde_json::{Value, json};
use syneroym_roym_core::{
    browse::MAX_ANSWER_BYTES,
    deal::{CommitmentKind, DealTerms, MAX_COMMITMENTS, transition::CommitmentState},
    reputation::records::WithdrawalLabel,
    services,
    testing::deal::{DealFixture, EvidenceOptions, Party, ResponseOptions},
    transaction::DealRole,
};

use super::{
    evidence_fixtures::write,
    fixtures::{
        both_rpc, drive_exchange, enrol_signing, env, exchange_set_settings,
        publish_signed_offering, set_membership_authority,
    },
    helpers::{Harness, did_for_service, harness_with_instruction_limit},
    trust_fixtures::{FIXTURE_CATEGORIES, fixture_credential_expires_at_secs},
};

pub(super) const INSTRUCTION_LIMIT: u64 = 7_000_000_000;
/// More full records than one answer holds.
pub(super) const DEALS: u32 = 9;

pub(super) async fn member(h: &Harness, party: &Party) {
    let credential = json!({
        "member_did": party.did,
        "categories": FIXTURE_CATEGORIES,
        "expires_at_secs": fixture_credential_expires_at_secs(),
    });
    let (w, n) = both_rpc(h, "credential.issue", credential).await;
    assert!(w["result"].is_object() && n["result"].is_object(), "{w} {n}");
}

/// An exchange of members, with `subject` listed at it.
pub(super) async fn members_exchange(h: &Harness, subject: &Party) {
    set_membership_authority(h).await;
    let settings = json!({
        "name": "Guild",
        "rules": "r",
        "area": [],
        "categories": FIXTURE_CATEGORIES,
        "support_contact": "s@example.org",
        "dispute_path": "d",
        "retention_secs": 2_592_000,
    });
    let (w, n) = exchange_set_settings(h, settings).await;
    assert!(w["result"].is_object() && n["result"].is_object(), "{w} {n}");
    enrol_signing(h, "exchange").await;
    member(h, subject).await;
    let (w, n) = publish_signed_offering(h, &subject.offering("repairs")).await;
    assert!(w["result"].is_object() && n["result"].is_object(), "{w} {n}");
}

/// A deal of the most commitments, and the evidence about its subject, the
/// answer to it and its withdrawal, each with the most records.
pub(super) fn full_records(
    publisher: Party,
    subject: Party,
    sequence: u32,
) -> [(&'static str, String); 3] {
    records_of(&full_deal(publisher, subject, sequence))
}

/// A deal of the most commitments, with this node's exchange as its home.
pub(super) fn full_deal(publisher: Party, subject: Party, sequence: u32) -> DealFixture {
    full_deal_with(publisher, subject, sequence, |_| {})
}

/// The same, with terms that `change` edits before both parties sign.
pub(super) fn full_deal_with(
    publisher: Party,
    subject: Party,
    sequence: u32,
    change: impl FnOnce(&mut DealTerms),
) -> DealFixture {
    let owed: Vec<_> = (0..MAX_COMMITMENTS)
        .map(|n| {
            let giver = if n % 2 == 0 { DealRole::QuoteAuthor } else { DealRole::Counterparty };
            (giver, CommitmentKind::EepReturn)
        })
        .collect();
    let home = did_for_service(services::EXCHANGE.name);
    DealFixture::with_terms(publisher, subject, &home, &owed, sequence, change)
}

/// The evidence of a deal about its counterparty, the answer to it and its
/// withdrawal.
pub(super) fn records_of(deal: &DealFixture) -> [(&'static str, String); 3] {
    let mut records = vec![deal.snapshot(40, &deal.all(CommitmentState::Failed))];
    records.extend((0..MAX_COMMITMENTS).map(|n| deal.confirm(n)));
    let eep_records = (0..8).map(|n| deal.returned_eep(n, true)).collect();
    let evidence = deal.evidence(
        DealRole::QuoteAuthor,
        EvidenceOptions { records, eep_records, ..EvidenceOptions::default() },
    );

    let theirs: Vec<usize> = (0..MAX_COMMITMENTS).filter(|n| n % 2 == 1).collect();
    let mut records = vec![deal.snapshot(50, &deal.all(CommitmentState::Failed))];
    records.extend(theirs.iter().map(|n| deal.claim(*n)));
    records.extend(theirs.iter().take(7).map(|n| deal.confirm(*n)));
    let eep_records = theirs.iter().map(|n| deal.returned_eep(*n, true)).collect();
    let response = deal.response(
        DealRole::Counterparty,
        ResponseOptions { records, eep_records, ..ResponseOptions::default() },
    );
    let withdrawal = deal.withdrawal(DealRole::QuoteAuthor, WithdrawalLabel::Forgiven);

    [
        ("exchange.publish-evidence", evidence),
        ("exchange.respond", response),
        ("exchange.withdraw", withdrawal),
    ]
}

#[tokio::test]
async fn the_largest_evidence_page_is_read_within_the_instruction_limit() {
    let h = harness_with_instruction_limit(INSTRUCTION_LIMIT).await;
    let subject = Party::new();
    members_exchange(&h, &subject).await;
    for sequence in 1..=DEALS {
        let publisher = Party::new();
        member(&h, &publisher).await;
        for (method, envelope) in full_records(publisher, subject.clone(), sequence) {
            let (w, n) = write(&h, method, &envelope).await;
            assert!(w["result"]["receipt"].is_string(), "{method} wasm: {w}");
            assert!(n["result"]["receipt"].is_string(), "{method} native: {n}");
        }
    }

    // The drive reads what the authority says about each member.
    drive_exchange(&h).await;
    let read = env("exchange.evidence", json!({ "subject_did": subject.did, "limit": 50 }));
    let (w, n) = h.wire_invoke(services::EXCHANGE, &read).await;

    for answer in [&w, &n] {
        let found: &Value = &answer["result"];
        let records = found["records"].as_array().unwrap_or_else(|| panic!("{answer}"));
        assert!(records.len() > 1 && records.len() < DEALS as usize, "{}", records.len());
        assert!(records.iter().all(|r| r["response"].is_object() && r["withdrawal"].is_object()));
        assert!(found["next_cursor"].is_string());
        assert!(!found["memberships"].as_array().unwrap().is_empty());
        let size = serde_json::to_vec(answer).unwrap().len();
        assert!(size > MAX_ANSWER_BYTES / 2 && size < 1 << 20, "{size}");
    }
}
