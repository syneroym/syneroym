//! The part that a friend exchange gives: it is small, and it has no cursor.

use syneroym_identity::Identity;
use syneroym_roym_core::{
    clock,
    deal::CommitmentKind,
    exchange::FRIEND_PART_BYTES,
    method::exchange::reputation::{EvidenceInput, EvidenceOutput},
    reputation::records::Target,
    testing::deal::{DealFixture, Party, record_id_of},
    transaction::DealRole,
};

use super::{
    super::{
        read,
        rows::{DealRecord, EvidenceRow, ROWS, TEXTS},
    },
    limits::members_only,
    opinions::{replacing, with_end},
    support::{EXCHANGE, Exchange, seed_pairs, text_row},
};
use crate::app::status_cache::tests::member_did;

const SUBJECT: &str = "did:key:zSubject";

/// The size of the largest record that a deal with many commitments makes.
const LARGE_RECORD: usize = 65_217;

fn ask(subject: &str) -> EvidenceInput {
    EvidenceInput {
        subject_did: subject.to_string(),
        visited: vec!["did:key:zAsker".to_string()],
        ..EvidenceInput::default()
    }
}

/// The friend part, which never passes its size.
async fn part(exchange: &Exchange, input: EvidenceInput) -> EvidenceOutput {
    let answer = read::evidence_at(&exchange.host, input, clock::now_secs() + 8 * 86_400)
        .await
        .expect("a part");
    let size = serde_json::to_vec(&answer).unwrap().len();
    assert!(size <= FRIEND_PART_BYTES, "{size}");
    assert!(answer.next_cursor.is_none() && answer.next_opinions_cursor.is_none());
    answer
}

fn ids(answer: &EvidenceOutput) -> Vec<&str> {
    answer.records.iter().map(|record| record.record_id.as_str()).collect()
}

/// A stored record, first received `age` seconds ago, with a response of
/// `response_len` bytes when that is not 0.
fn seed(exchange: &Exchange, subject: &str, age: u64, text_len: usize, response_len: usize) {
    seed_by(exchange, "did:key:zPublisher", subject, age, text_len, response_len);
}

fn seed_by(
    exchange: &Exchange,
    publisher: &str,
    subject: &str,
    age: u64,
    text_len: usize,
    response_len: usize,
) {
    let received = clock::now_secs() - age;
    let record_id = format!("rec_{age:04}");
    let deal = DealRecord {
        deal_key: format!("{age:04}{:060}", 0),
        publisher_did: publisher.to_string(),
        target: Target::Evidence,
    };
    let mut row = EvidenceRow {
        subject_did: subject.to_string(),
        publisher_did: publisher.to_string(),
        record_id: record_id.clone(),
        received_at_secs: received,
        first_received_at_secs: received,
        ..EvidenceRow::default()
    };
    let text = |id: &str, len: usize| {
        exchange.host.set_storage_row(TEXTS, id, &text_row("x".repeat(len), deal.key()));
    };
    text(&record_id, text_len);
    if response_len > 0 {
        let response_id = format!("res_{age:04}");
        text(&response_id, response_len);
        row.response_record_id = Some(response_id);
        row.response_for_record_id = Some(record_id.clone());
        row.response_received_at_secs = Some(received);
    }
    exchange.host.set_storage_row(ROWS, &deal.row_id(received), &row);
}

/// An exchange that knows one person as a member, and that person.
fn with_member(copies: usize) -> (Exchange, Party) {
    let publisher = Party::new();
    let exchange = Exchange::new();
    let authority = Identity::generate().unwrap();
    exchange.set_settings(members_only(&member_did(&authority)));
    seed_pairs(&exchange, &authority, &publisher.did, copies);
    (exchange, publisher)
}

#[tokio::test]
async fn a_large_response_is_left_out_and_the_membership_stays() {
    let (exchange, publisher) = with_member(1);
    seed_by(&exchange, &publisher.did, SUBJECT, 1, LARGE_RECORD, 200 * 1024);

    let answer = part(&exchange, ask(SUBJECT)).await;

    assert!(answer.truncated);
    let response = answer.records[0].response.as_ref().expect("the entry stays");
    assert_eq!((response.envelope.as_ref(), response.removed_at_secs), (None, None));
    assert_eq!(answer.memberships.len(), 1);
    assert!(answer.memberships_left_out.is_empty());
}

#[tokio::test]
async fn membership_data_that_does_not_fit_is_left_out_and_the_person_is_named() {
    let (exchange, publisher) = with_member(100);
    seed_by(&exchange, &publisher.did, SUBJECT, 1, LARGE_RECORD, 0);

    let ordinary = EvidenceInput { visited: Vec::new(), ..ask(SUBJECT) };
    let whole = read::evidence(&exchange.host, ordinary).await.expect("a page");
    let answer = part(&exchange, ask(SUBJECT)).await;

    assert!(!whole.memberships.is_empty(), "small enough to be given at all");
    assert!(answer.truncated);
    assert_eq!(ids(&answer), ["rec_0001"]);
    assert!(answer.memberships.is_empty());
    assert_eq!(answer.memberships_left_out, [publisher.did]);
}

#[tokio::test]
async fn membership_data_too_large_to_be_given_at_all_marks_the_part_as_cut() {
    let (exchange, publisher) = with_member(400);
    seed_by(&exchange, &publisher.did, SUBJECT, 1, 10, 0);

    let ordinary = EvidenceInput { visited: Vec::new(), ..ask(SUBJECT) };
    let whole = read::evidence(&exchange.host, ordinary).await.expect("a page");
    let answer = part(&exchange, ask(SUBJECT)).await;

    assert!(whole.memberships.is_empty(), "too large to be given at all");
    assert!(answer.truncated);
    assert_eq!(ids(&answer), ["rec_0001"]);
    assert_eq!(answer.memberships_left_out, [publisher.did]);
}

#[tokio::test]
async fn a_record_that_is_too_large_alone_is_skipped_and_the_next_one_is_there() {
    let exchange = Exchange::new();
    seed(&exchange, SUBJECT, 1, 200 * 1024, 0);
    seed(&exchange, SUBJECT, 2, 10, 0);

    let answer = part(&exchange, ask(SUBJECT)).await;

    assert!(answer.truncated);
    assert_eq!(ids(&answer), ["rec_0002"]);
    assert_eq!(answer.totals.records, 2);
}

#[tokio::test]
async fn the_totals_count_all_and_more_records_set_the_mark() {
    let exchange = Exchange::new();
    for age in 1..=5 {
        seed(&exchange, SUBJECT, age, 10, 0);
    }

    let all = part(&exchange, ask(SUBJECT)).await;
    let two = part(&exchange, EvidenceInput { limit: Some(2), ..ask(SUBJECT) }).await;

    assert!(!all.truncated);
    assert_eq!(all.records.len(), 5);
    assert!(two.truncated);
    assert_eq!(ids(&two), ["rec_0001", "rec_0002"]);
    assert_eq!(two.totals.records, 5);
}

/// A deal about `subject` with one commitment, which keeps its texts small.
async fn small_deal(exchange: &Exchange, subject: &Party) -> DealFixture {
    deal_with(exchange, subject, 1).await
}

/// A deal about `subject` with many commitments, which makes its texts large.
async fn large_deal(exchange: &Exchange, subject: &Party) -> DealFixture {
    deal_with(exchange, subject, 16).await
}

async fn deal_with(exchange: &Exchange, subject: &Party, commitments: usize) -> DealFixture {
    let owed = vec![(DealRole::QuoteAuthor, CommitmentKind::Fulfilment); commitments];
    let deal = DealFixture::between(Party::new(), subject.clone(), EXCHANGE, &owed, 1);
    exchange.listed(deal).await
}

/// An opinion of each party, and a new version of the quote author's. Gives the
/// record id of the version that stands.
async fn revised_opinion(exchange: &Exchange, deal: &DealFixture) -> String {
    let first = with_end(deal, DealRole::QuoteAuthor, Some(1));
    let other = with_end(deal, DealRole::Counterparty, Some(2));
    exchange.write_opinion(&first).await.expect("written");
    exchange.write_opinion(&other).await.expect("answered");
    let second = replacing(deal, DealRole::QuoteAuthor, Some(2), &first);
    exchange.write_opinion(&second).await.expect("revised");
    record_id_of(&second)
}

#[tokio::test]
async fn large_opinions_do_not_push_out_the_newest_record_and_keep_their_label() {
    let exchange = Exchange::new();
    let subject = Party::new();
    for _ in 0..3 {
        let deal = large_deal(&exchange, &subject).await;
        revised_opinion(&exchange, &deal).await;
    }
    // One large opinion leaves room for the record. With a small one beside it,
    // the opinions together do not.
    let deal = small_deal(&exchange, &subject).await;
    revised_opinion(&exchange, &deal).await;
    seed(&exchange, &subject.did, 1, LARGE_RECORD, 0);

    let answer = part(&exchange, ask(&subject.did)).await;

    assert!(answer.truncated);
    assert_eq!(ids(&answer), ["rec_0001"]);
    assert_eq!(answer.opinion_totals.opinions, 4);
    assert!(!answer.opinions.is_empty());
    assert!(answer.opinions.iter().all(|opinion| opinion.first.is_some()), "the label \"revised\"");
}

#[tokio::test]
async fn an_opinion_that_is_too_large_loses_the_text_of_its_first_version() {
    let exchange = Exchange::new();
    let subject = Party::new();
    let deal = large_deal(&exchange, &subject).await;
    let standing = revised_opinion(&exchange, &deal).await;

    let answer = part(&exchange, ask(&subject.did)).await;

    assert!(answer.truncated);
    let item = &answer.opinions[0];
    assert_eq!(item.record_id, standing);
    assert!(item.envelope.is_some());
    let first = item.first.as_ref().expect("the label \"revised\" stays");
    assert_eq!(first.envelope, None);
}
