//! The shown deal and the standing card: their forms, what a shown deal may
//! hold, and the size of a card.

use serde_json::{Value, json};
use syneroym_signed_record::{MAX_PAYLOAD_BYTES, RecordDraft};

use super::support::{EXCHANGE, work_deal};
use crate::{
    card,
    deal::{CommitmentKind, MAX_COMMITMENTS, transition::CommitmentState},
    presentation::{PRESENTATION_VERSION, Presentation},
    record::{RECORD_SHOWN_DEAL, RECORD_STANDING_CARD},
    reputation::{
        check,
        show::{
            SHOWN_DEAL_VERSION, STANDING_CARD_VERSION, ShownDealPayload, StandingCardPayload,
            StandingTotal,
        },
    },
    statement::MAX_SAFE_INTEGER,
    testing::deal::{CONVERSATION, DealFixture, Party},
    transaction::DealRole::QuoteAuthor,
};

fn presentation(records: Vec<String>) -> Presentation {
    Presentation { presentation_version: PRESENTATION_VERSION, records, disclosures: Vec::new() }
}

fn shown(deal: &DealFixture) -> ShownDealPayload {
    let mut records = deal.halves().to_vec();
    records.push(deal.snapshot(1, &deal.all(CommitmentState::Promised)));
    ShownDealPayload { conversation: CONVERSATION.to_string(), presentation: presentation(records) }
}

fn standing() -> StandingCardPayload {
    StandingCardPayload {
        conversation: CONVERSATION.to_string(),
        first_agreement_at_secs: 1_000,
        agreements: 3,
        distinct_counterparties: 2,
        outstanding: vec![total("EUR", 500), total("INR", 0)],
    }
}

fn total(currency: &str, total_minor: i64) -> StandingTotal {
    StandingTotal { currency: currency.to_string(), total_minor }
}

fn sign(signer: &Party, record_type: &str, version: u32, payload: Value) -> String {
    signer.sign(record_type, version, &signer.did, payload)
}

fn sign_shown(signer: &Party, payload: Value) -> String {
    sign(signer, RECORD_SHOWN_DEAL, SHOWN_DEAL_VERSION, payload)
}

fn sign_standing(signer: &Party, payload: Value) -> String {
    sign(signer, RECORD_STANDING_CARD, STANDING_CARD_VERSION, payload)
}

/// What the receiver's node finds in a shown deal that `signer` signed.
fn check_shown(signer: &Party, payload: Value) -> Result<(), &'static str> {
    let envelope = sign_shown(signer, payload);
    let now = DealFixture::now();
    let opened = check::open_shown_deal(&envelope, CONVERSATION, now).map_err(|e| e.code())?;
    check::check_shown_deal(&opened, now).map(|_| ()).map_err(|e| e.code())
}

fn check_standing(signer: &Party, payload: &StandingCardPayload) -> Result<(), &'static str> {
    let envelope = sign_standing(signer, json!(payload));
    check::open_standing_card(&envelope, CONVERSATION, DealFixture::now())
        .map(|_| ())
        .map_err(|e| e.code())
}

#[test]
fn either_party_may_show_the_deal() {
    let deal = work_deal();
    for signer in [deal.party(QuoteAuthor), &deal.counterparty] {
        assert_eq!(check_shown(signer, json!(shown(&deal))), Ok(()));
    }
}

#[test]
fn a_shown_deal_is_refused_for_what_it_must_not_hold() {
    let deal = work_deal();
    let signer = deal.party(QuoteAuthor);
    let with = |change: fn(&DealFixture, &mut ShownDealPayload)| {
        let mut payload = shown(&deal);
        change(&deal, &mut payload);
        check_shown(signer, json!(payload))
    };

    assert_eq!(check_shown(&Party::new(), json!(shown(&deal))), Err("not-a-party"));
    assert_eq!(
        with(|deal, p| p.presentation.records.push(deal.quote.clone())),
        Err("quote-not-allowed")
    );
    assert_eq!(
        with(|_, p| p.presentation.disclosures.push("WyJhIl0".to_string())),
        Err("disclosure-not-allowed")
    );
    assert_eq!(
        with(|deal, p| p.presentation.records.push(deal.claim(0))),
        Err("record-not-allowed")
    );
    assert_eq!(with(|_, p| drop(p.presentation.records.remove(1))), Err("agreement-not-proved"));
    assert_eq!(with(|_, p| p.conversation.push('x')), Err("record-refused"));
}

#[test]
fn a_card_whose_subject_is_not_the_signer_is_refused() {
    let deal = work_deal();
    let signer = deal.party(QuoteAuthor);
    let envelope = signer.sign_draft(RecordDraft {
        version: SHOWN_DEAL_VERSION,
        record_type: RECORD_SHOWN_DEAL.to_string(),
        subject: deal.counterparty.did.clone(),
        payload: json!(shown(&deal)),
        expires_at_secs: None,
        supersedes: None,
    });

    let opened = check::open_shown_deal(&envelope, CONVERSATION, DealFixture::now());

    assert_eq!(opened.map(|_| ()).map_err(|e| e.code()), Err("record-refused"));
}

#[test]
fn an_unknown_field_is_refused_in_both_card_payloads() {
    let deal = work_deal();
    let signer = deal.party(QuoteAuthor);

    let mut deal_payload = json!(shown(&deal));
    deal_payload["price"] = json!(1);
    assert_eq!(check_shown(signer, deal_payload), Err("record-refused"));

    let mut card = json!(standing());
    card["score"] = json!(5);
    let envelope = sign_standing(signer, card);
    let opened = check::open_standing_card(&envelope, CONVERSATION, DealFixture::now());
    assert_eq!(opened.map(|_| ()).map_err(|e| e.code()), Err("record-refused"));
}

#[test]
fn the_totals_of_a_standing_card_have_one_form() {
    let signer = Party::new();
    assert_eq!(check_standing(&signer, &standing()), Ok(()));

    let many = |count: usize| -> Vec<StandingTotal> {
        (0..count)
            .map(|n| {
                total(
                    &format!(
                        "A{}{}",
                        (b'A' + (n / 26) as u8) as char,
                        (b'A' + (n % 26) as u8) as char
                    ),
                    1,
                )
            })
            .collect()
    };
    let mut full = standing();
    full.outstanding = many(16);
    assert_eq!(check_standing(&signer, &full), Ok(()));

    let wrong: [Vec<StandingTotal>; 6] = [
        many(17),
        vec![total("INR", 1), total("INR", 2)],
        vec![total("INR", 1), total("EUR", 2)],
        vec![total("INR", -1)],
        vec![total("INR", MAX_SAFE_INTEGER + 1)],
        vec![total("rupees", 1)],
    ];
    for (index, outstanding) in wrong.into_iter().enumerate() {
        let payload = StandingCardPayload { outstanding, ..standing() };
        assert_eq!(check_standing(&signer, &payload), Err("record-refused"), "case {index}");
    }
}

#[test]
fn a_card_passed_on_to_another_chat_is_refused() {
    let signer = Party::new();
    let envelope = sign_standing(&signer, json!(standing()));

    let opened = check::open_standing_card(&envelope, "conv_other", DealFixture::now());

    assert_eq!(opened.map(|_| ()).map_err(|e| e.code()), Err("record-refused"));
}

#[test]
fn a_deal_with_the_most_commitments_fits_in_one_card() {
    let owed = vec![(QuoteAuthor, CommitmentKind::Fulfilment); MAX_COMMITMENTS];
    let deal = DealFixture::new(EXCHANGE, &owed);
    let payload = shown(&deal);

    let envelope = sign_shown(deal.party(QuoteAuthor), json!(payload));
    let body = card::card_body(RECORD_SHOWN_DEAL, SHOWN_DEAL_VERSION, &envelope, &[]).unwrap();

    let payload_bytes = serde_json::to_string(&payload).unwrap().len();
    println!("shown deal payload {payload_bytes} bytes, card body {} bytes", body.len());
    assert!(payload_bytes <= MAX_PAYLOAD_BYTES);
    assert!(body.len() <= card::MAX_CARD_BODY_BYTES);
}
