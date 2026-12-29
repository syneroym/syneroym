//! What `exchange.evidence` answers.

use std::collections::HashSet;

use syneroym_app_host::AppDataLayer;
use syneroym_identity::Identity;
use syneroym_roym_core::{
    browse::MAX_ANSWER_BYTES,
    clock,
    method::exchange::reputation::{EvidenceInput, EvidenceOutput, EvidenceTotals},
    reputation::records::{Target, WithdrawalLabel},
    testing::deal::{ResponseOptions, record_id_of},
    transaction::DealRole,
};

use super::{
    super::{
        read,
        rows::{DealRecord, EvidenceRow, REMOVED_SIGNERS, ROWS, RemovedSigner, TEXTS},
    },
    limits::{members_only, seed_member},
    support::{Exchange, by_writer, code, text_row},
};
use crate::app::{SETTINGS, SETTINGS_KEY, status_cache::tests::member_did};

const SUBJECT: &str = "did:key:zSubject";

fn ask(subject: &str) -> EvidenceInput {
    EvidenceInput { subject_did: subject.to_string(), ..EvidenceInput::default() }
}

async fn page(exchange: &Exchange, input: EvidenceInput) -> EvidenceOutput {
    read::evidence(&exchange.host, input).await.expect("a page")
}

/// A stored record of `SUBJECT`, first received `age` seconds ago.
fn seed(exchange: &Exchange, age: u64, text_len: usize, change: impl FnOnce(&mut EvidenceRow)) {
    let received = clock::now_secs() - age;
    let record_id = format!("rec_{age:04}");
    let deal = DealRecord {
        deal_key: format!("{age:04}{:060}", 0),
        publisher_did: "did:key:zPublisher".to_string(),
        target: Target::Evidence,
    };
    let mut row = EvidenceRow {
        subject_did: SUBJECT.to_string(),
        publisher_did: deal.publisher_did.clone(),
        record_id: record_id.clone(),
        received_at_secs: received,
        first_received_at_secs: received,
        ..EvidenceRow::default()
    };
    change(&mut row);
    exchange.host.set_storage_row(ROWS, &deal.row_id(received), &row);
    let text = text_row("x".repeat(text_len), deal.key());
    exchange.host.set_storage_row(TEXTS, &record_id, &text);
}

/// The record ids of every page, in order.
async fn all_pages(exchange: &Exchange, limit: u32) -> (usize, Vec<String>) {
    let mut input = EvidenceInput { limit: Some(limit), ..ask(SUBJECT) };
    let (mut pages, mut ids) = (0, Vec::new());
    loop {
        let answer = page(exchange, input.clone()).await;
        assert!(serde_json::to_vec(&answer).unwrap().len() <= MAX_ANSWER_BYTES);
        pages += 1;
        ids.extend(answer.records.into_iter().map(|record| record.record_id));
        match answer.next_cursor {
            Some(cursor) => input.cursor = Some(cursor),
            None => return (pages, ids),
        }
    }
}

#[tokio::test]
async fn pages_go_from_the_newest_record_to_the_oldest() {
    let exchange = Exchange::new();
    for age in [300, 10, 200, 40, 100] {
        seed(&exchange, age, 10, |_| {});
    }

    let (pages, ids) = all_pages(&exchange, 2).await;

    assert_eq!(pages, 3);
    assert_eq!(ids, ["rec_0010", "rec_0040", "rec_0100", "rec_0200", "rec_0300"]);
}

#[tokio::test]
async fn a_page_stops_before_the_answer_is_too_large_and_loses_nothing() {
    let exchange = Exchange::new();
    for age in 1..=20 {
        seed(&exchange, age, 100 * 1024, |_| {});
    }

    let (pages, ids) = all_pages(&exchange, 20).await;

    assert!(pages > 2, "{pages}");
    assert_eq!(ids.len(), 20);
    assert_eq!(ids.iter().collect::<HashSet<_>>().len(), 20);
}

#[tokio::test]
async fn the_totals_count_every_record_that_was_not_removed() {
    let exchange = Exchange::new();
    seed(&exchange, 1, 1, |_| {});
    seed(&exchange, 2, 1, |row| row.withdrawn = 1);
    seed(&exchange, 3, 1, |row| (row.withdrawn, row.with_not_received) = (1, 1));
    seed(&exchange, 4, 1, |row| (row.removed, row.withdrawn) = (1, 1));

    let answer = page(&exchange, EvidenceInput { limit: Some(1), ..ask(SUBJECT) }).await;

    assert_eq!(answer.totals, EvidenceTotals { records: 3, withdrawn: 2, with_not_received: 1 });
}

#[tokio::test]
async fn a_record_comes_with_its_response_its_withdrawal_and_the_membership() {
    let exchange = Exchange::new();
    let authority = Identity::generate().unwrap();
    exchange.set_settings(members_only(&member_did(&authority)));
    let deal = exchange.deal().await;
    seed_member(&exchange, &authority, &deal.author.did);
    let evidence = by_writer(&deal, 1);
    let response = deal.response(DealRole::Counterparty, ResponseOptions::default());
    let withdrawal = deal.withdrawal(DealRole::QuoteAuthor, WithdrawalLabel::Forgiven);
    exchange.publish(&evidence).await.unwrap();
    exchange.respond(&response).await.unwrap();
    exchange.withdraw(&withdrawal).await.unwrap();

    let answer = page(&exchange, ask(&deal.counterparty.did)).await;

    let record = &answer.records[0];
    assert_eq!(record.record_id, record_id_of(&evidence));
    assert_eq!(record.envelope.as_deref(), Some(evidence.as_str()));
    let added = record.response.as_ref().unwrap();
    assert_eq!(added.envelope.as_deref(), Some(response.as_str()));
    assert_eq!(added.for_record_id, record.record_id);
    let taken_back = record.withdrawal.as_ref().unwrap();
    assert_eq!(taken_back.envelope.as_deref(), Some(withdrawal.as_str()));
    assert_eq!(answer.memberships.len(), 1);
    assert_eq!(answer.memberships[0].member_did, deal.author.did);
    assert_eq!(answer.totals.withdrawn, 1);
}

#[tokio::test]
async fn a_publisher_the_owner_removed_keeps_its_place_and_loses_its_text() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    let response = deal.response(DealRole::Counterparty, ResponseOptions::default());
    exchange.publish(&by_writer(&deal, 1)).await.unwrap();
    exchange.respond(&response).await.unwrap();
    let marker = RemovedSigner { removed_at_secs: 7, pending: 1 };
    exchange.host.set_storage_row(REMOVED_SIGNERS, &deal.author.did, &marker);

    let answer = page(&exchange, ask(&deal.counterparty.did)).await;

    let record = &answer.records[0];
    assert_eq!((record.envelope.as_ref(), record.removed_at_secs), (None, Some(7)));
    let added = record.response.as_ref().unwrap();
    assert_eq!(added.envelope.as_deref(), Some(response.as_str()), "the subject's own words");
    assert!(answer.memberships.is_empty(), "a publisher with no credential");
}

#[tokio::test]
async fn a_subject_with_nothing_and_a_node_with_no_settings() {
    let refused = read::evidence(&Exchange::new().host, ask("")).await.unwrap_err();
    assert_eq!(code(&refused), "subject-required");

    let exchange = Exchange::new();

    let answer = page(&exchange, ask("did:key:zNobody")).await;

    assert!(answer.records.is_empty() && answer.memberships.is_empty());
    assert_eq!(answer.totals, EvidenceTotals::default());
    assert_eq!(answer.next_cursor, None);

    AppDataLayer::delete(&exchange.host, SETTINGS.to_string(), SETTINGS_KEY.to_string())
        .await
        .unwrap();
    let refused = read::evidence(&exchange.host, ask(SUBJECT)).await.unwrap_err();
    assert_eq!(code(&refused), "no-exchange");
}
