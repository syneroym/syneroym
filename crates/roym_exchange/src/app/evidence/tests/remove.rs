//! `exchange.remove-signer` and retention: what is hidden at once, what the
//! drive deletes, and how long a marker stays.

use syneroym_roym_core::{
    clock,
    exchange::MAX_RETENTION_SECS,
    method::exchange::reputation::{
        CounterpartySetsInput, EvidenceInput, EvidenceTotals, RemoveSignerInput, RemoveSignerOutput,
    },
    reputation::records::WithdrawalLabel,
    testing::deal::{DealFixture, ResponseOptions, record_id_of},
    transaction::DealRole,
};

use super::{
    super::{
        publishers, read, remove, retention,
        rows::{EvidenceRow, KEYS, KeyRow, PUBLISHERS, ROWS, TEXTS},
        sets,
    },
    support::{Exchange, by_writer, code, text_row},
};
use crate::app::synorg;

const RETENTION: u64 = 2_592_000;

async fn remove_signers(exchange: &Exchange, dids: &[&str]) -> RemoveSignerOutput {
    let signer_dids = dids.iter().map(|did| (*did).to_string()).collect();
    remove::remove_signer(&exchange.host, RemoveSignerInput { signer_dids }).await.unwrap()
}

/// One pass of the drive over what is left to delete.
async fn drive(exchange: &Exchange) -> bool {
    let settings = synorg::load_settings(&exchange.host).await.unwrap().unwrap();
    let mut warnings = Vec::new();
    let deadline_ms = clock::now_ms().max(0) as u64 + 60_000;
    let more = retention::run(&exchange.host, &settings, deadline_ms, &mut warnings).await;
    assert_eq!(warnings, Vec::<String>::new());
    more
}

fn answer_of(deal: &DealFixture) -> String {
    deal.response(DealRole::Counterparty, ResponseOptions::default())
}

#[tokio::test]
async fn a_removed_signer_is_hidden_at_once_and_writes_nothing_more() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    let evidence = by_writer(&deal, 1);
    exchange.publish(&evidence).await.unwrap();
    let withdrawal = deal.withdrawal(DealRole::QuoteAuthor, WithdrawalLabel::Forgiven);
    exchange.withdraw(&withdrawal).await.unwrap();
    exchange.respond(&answer_of(&deal)).await.unwrap();

    let out = remove_signers(&exchange, &[&deal.author.did]).await;

    assert_eq!(out, RemoveSignerOutput { marked: 1, cleared: 1, more: false });
    assert_eq!(exchange.count(TEXTS).await, 1, "the response of the other party stays");
    let ask =
        EvidenceInput { subject_did: deal.counterparty.did.clone(), ..EvidenceInput::default() };
    let page = read::evidence(&exchange.host, ask).await.unwrap();
    let record = &page.records[0];
    assert!(record.removed_at_secs.is_some() && record.envelope.is_none());
    assert!(record.withdrawal.as_ref().is_some_and(|w| w.envelope.is_none()));
    assert!(record.response.as_ref().is_some_and(|r| r.envelope.is_some()));
    assert_eq!(page.totals, EvidenceTotals::default());

    assert_eq!(exchange.publish(&evidence).await.unwrap_err(), "signer-removed");
    assert_eq!(exchange.withdraw(&withdrawal).await.unwrap_err(), "signer-removed");
    assert_eq!(exchange.respond(&answer_of(&deal)).await.unwrap_err(), "already-removed");
    let again = remove_signers(&exchange, &[&deal.author.did]).await;
    assert_eq!(again, RemoveSignerOutput { marked: 0, cleared: 0, more: false });
}

#[tokio::test]
async fn removing_the_subject_takes_only_its_response() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    let evidence = by_writer(&deal, 1);
    exchange.publish(&evidence).await.unwrap();
    exchange.respond(&answer_of(&deal)).await.unwrap();

    let out = remove_signers(&exchange, &[&deal.counterparty.did]).await;

    assert_eq!(out, RemoveSignerOutput { marked: 1, cleared: 1, more: false });
    let row = exchange.rows().await[&record_id_of(&evidence)].clone();
    assert_eq!((row.removed, row.response_removed), (0, 1));
    assert_eq!(exchange.count(TEXTS).await, 1);
    let ask =
        EvidenceInput { subject_did: deal.counterparty.did.clone(), ..EvidenceInput::default() };
    let page = read::evidence(&exchange.host, ask).await.unwrap();
    let response = page.records[0].response.as_ref().expect("the marker of the response");
    assert!(response.removed_at_secs.is_some() && response.envelope.is_none());
    assert_eq!(response.record_id, record_id_of(&answer_of(&deal)));
    assert!(page.records[0].envelope.is_some());
    assert!(!drive(&exchange).await, "a cleared response is not found again");
    assert_eq!(exchange.respond(&answer_of(&deal)).await.unwrap_err(), "signer-removed");
}

fn seed(exchange: &Exchange, n: u32, first_received_at_secs: u64) {
    let record_id = format!("rec_{n:04}");
    let row = EvidenceRow {
        subject_did: "did:key:zSubject".to_string(),
        publisher_did: "did:key:zFlood".to_string(),
        key: format!("key{n:04}"),
        record_id: record_id.clone(),
        first_received_at_secs,
        ..EvidenceRow::default()
    };
    exchange.host.set_storage_row(ROWS, &format!("row{n:04}"), &row);
    let text = text_row("x".to_string(), row.key);
    exchange.host.set_storage_row(TEXTS, &record_id, &text);
}

#[tokio::test]
async fn many_records_are_cleared_over_several_drives() {
    let exchange = Exchange::new();
    for n in 0..450 {
        seed(&exchange, n, clock::now_secs());
    }
    let ask = CounterpartySetsInput { dids: vec!["did:key:zSubject".to_string()] };
    let before = sets::counterparty_sets(&exchange.host, ask.clone()).await.unwrap();
    assert_eq!(before.sets[0].total, 1);

    let out = remove_signers(&exchange, &["did:key:zFlood"]).await;
    assert_eq!(out, RemoveSignerOutput { marked: 1, cleared: 200, more: true });
    assert!(drive(&exchange).await);
    assert!(!drive(&exchange).await);

    assert_eq!(exchange.count(TEXTS).await, 0);
    let rows = exchange.stored::<EvidenceRow>(ROWS).await;
    assert!(rows.values().all(|row| row.removed == 1) && rows.len() == 450);
    let after = sets::counterparty_sets(&exchange.host, ask).await.unwrap();
    assert_eq!(after.sets[0].total, 0);
}

#[tokio::test]
async fn clearing_starts_no_row_after_the_time_limit() {
    let exchange = Exchange::new();
    for n in 0..250 {
        seed(&exchange, n, clock::now_secs());
    }
    remove_signers(&exchange, &["did:key:zFlood"]).await;
    let settings = synorg::load_settings(&exchange.host).await.unwrap().unwrap();
    let mut warnings = Vec::new();

    assert!(retention::run(&exchange.host, &settings, 0, &mut warnings).await);

    assert_eq!(exchange.count(TEXTS).await, 50);
    assert!(!drive(&exchange).await);
    assert_eq!(exchange.count(TEXTS).await, 0);
}

#[tokio::test]
async fn an_empty_did_is_refused_with_its_code() {
    let exchange = Exchange::new();
    let ask = RemoveSignerInput { signer_dids: vec![String::new()] };

    let refused = remove::remove_signer(&exchange.host, ask).await.unwrap_err();

    assert_eq!(code(&refused), "empty-did");
}

/// Makes the one list row as old as `age`.
async fn age_row(exchange: &Exchange, age: u64) {
    let (row_id, mut row) =
        exchange.stored::<EvidenceRow>(ROWS).await.into_iter().next().expect("a row");
    row.first_received_at_secs = clock::now_secs() - age;
    exchange.host.set_storage_row(ROWS, &row_id, &row);
}

#[tokio::test]
async fn retention_removes_a_record_with_all_that_was_added_to_it() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    let evidence = by_writer(&deal, 1);
    let withdrawal = deal.withdrawal(DealRole::QuoteAuthor, WithdrawalLabel::Forgiven);
    exchange.publish(&evidence).await.unwrap();

    age_row(&exchange, RETENTION - 100).await;
    exchange.respond(&answer_of(&deal)).await.unwrap();
    exchange.withdraw(&withdrawal).await.unwrap();
    drive(&exchange).await;
    assert_eq!(exchange.count(ROWS).await, 1, "not yet old enough");

    // A response and a withdrawal do not extend the time.
    age_row(&exchange, RETENTION).await;
    drive(&exchange).await;

    assert_eq!(exchange.count(ROWS).await, 0);
    assert_eq!(exchange.count(TEXTS).await, 0);
    let keys = exchange.stored::<KeyRow>(KEYS).await;
    assert_eq!(keys.len(), 1, "one marker");
    assert!(keys.values().all(|key| key.removed_at_secs.is_some()));
    for refused in [
        exchange.publish(&evidence).await,
        exchange.respond(&answer_of(&deal)).await,
        exchange.withdraw(&withdrawal).await,
    ] {
        assert_eq!(refused.unwrap_err(), "already-removed");
    }
}

#[tokio::test]
async fn markers_and_publishers_are_forgotten_after_the_longest_retention() {
    let exchange = Exchange::new();
    let old = clock::now_secs() - MAX_RETENTION_SECS - 1;
    let young = old + 1_000;
    for (name, at) in [("old", old), ("young", young)] {
        let key = KeyRow {
            record_id: name.to_string(),
            key: name.to_string(),
            row_id: name.to_string(),
            removed_at_secs: Some(at),
        };
        exchange.host.set_storage_row(KEYS, name, &key);
        publishers::note(&exchange.host, name, at).await;
    }

    drive(&exchange).await;

    assert_eq!(exchange.stored::<KeyRow>(KEYS).await.into_keys().collect::<Vec<_>>(), ["young"]);
    let publishers = exchange.stored::<serde_json::Value>(PUBLISHERS).await;
    assert_eq!(publishers.into_keys().collect::<Vec<_>>(), ["young"]);
}
