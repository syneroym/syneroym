//! The answers of the evidence methods that the Hub reaches.

use serde_json::json;
use syneroym_roym_core::{
    reputation::records::WithdrawalLabel,
    testing::deal::{EvidenceOptions, ResponseOptions},
    transaction::DealRole,
};

use super::{
    evidence_fixtures::{listed_deal, write},
    helpers::harness,
    shapes::{assert_shape, rpc},
};

#[tokio::test]
async fn evidence_shapes() {
    let h = harness().await;
    let deal = listed_deal(&h).await;

    let empty = rpc(&h, "exchange.evidence", json!({ "subject_did": deal.counterparty.did })).await;
    assert_shape("exchange_evidence_empty", &empty);

    let evidence = deal.evidence(DealRole::Counterparty, EvidenceOptions::default());
    let response = deal.response(DealRole::QuoteAuthor, ResponseOptions::default());
    let withdrawal = deal.withdrawal(DealRole::Counterparty, WithdrawalLabel::Forgiven);
    for (method, envelope) in [
        ("exchange.publish-evidence", &evidence),
        ("exchange.respond", &response),
        ("exchange.withdraw", &withdrawal),
    ] {
        let (_, native) = write(&h, method, envelope).await;
        assert!(native["result"]["receipt"].is_string(), "{method}: {native}");
    }

    let found = rpc(&h, "exchange.evidence", json!({ "subject_did": deal.author.did })).await;
    assert_shape("exchange_evidence_with_record", &found);

    let export = rpc(&h, "exchange.export-evidence", json!({})).await;
    assert_shape("exchange_export_evidence", &export);
    let import = rpc(&h, "exchange.import-evidence", json!({ "bundle": export["bundle"] })).await;
    assert_shape("exchange_import_evidence", &import);

    let removed =
        rpc(&h, "exchange.remove-signer", json!({ "signer_dids": [deal.counterparty.did] })).await;
    assert_shape("exchange_remove_signer", &removed);
}
