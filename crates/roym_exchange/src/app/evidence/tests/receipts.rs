//! A write is stored first. The drive signs its receipt afterwards.

use syneroym_app_host::types::signing::SigningError;
use syneroym_roym_core::{reputation::check, testing::deal::record_id_of};

use super::{
    super::{publish, receipts, rows::ROWS},
    support::{EXCHANGE, Exchange, by_writer, code, input},
};

async fn first_answer(exchange: &Exchange, envelope: &str) -> String {
    code(&publish::publish(&exchange.host, input(envelope)).await.expect_err("no receipt yet"))
}

async fn drive(exchange: &Exchange) -> Vec<String> {
    let mut warnings = Vec::new();
    receipts::sign_pending(&exchange.host, u64::MAX, &mut warnings).await;
    warnings
}

#[tokio::test]
async fn a_new_record_is_listed_at_once_and_its_receipt_comes_after_the_drive() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    let envelope = by_writer(&deal, 3);

    assert_eq!(first_answer(&exchange, &envelope).await, "receipt-pending");
    assert!(exchange.rows().await.contains_key(&record_id_of(&envelope)), "{ROWS}");
    assert_eq!(first_answer(&exchange, &envelope).await, "receipt-pending");

    assert_eq!(drive(&exchange).await, Vec::<String>::new());
    let receipt = exchange.publish(&envelope).await.expect("signed now");
    let expect = check::ExpectedReceipt {
        record_id: &record_id_of(&envelope),
        exchange: EXCHANGE,
        issuer_did: &exchange.owner.did,
    };
    assert!(check::check_receipt(&receipt, &expect, u64::MAX / 2).is_ok());
    assert_eq!(exchange.publish(&envelope).await, Ok(receipt));
}

#[tokio::test]
async fn a_receipt_that_cannot_be_signed_waits_for_a_later_drive() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    let envelope = by_writer(&deal, 3);
    assert_eq!(first_answer(&exchange, &envelope).await, "receipt-pending");

    exchange.host.set_record_signer(|_, _, _| Err(SigningError::Internal("off".to_string())));
    assert_eq!(drive(&exchange).await.len(), 1);
    assert_eq!(first_answer(&exchange, &envelope).await, "receipt-pending");

    exchange.owner.install_on(&exchange.host);
    assert_eq!(drive(&exchange).await, Vec::<String>::new());
    assert!(exchange.publish(&envelope).await.is_ok());
}
