//! The question that a person asks a contact, and the answer: their forms, the
//! rules of a card that a contact sends, and the sizes.

use serde_json::{Value, json};
use syneroym_signed_record::{MAX_PAYLOAD_BYTES, RecordDraft};

use super::support::{EXCHANGE, work_deal};
use crate::{
    backup::bytes_from_hex,
    card,
    commitment_failure::FailureReason,
    deal::{CommitmentKind, MAX_COMMITMENTS, transition::CommitmentState},
    presentation::{PRESENTATION_VERSION, Presentation},
    record::{RECORD_REPUTATION_ANSWER, RECORD_REPUTATION_QUESTION},
    reputation::{
        check::{self, AnswerContent, OpenedAnswer},
        contact::{
            ANSWER_VERSION, AnswerKind, QUESTION_CLOCK_TOLERANCE_SECS, QUESTION_LIFE_SECS,
            QUESTION_VERSION, ReputationAnswerPayload, ReputationQuestionPayload, subject_hash,
        },
    },
    testing::deal::{CONVERSATION, DealFixture, OpinionOptions, Party},
    transaction::DealRole::{Counterparty, QuoteAuthor},
};

const QUESTION_ID: &str = "000102030405060708090a0b0c0d0e0f";

#[test]
fn the_hash_is_the_published_one() {
    let salt = bytes_from_hex(QUESTION_ID).unwrap();
    let did = "did:key:h7wyoyyenycnykbo8byrownacbw8y6rytnejtefesnhcb1go5doqth8a";

    assert_eq!(
        subject_hash(&salt, did),
        "9ea5e954d1f513e081274570d7785e5af55beb6ea810d379eec42be8ccca2b4d"
    );
    assert_ne!(subject_hash(&salt, did), subject_hash(&[1; 16], did));
}

fn question_payload(asker: &Party, deal: &DealFixture) -> ReputationQuestionPayload {
    ReputationQuestionPayload {
        question_id: QUESTION_ID.to_string(),
        conversation: CONVERSATION.to_string(),
        salt: QUESTION_ID.to_string(),
        subject_hash: subject_hash(&[0; 16], &deal.counterparty.did),
        expires_at_secs: asker.signed_at() + QUESTION_LIFE_SECS,
    }
}

fn sign_question(asker: &Party, payload: Value) -> String {
    asker.sign(RECORD_REPUTATION_QUESTION, QUESTION_VERSION, "did:key:zContact", payload)
}

fn open_question(envelope: &str) -> Result<(), &'static str> {
    check::open_question(envelope, CONVERSATION, DealFixture::now())
        .map(|_| ())
        .map_err(|e| e.code())
}

#[test]
fn a_question_signed_more_than_a_day_ahead_is_refused() {
    let deal = work_deal();
    let now = DealFixture::now();
    let read_signed_ahead = |ahead: u64| {
        let asker = Party::new().signing_at(now + ahead);
        open_question(&sign_question(&asker, json!(question_payload(&asker, &deal))))
    };

    assert_eq!(read_signed_ahead(QUESTION_CLOCK_TOLERANCE_SECS - 600), Ok(()));
    assert!(read_signed_ahead(QUESTION_CLOCK_TOLERANCE_SECS + 600).is_err());
}

#[test]
fn a_question_needs_the_exact_form_of_each_field() {
    let deal = work_deal();
    let asker = Party::new();
    let good = question_payload(&asker, &deal);
    assert_eq!(open_question(&sign_question(&asker, json!(good))), Ok(()));

    let wrong: [fn(&mut ReputationQuestionPayload); 7] = [
        |p| p.question_id.push('0'),
        |p| p.salt = "0".repeat(30),
        |p| p.salt = "A".repeat(32),
        |p| p.salt = "g".repeat(32),
        |p| p.subject_hash = "a".repeat(63),
        |p| p.expires_at_secs += 1,
        |p| p.conversation.push('x'),
    ];
    for (index, change) in wrong.iter().enumerate() {
        let mut payload = good.clone();
        change(&mut payload);
        let envelope = sign_question(&asker, json!(payload));
        assert_eq!(open_question(&envelope), Err("record-refused"), "case {index}");
    }
}

#[test]
fn an_unknown_field_is_refused_in_both_payloads() {
    let deal = work_deal();
    let asker = Party::new();
    let mut question = json!(question_payload(&asker, &deal));
    question["subject_did"] = json!("did:key:zSomebody");
    assert_eq!(open_question(&sign_question(&asker, question)), Err("record-refused"));

    let mut answer = json!(deal_answer(&deal));
    answer["price"] = json!(1);
    let envelope = sign_answer(deal.party(QuoteAuthor), answer);
    let opened = check::open_answer(&envelope, DealFixture::now());
    assert_eq!(opened.map(|_| ()).map_err(|e| e.code()), Err("record-refused"));
}

#[test]
fn the_payloads_use_no_old_role_word() {
    let deal = work_deal();
    let asked = question_payload(&Party::new(), &deal);
    let text = format!("{}{}", json!(asked), json!(deal_answer(&deal)));
    for word in ["provider", "consumer", "customer"] {
        assert!(!text.contains(&format!("\"{word}")), "{word}");
    }
}

fn presentation(records: Vec<String>) -> Presentation {
    Presentation { presentation_version: PRESENTATION_VERSION, records, disclosures: Vec::new() }
}

/// The halves and the progress report of `deal`.
fn deal_answer(deal: &DealFixture) -> ReputationAnswerPayload {
    let mut records = deal.halves().to_vec();
    records.push(deal.snapshot(1, &deal.all(CommitmentState::Promised)));
    ReputationAnswerPayload {
        question_id: QUESTION_ID.to_string(),
        part: 1,
        of: 1,
        presentation: Some(presentation(records)),
        opinion: None,
    }
}

fn sign_answer(contact: &Party, payload: Value) -> String {
    contact.sign_draft(RecordDraft {
        version: ANSWER_VERSION,
        record_type: RECORD_REPUTATION_ANSWER.to_string(),
        subject: "did:key:zAsker".to_string(),
        payload,
        expires_at_secs: None,
        supersedes: None,
    })
}

/// What the asker's node finds in a card that `contact` signed about `subject`.
fn check_answer(
    contact: &Party,
    subject: &str,
    payload: &ReputationAnswerPayload,
) -> Result<AnswerContent, &'static str> {
    let envelope = sign_answer(contact, json!(payload));
    let now = DealFixture::now();
    let opened: OpenedAnswer = check::open_answer(&envelope, now).map_err(|e| e.code())?;
    check::check_answer_content(&opened, &contact.did, subject, now).map_err(|e| e.code())
}

fn code_of(
    contact: &Party,
    subject: &str,
    payload: &ReputationAnswerPayload,
) -> Option<&'static str> {
    check_answer(contact, subject, payload).err()
}

#[test]
fn a_card_holds_one_thing_and_a_number_that_fits() {
    let deal = work_deal();
    let (contact, subject) = (deal.party(QuoteAuthor), deal.counterparty.did.clone());
    let good = deal_answer(&deal);
    assert_eq!(code_of(contact, &subject, &good), None);

    let wrong: [fn(&mut ReputationAnswerPayload); 5] = [
        |p| p.presentation = None,
        |p| p.opinion = Some(String::new()),
        |p| p.part = 0,
        |p| p.part = 2,
        |p| (p.part, p.of) = (1, 9),
    ];
    for (index, change) in wrong.iter().enumerate() {
        let mut payload = good.clone();
        change(&mut payload);
        assert_eq!(code_of(contact, &subject, &payload), Some("bad-count"), "case {index}");
    }
}

#[test]
fn a_shown_deal_is_between_the_contact_and_the_person() {
    let deal = work_deal();
    let (contact, subject) = (deal.party(QuoteAuthor), deal.counterparty.did.clone());
    let good = deal_answer(&deal);
    let content = check_answer(contact, &subject, &good).unwrap();
    assert_eq!(content.kind(), AnswerKind::Deal);
    assert_eq!(content.agreement(), deal.agreement);

    assert_eq!(code_of(&Party::new(), &subject, &good), Some("not-a-party"));
    assert_eq!(code_of(contact, "did:key:zSomebody", &good), Some("not-a-party"));
}

#[test]
fn a_shown_deal_has_no_quote_and_no_other_records() {
    let deal = work_deal();
    let (contact, subject) = (deal.party(QuoteAuthor), deal.counterparty.did.clone());
    let with = |extra: String| {
        let mut payload = deal_answer(&deal);
        payload.presentation.as_mut().unwrap().records.push(extra);
        payload
    };

    let quoted = with(deal.quote.clone());
    assert_eq!(code_of(contact, &subject, &quoted), Some("quote-not-allowed"));
    let settled = with(deal.claim(0));
    assert_eq!(code_of(contact, &subject, &settled), Some("record-not-allowed"));
    let failed = with(deal.failure(1, QuoteAuthor, FailureReason::ReservationLost));
    assert!(code_of(contact, &subject, &failed).is_some());

    let mut disclosed = deal_answer(&deal);
    disclosed.presentation.as_mut().unwrap().disclosures.push("WyJhIl0".to_string());
    assert_eq!(code_of(contact, &subject, &disclosed), Some("disclosure-not-allowed"));
}

fn opinion_answer(deal: &DealFixture, options: OpinionOptions) -> ReputationAnswerPayload {
    ReputationAnswerPayload {
        question_id: QUESTION_ID.to_string(),
        part: 1,
        of: 1,
        presentation: None,
        opinion: Some(deal.opinion(QuoteAuthor, options)),
    }
}

#[test]
fn a_shown_opinion_is_the_contacts_own_about_the_person() {
    let deal = work_deal();
    let (contact, subject) = (deal.party(QuoteAuthor), deal.counterparty.did.clone());
    let good = opinion_answer(&deal, OpinionOptions { rating: Some(2), ..Default::default() });
    let content = check_answer(contact, &subject, &good).unwrap();
    assert!(matches!(
        content,
        AnswerContent::Opinion { rating: Some(2), ref home_exchange, .. }
            if home_exchange.as_deref() == Some(EXCHANGE)
    ));
    assert_eq!(code_of(&Party::new(), &subject, &good), Some("not-a-party"));
    assert_eq!(code_of(contact, "did:key:zSomebody", &good), Some("not-a-party"));
    let settled = opinion_answer(
        &deal,
        OpinionOptions { records: vec![deal.claim(0)], ..Default::default() },
    );
    assert_eq!(code_of(contact, &subject, &settled), Some("record-not-allowed"));
}

#[test]
fn an_opinion_that_names_no_exchange_can_be_shown() {
    let deal = DealFixture::new("", &[(QuoteAuthor, CommitmentKind::Fulfilment)]);
    let kept =
        opinion_answer(&deal, OpinionOptions { no_home_exchange: true, ..Default::default() });

    let content = check_answer(deal.party(QuoteAuthor), &deal.counterparty.did, &kept).unwrap();

    assert!(matches!(content, AnswerContent::Opinion { home_exchange: None, .. }));
}

/// Sixteen commitments of work, given by each party in turn.
fn largest_deal(exchange: &str) -> DealFixture {
    let owed: Vec<_> = (0..MAX_COMMITMENTS)
        .map(|n| {
            let giver = if n % 2 == 0 { QuoteAuthor } else { Counterparty };
            (giver, CommitmentKind::Fulfilment)
        })
        .collect();
    DealFixture::new(exchange, &owed)
}

/// The size of the signed answer in its card.
fn card_bytes(contact: &Party, payload: &ReputationAnswerPayload) -> (usize, usize) {
    let envelope = sign_answer(contact, json!(payload));
    let payload_bytes = serde_json::to_vec(&json!(payload)).unwrap().len();
    let body = card::card_body("reputation-answer", ANSWER_VERSION, &envelope, &[])
        .expect("the card fits");
    (payload_bytes, body.len())
}

#[test]
fn the_largest_answers_fit_in_a_signed_record_and_a_card() {
    let deal = largest_deal(EXCHANGE);
    let contact = deal.party(QuoteAuthor);
    let shown = deal_answer(&deal);
    // Every character of the text is escaped.
    let options = OpinionOptions {
        rating: Some(0),
        text: "\"\\".repeat(1_000),
        records: vec![deal.snapshot(40, &deal.all(CommitmentState::Acknowledged))],
        ..Default::default()
    };
    let opinion = opinion_answer(&deal, options);

    for (name, payload) in [("a deal", &shown), ("an opinion", &opinion)] {
        assert_eq!(code_of(contact, &deal.counterparty.did, payload), None, "{name}");
        let (payload_bytes, body_bytes) = card_bytes(contact, payload);
        println!("answer with {name}: payload {payload_bytes} bytes, card {body_bytes} bytes");
        assert!(payload_bytes < MAX_PAYLOAD_BYTES, "{name}");
        assert!(body_bytes < card::MAX_CARD_BODY_BYTES, "{name}");
    }

    let one = DealFixture::new(EXCHANGE, &[(QuoteAuthor, CommitmentKind::Fulfilment)]);
    let small = deal_answer(&one);
    let (_, body_bytes) = card_bytes(one.party(QuoteAuthor), &small);
    println!(
        "answer with a deal of one commitment: card {body_bytes} bytes, mailbox limit {}",
        card::MAILBOX_CARD_BODY_BYTES
    );
}
