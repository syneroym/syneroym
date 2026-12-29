//! A final proof ends a party's time to write and stores nothing else.

use syneroym_app_host::AppDataLayer;
use syneroym_roym_core::{
    deal::transition::CommitmentState,
    method::exchange::reputation::RemoveSignerInput,
    record::{Envelope, RecordDraft},
    signing::{CERTIFICATE_ID, CERTIFICATES},
    testing::deal::{DealFixture, Party, record_id_of},
    transaction::DealRole,
};

use super::{
    super::{
        remove, report_final,
        rows::{DEAL_TIMES, KEYS, TEXTS},
        times::TimesRow,
    },
    support::{Exchange, by_writer, input},
};

const AUTHOR: DealRole = DealRole::QuoteAuthor;
const OTHER: DealRole = DealRole::Counterparty;

fn proof(deal: &DealFixture, signer: DealRole) -> String {
    deal.final_proof(signer, deal.snapshot(3, &deal.all(CommitmentState::Fulfilled)))
}

/// A deal that the exchange holds a record about.
async fn known() -> (Exchange, DealFixture) {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    exchange.publish(&by_writer(&deal, 1)).await.unwrap();
    (exchange, deal)
}

async fn times(exchange: &Exchange) -> TimesRow {
    exchange.stored::<TimesRow>(DEAL_TIMES).await.into_values().next().expect("one deal")
}

#[tokio::test]
async fn a_deal_that_is_not_here_stores_nothing() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;

    let refused = exchange.report_final(&proof(&deal, AUTHOR)).await;

    assert_eq!(refused.unwrap_err(), "agreement-unknown");
    assert_eq!(exchange.count(DEAL_TIMES).await, 0);
}

#[tokio::test]
async fn a_report_keeps_times_and_a_receipt_and_no_proof() {
    let (exchange, deal) = known().await;
    let (texts, keys) = (exchange.count(TEXTS).await, exchange.count(KEYS).await);
    let report = proof(&deal, AUTHOR);

    let receipt = exchange.report_final(&report).await.unwrap();

    let row = times(&exchange).await;
    let slot = row.quote_author_final_proof.expect("the slot");
    assert_eq!((slot.record_id, slot.receipt), (record_id_of(&report), receipt));
    assert_eq!(row.quote_author_unsigned, 0);
    assert!(row.quote_author_final_at_secs.is_some() && row.final_signed_at_secs.is_some());
    assert_eq!((exchange.count(TEXTS).await, exchange.count(KEYS).await), (texts, keys));
    let stored = exchange.stored::<serde_json::Value>(DEAL_TIMES).await;
    assert!(!stored.values().any(|row| row.to_string().contains("presentation")));
}

#[tokio::test]
async fn a_second_report_of_a_party_gets_the_first_receipt() {
    let (exchange, deal) = known().await;
    let first = proof(&deal, AUTHOR);
    let receipt = exchange.report_final(&first).await.unwrap();
    let before = times(&exchange).await;

    let second = deal.final_proof(AUTHOR, deal.snapshot(4, &deal.all(CommitmentState::Failed)));
    let answered =
        report_final::report_final(&exchange.host, input(&second)).await.expect("answered");

    assert_eq!(answered.receipt, receipt);
    assert_eq!(times(&exchange).await, before);
}

#[tokio::test]
async fn an_exchange_that_cannot_sign_stores_no_report() {
    let (exchange, deal) = known().await;
    let before = times(&exchange).await;
    AppDataLayer::delete(&exchange.host, CERTIFICATES.to_string(), CERTIFICATE_ID.to_string())
        .await
        .unwrap();

    let refused = exchange.report_final(&proof(&deal, AUTHOR)).await;

    assert_eq!(refused.unwrap_err(), "signing-not-enrolled");
    assert_eq!(times(&exchange).await, before);
}

#[tokio::test]
async fn a_removed_signer_may_still_report_the_end() {
    let (exchange, deal) = known().await;
    let input = RemoveSignerInput { signer_dids: vec![deal.counterparty.did.clone()] };
    remove::remove_signer(&exchange.host, input).await.expect("removed");

    exchange.report_final(&proof(&deal, OTHER)).await.expect("accepted");

    assert!(times(&exchange).await.counterparty_final_at_secs.is_some());
}

#[tokio::test]
async fn a_report_counts_for_the_writer_whoever_sends_it() {
    let (exchange, deal) = known().await;
    exchange.report_final(&proof(&deal, OTHER)).await.unwrap();
    let row = times(&exchange).await;
    assert!(row.quote_author_final_at_secs.is_some() && row.counterparty_final_at_secs.is_some());

    let (exchange, deal) = known().await;
    exchange.report_final(&proof(&deal, AUTHOR)).await.unwrap();
    let row = times(&exchange).await;
    assert!(row.quote_author_final_at_secs.is_some());
    assert_eq!(row.counterparty_final_at_secs, None, "the writer cannot end their time");
}

#[tokio::test]
async fn a_report_that_is_not_complete_or_not_from_the_deal_is_refused() {
    let (exchange, deal) = known().await;
    let open = deal.final_proof(AUTHOR, deal.snapshot(3, &deal.all(CommitmentState::Claimed)));
    assert_eq!(exchange.report_final(&open).await.unwrap_err(), "snapshot-incomplete");

    let envelope = Envelope::from_json(&proof(&deal, AUTHOR)).unwrap();
    let stranger = Party::new();
    let taken = stranger.sign_draft(RecordDraft {
        version: envelope.version,
        record_type: envelope.record_type,
        subject: stranger.did.clone(),
        payload: envelope.payload,
        expires_at_secs: None,
        supersedes: None,
    });
    assert_eq!(exchange.report_final(&taken).await.unwrap_err(), "not-a-party");
}
