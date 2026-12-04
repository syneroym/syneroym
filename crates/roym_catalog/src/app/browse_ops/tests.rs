use serde_json::{Value, json};
use syneroym_app_host::types::data_layer::{QueryResult, RecordReadValue};
use syneroym_roym_core::{browse::BrowseQuery, testing::TestHost};

use super::browse;

fn payload() -> Value {
    json!({
        "intent_id": "int_1",
        "kind": "offer",
        "slug": "cotton-kurta",
        "title": "Cotton kurta",
        "summary": "Handloom cotton.",
        "lang": "en",
        "categories": ["clothing"],
        "conversation_address": "did:key:zConversation",
        "status": "active",
        "price": { "currency": "INR", "model": "fixed", "amount_minor": 1_000, "tax_included": true }
    })
}

fn row(record_id: &str) -> Value {
    let envelope = json!({
        "envelope_version": 1,
        "version": 1,
        "record_type": "intent",
        "issuer": "did:key:zOwner",
        "subject": "int_1",
        "issued_at_secs": 1_000,
        "payload": payload(),
        "signature": "00"
    });
    json!({
        "envelope": envelope.to_string(),
        "record_id": record_id,
        "intent_id": "int_1",
        "kind": "offer",
        "status": "active",
        "slug": "cotton-kurta",
        "updated_at_secs": 1_000,
        "version_count": 1,
        "categories": "|clothing|",
        "attr_tokens": "",
        "price_currency": "INR",
        "price_min_minor": 1_000,
        "price_max_minor": 1_000
    })
}

fn browse_row(record_id: &str) -> Value {
    json!({
        "record_id": record_id,
        "intent_id": "int_1",
        "kind": "offer",
        "status": "active",
        "categories": "|clothing|",
        "attr_tokens": "",
        "price_currency": "INR",
        "price_min_minor": 1_000,
        "price_max_minor": 1_000,
        "item": {
            "intent_id": "int_1",
            "issued_at_secs": 1_000,
            "kind": "offer",
            "status": "active",
            "categories": ["clothing"],
            "price": { "currency": "INR", "amount_minor": 1_000 },
            "attributes": [],
            "variants": [],
            "thumb_hash": null
        },
        "areas": [],
        "text": ["cotton kurta", "handloom cotton."]
    })
}

#[tokio::test]
async fn a_row_withdrawn_between_the_scan_and_the_read_is_not_returned() {
    let host = TestHost::default();
    // The scan sees one active offering, signed as `rec_old`.
    let scanned = browse_row("rec_old");
    host.push_query_page(QueryResult {
        records: vec![RecordReadValue {
            id: "int_1".to_string(),
            payload: serde_json::to_vec(&scanned).unwrap(),
            creator_id: String::new(),
            created_at: 0,
            updated_at: 0,
        }],
        next_cursor: None,
    });
    // The second read sees a different signed version, as after a withdraw.
    host.set_storage_row("intents", "int_1", &row("rec_new"));

    let answer = browse(&host, BrowseQuery::default()).await.expect("the browse answers");
    assert!(answer.results.is_empty(), "{answer:?}");
}
