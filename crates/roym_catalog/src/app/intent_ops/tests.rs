//! The catalog method `obligation.can-issue` reads.

use serde_json::json;
use syneroym_roym_core::{
    intent::{IntentKind, IntentStatus},
    method::NoParams,
    record::{Envelope, RecordDraft},
    testing::TestHost,
};

use super::*;

fn store_offer(host: &TestHost, id: &str, status: IntentStatus, currency: Option<&str>) {
    let mut payload = json!({ "intent_id": id, "title": id, "kind": "offer" });
    if let Some(currency) = currency {
        payload["price"] = json!({ "currency": currency, "model": "fixed", "amount_minor": 100 });
    }
    let draft = RecordDraft {
        version: 1,
        record_type: "intent".to_string(),
        subject: id.to_string(),
        payload,
        expires_at_secs: None,
        supersedes: None,
    };
    let (env, _bytes) = Envelope::unsigned(draft, "did:key:zIssuer".to_string(), None, 1).unwrap();
    host.set_storage_row(
        INTENTS,
        id,
        &json!({
            "envelope": env.to_json().unwrap(),
            "record_id": "rec_x",
            "intent_id": id,
            "kind": IntentKind::Offer,
            "slug": id,
            "status": status,
            "updated_at_secs": 1,
            "version_count": 1,
        }),
    );
}

#[tokio::test]
async fn offered_currencies_reads_only_active_offerings_with_a_price() {
    let host = TestHost::default();
    store_offer(&host, "int_inr", IntentStatus::Active, Some("INR"));
    store_offer(&host, "int_inr2", IntentStatus::Active, Some("INR"));
    store_offer(&host, "int_usd", IntentStatus::Active, Some("USD"));
    store_offer(&host, "int_quote", IntentStatus::Active, None);
    store_offer(&host, "int_draft", IntentStatus::Draft, Some("EUR"));
    store_offer(&host, "int_gone", IntentStatus::Withdrawn, Some("GBP"));

    let out = offered_currencies(&host, NoParams {}).await.unwrap();
    assert_eq!(out.currencies, ["INR", "USD"]);
    assert_eq!(out.active_offers, 4);
}

#[tokio::test]
async fn no_active_offering_answers_an_empty_set_and_zero() {
    let host = TestHost::default();
    store_offer(&host, "int_draft", IntentStatus::Draft, Some("INR"));
    let out = offered_currencies(&host, NoParams {}).await.unwrap();
    assert!(out.currencies.is_empty());
    assert_eq!(out.active_offers, 0);
}

mod inbox_notify;
