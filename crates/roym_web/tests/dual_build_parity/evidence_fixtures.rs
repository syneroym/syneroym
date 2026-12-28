//! An exchange that takes evidence, and a deal whose home it is.

use serde_json::{Value, json};
use syneroym_roym_core::{
    deal::CommitmentKind, services, testing::deal::DealFixture, transaction::DealRole,
};

use super::{
    fixtures::{both_rpc, drive_exchange, enrol_signing, env, publish_signed_offering},
    helpers::{Harness, did_for_service},
};

/// One piece of work from each party, at an exchange that can sign its
/// receipts and holds an offering of the writer.
pub(crate) async fn listed_deal(h: &Harness) -> DealFixture {
    let settings = json!({
        "name": "Guild",
        "rules": "r",
        "area": [],
        "categories": ["gardening"],
        "support_contact": "s@example.org",
        "dispute_path": "d",
        "retention_secs": 2_592_000,
        "policy": { "mode": "open" },
    });
    let (w, n) = both_rpc(h, "exchange.set-settings", settings).await;
    assert!(w["result"].is_object() && n["result"].is_object(), "{w} {n}");
    enrol_signing(h, "exchange").await;
    let deal = DealFixture::new(
        &did_for_service(services::EXCHANGE.name),
        &[
            (DealRole::QuoteAuthor, CommitmentKind::Fulfilment),
            (DealRole::Counterparty, CommitmentKind::Fulfilment),
        ],
    );
    let (w, n) = publish_signed_offering(h, &deal.author.offering("repairs")).await;
    assert!(w["result"]["intent_id"].is_string(), "publish failed: {w}");
    assert!(n["result"]["intent_id"].is_string(), "publish failed: {n}");
    deal
}

/// A write from another node, on both builds. A new record waits for its
/// receipt, so this runs the drive and sends again, as a sender does.
pub(crate) async fn write(h: &Harness, method: &str, envelope: &str) -> (Value, Value) {
    let call = env(method, json!({ "envelope": envelope }));
    let (w, n) = h.wire_invoke(services::EXCHANGE, &call).await;
    if w["error"]["data"]["code"] != "receipt-pending" {
        return (w, n);
    }
    assert_eq!(n["error"]["data"]["code"], "receipt-pending", "native: {n}");
    drive_exchange(h).await;
    h.wire_invoke(services::EXCHANGE, &call).await
}
