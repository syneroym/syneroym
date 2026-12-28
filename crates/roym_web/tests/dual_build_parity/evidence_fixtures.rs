//! An exchange that takes evidence, and deals whose home it is.

use serde_json::{Value, json};
use syneroym_roym_core::{
    deal::CommitmentKind,
    services,
    testing::deal::{DealFixture, Party, record_id_of},
    transaction::DealRole,
};

use super::{
    fixtures::{both_rpc, drive_exchange, enrol_signing, env, publish_signed_offering},
    fixtures_status::seed_service_rows,
    helpers::{Harness, did_for_service, owner_identity},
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

/// The row of a formed deal in which this node's owner has `owner`, with this
/// node's exchange as its home. The quote author gives the one piece of work.
pub(crate) async fn hold_formed_deal(h: &Harness, owner: DealRole) -> String {
    seed_formed_deal(h, owner).await.agreement
}

/// The same deal, in which the quote author has said that the work is done and
/// this node's owner has not. So the owner may say it did not receive it.
pub(crate) async fn hold_claimed_deal(h: &Harness) -> String {
    let deal = seed_formed_deal(h, DealRole::Counterparty).await;
    let row = json!({
        "agreement": deal.agreement,
        "commitment_id": deal.commitment_id(0),
        "conversation": "conv_1",
        "quote_author": held(&deal.claim(0), &deal.author.did),
        "updated_at_secs": DealFixture::now(),
    });
    let id = format!("{}:{}", deal.agreement, deal.commitment_id(0));
    seed_on_both(h, "fulfilments", id, &row).await;
    deal.agreement
}

/// A signed half as the node keeps it.
fn held(envelope: &str, issuer: &str) -> Value {
    json!({
        "envelope": envelope, "record_id": record_id_of(envelope),
        "issuer": issuer, "issued_at_secs": DealFixture::now(),
    })
}

async fn seed_on_both(h: &Harness, collection: &str, id: String, row: &Value) {
    let rows = vec![(id, serde_json::to_vec(row).unwrap())];
    for wasm in [true, false] {
        seed_service_rows(h, wasm, "transaction", collection, &rows).await;
    }
}

async fn seed_formed_deal(h: &Harness, owner: DealRole) -> DealFixture {
    // The service makes its collections on its first call.
    both_rpc(h, "transaction.drive", json!({})).await;
    let mut terms = Value::Null;
    let (mine, theirs) = (Party::of(&owner_identity()), Party::new());
    let (author, counterparty) = match owner {
        DealRole::QuoteAuthor => (mine, theirs),
        DealRole::Counterparty => (theirs, mine),
    };
    let deal = DealFixture::with_terms(
        author,
        counterparty,
        &did_for_service(services::EXCHANGE.name),
        &[(DealRole::QuoteAuthor, CommitmentKind::Fulfilment)],
        1,
        |t| terms = serde_json::to_value(t).unwrap(),
    );
    let half = |role| held(&deal.half(role), &deal.party(role).did);
    let row = json!({
        "quote_record_id": deal.agreement,
        "quote_id": "quote_1",
        "conversation": "conv_1",
        "counterparty_did": deal.counterparty.did,
        "quote_author_did": deal.author.did,
        "terms": terms,
        "counterparty": half(DealRole::Counterparty),
        "quote_author": half(DealRole::QuoteAuthor),
        "updated_at_secs": DealFixture::now(),
    });
    seed_on_both(h, "agreements", deal.agreement.clone(), &row).await;
    deal
}
