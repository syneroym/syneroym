use serde_json::json;

use crate::{
    deal::{
        Commitment, CommitmentKind, DealRole, DealTerms, LocalText, ResourceKind,
        transition::{RESOLUTION_WINDOW_SECS, TRACK_WINDOW_SECS, commitment_track_end},
    },
    lang::LangTag,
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
