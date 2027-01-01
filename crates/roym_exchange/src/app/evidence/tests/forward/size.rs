//! The largest answer an exchange can give with its friends' parts.

use serde_json::json;
use syneroym_identity::Identity;
use syneroym_roym_core::{
    clock,
    deal::CommitmentKind,
    exchange::FRIEND_PART_BYTES,
    method::exchange::{
        MAX_FRIENDS,
        friends::PartOutcome,
        reputation::{EvidenceInput, EvidenceOutput},
    },
    reputation::records::Target,
    testing::deal::{DealFixture, Party},
    transaction::DealRole,
};

use super::{
    super::{
        super::{
            read,
            rows::{DealRecord, EvidenceRow, OPINIONS, ROWS, TEXTS},
        },
        limits::members_only,
        opinions::{replacing, with_end},
        support::{EXCHANGE, Exchange, by_writer, seed_pairs, text_row},
    },
    answers, friend_record, person,
};
use crate::app::status_cache::tests::member_did;

/// The largest texts that a deal with many commitments makes.
const RECORD: usize = 65_217;
const OPINION: usize = 61_682;
const RESPONSE: usize = 66_000;
const WITHDRAWAL: usize = 4_000;

/// `len` bytes that JSON escapes as it escapes a signed record.
fn like_a_record(real: &str, len: usize) -> String {
    real.repeat(len / real.len() + 1)[..len].to_string()
}

fn put_text(exchange: &Exchange, record_id: &str, real: &str, len: usize) {
    let row = text_row(like_a_record(real, len), "a-deal".to_string());
    exchange.host.set_storage_row(TEXTS, record_id, &row);
}

/// A record of `subject` with a response and a withdrawal, all of the largest
/// size.
fn largest_record(exchange: &Exchange, publisher: &str, subject: &str, real: &str) {
    let received = clock::now_secs() - 1;
    let deal = DealRecord {
        deal_key: format!("{:064}", 1),
        publisher_did: publisher.to_string(),
        target: Target::Evidence,
    };
    let row = EvidenceRow {
        subject_did: subject.to_string(),
        publisher_did: publisher.to_string(),
        record_id: "rec_large".to_string(),
        received_at_secs: received,
        first_received_at_secs: received,
        response_record_id: Some("rec_response".to_string()),
        response_for_record_id: Some("rec_large".to_string()),
        response_received_at_secs: Some(received),
        withdrawal_record_id: Some("rec_withdrawal".to_string()),
        withdrawal_for_record_id: Some("rec_large".to_string()),
        withdrawal_received_at_secs: Some(received),
        ..EvidenceRow::default()
    };
    exchange.host.set_storage_row(ROWS, &deal.row_id(received), &row);
    put_text(exchange, "rec_large", real, RECORD);
    put_text(exchange, "rec_response", real, RESPONSE);
    put_text(exchange, "rec_withdrawal", real, WITHDRAWAL);
}

/// A revised opinion about the counterparty of `deal`, with a response and a
/// withdrawal, all of the largest size.
async fn largest_opinion(exchange: &Exchange, deal: &DealFixture, real: &str) {
    let first = with_end(deal, DealRole::QuoteAuthor, Some(1));
    let other = with_end(deal, DealRole::Counterparty, Some(2));
    exchange.write_opinion(&first).await.expect("written");
    exchange.write_opinion(&other).await.expect("answered");
    let second = replacing(deal, DealRole::QuoteAuthor, Some(2), &first);
    exchange.write_opinion(&second).await.expect("revised");
    for (id, mut row) in exchange.opinions().await {
        if row.publisher_did != deal.author.did {
            continue;
        }
        row.response_record_id = Some("op_response".to_string());
        row.response_for_record_id = Some(row.record_id.clone());
        row.withdrawal_record_id = Some("op_withdrawal".to_string());
        row.withdrawal_for_record_id = Some(row.record_id.clone());
        put_text(exchange, &row.record_id, real, OPINION);
        put_text(exchange, row.first_record_id.as_deref().expect("a first"), real, OPINION);
        put_text(exchange, "op_response", real, RESPONSE);
        put_text(exchange, "op_withdrawal", real, WITHDRAWAL);
        exchange.host.set_storage_row(OPINIONS, &id, &row);
    }
}

/// A part that fills the whole answer a friend may send.
fn full_part(real: &str) -> EvidenceOutput {
    let cap = FRIEND_PART_BYTES + 2_048;
    let mut len = cap;
    loop {
        let record = friend_record("rec_friend", like_a_record(real, len));
        let part = EvidenceOutput { records: vec![record], ..EvidenceOutput::default() };
        if serde_json::to_vec(&json!({ "result": part })).unwrap().len() <= cap {
            return part;
        }
        len -= 256;
    }
}

#[tokio::test]
async fn the_largest_answer_with_four_full_parts_stays_under_one_mebibyte() {
    let friends: Vec<String> = (0..MAX_FRIENDS).map(|n| format!("did:key:zFriend{n}")).collect();
    let addresses: Vec<&str> = friends.iter().map(String::as_str).collect();
    let exchange = person(&addresses);
    let subject = Party::new();
    let owed = [(DealRole::QuoteAuthor, CommitmentKind::Fulfilment); 16];
    let deal = DealFixture::between(Party::new(), subject.clone(), EXCHANGE, &owed, 1);
    let deal = exchange.listed(deal).await;
    let real = by_writer(&deal, 1);
    let publisher = Party::new();
    largest_record(&exchange, &publisher.did, &subject.did, &real);
    largest_opinion(&exchange, &deal, &real).await;
    // Only after the writes, which members alone may make from then on.
    let authority = Identity::generate().unwrap();
    let mut settings = members_only(&member_did(&authority));
    settings["friends"] =
        addresses.iter().map(|address| json!({ "address": address, "label": "" })).collect();
    settings["max_hops"] = json!(1);
    exchange.set_settings(settings);
    for author in [&publisher.did, &deal.author.did] {
        seed_pairs(&exchange, &authority, author, 130);
    }
    for friend in &addresses {
        answers(&exchange.host, friend, &full_part(&real));
    }

    let input = EvidenceInput {
        subject_did: subject.did.clone(),
        hops: Some(1),
        ..EvidenceInput::default()
    };
    let answer = read::evidence_at(&exchange.host, input, clock::now_secs() + 8 * 86_400)
        .await
        .expect("an answer");

    let size = serde_json::to_vec(&answer).unwrap().len();
    println!("the whole answer is {size} bytes");
    assert_eq!((answer.records.len(), answer.opinions.len()), (1, 1));
    assert_eq!(answer.memberships.len(), 2, "both authors: {:?}", answer.memberships_left_out);
    assert!(answer.parts.iter().all(|part| part.outcome == PartOutcome::Ok));
    assert_eq!(answer.parts.len(), MAX_FRIENDS);
    assert!(size < 1024 * 1024, "{size}");
}
