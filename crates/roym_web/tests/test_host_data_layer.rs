//! The in-memory data layer of the unit tests answers `patch`, `aggregate` and
//! paged `query` as the real one does, for the forms that Roym uses.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use serde_json::{Value, json};
use syneroym_app_host::{
    AppDataLayer,
    types::data_layer::{CollectionSchema, QueryOptions, RecordWriteValue, SqlValue},
};
use syneroym_data_db::{
    ServiceStore, SqliteStorageProvider, StorageProvider,
    host_store::{self, SqlValue as StoredSqlValue},
};
use syneroym_data_keystore::KeyStore;
use syneroym_roym_core::testing::TestHost;

const COLLECTION: &str = "rows";

fn rows() -> Vec<(&'static str, Value)> {
    let row = |subject: &str, publisher: &str, withdrawn: u8, removed: u8| {
        json!({
            "subject_did": subject,
            "publisher_did": publisher,
            "withdrawn": withdrawn,
            "removed": removed,
            "note": "x",
        })
    };
    vec![
        ("a", row("did:s", "did:p1", 0, 0)),
        ("b", row("did:s", "did:p2", 1, 0)),
        ("c", row("did:s", "did:p1", 1, 1)),
        ("d", row("did:other", "did:s", 0, 0)),
    ]
}

/// The same patch on both, then the same pipelines.
const PATCH: &str = r#"{"note": null, "withdrawn": 1, "extra": {"a": 1}}"#;

fn pipelines() -> Vec<Value> {
    let totals = |subject: &str| {
        json!({
            "$match": { "subject_did": subject, "removed": 0 },
            "$group": {
                "_id": null,
                "records": { "$sum": 1 },
                "withdrawn": { "$sum": "withdrawn" },
            },
        })
    };
    let others = |field: &str, other: &str| {
        json!({
            "$match": { field: "did:s", "removed": 0 },
            "$group": { "_id": other, "n": { "$sum": 1 } },
        })
    };
    vec![
        totals("did:s"),
        totals("did:nobody"),
        others("subject_did", "publisher_did"),
        others("publisher_did", "subject_did"),
        {
            let mut first = others("subject_did", "publisher_did");
            first["$limit"] = json!(1);
            first
        },
    ]
}

async fn real_store() -> Arc<dyn ServiceStore> {
    let dir = Box::leak(Box::new(tempfile::tempdir().unwrap()));
    let provider = SqliteStorageProvider::new(dir.path(), false).unwrap();
    let store = provider.open_service_db("svc", &Arc::new(KeyStore::new())).await.unwrap();
    let store: Arc<dyn ServiceStore> = Arc::from(store);
    let schema = host_store::CollectionSchema {
        name: COLLECTION.to_string(),
        indexes: Vec::new(),
        text_fields: Vec::new(),
    };
    store.create_collection(&schema).await.unwrap();
    for (id, row) in rows() {
        let value = host_store::RecordWriteValue {
            id: id.to_string(),
            payload: serde_json::to_vec(&row).unwrap(),
        };
        store.put(COLLECTION, &value, "", None).await.unwrap();
    }
    store
}

async fn test_host() -> TestHost {
    let host = TestHost::default();
    let schema = CollectionSchema {
        name: COLLECTION.to_string(),
        indexes: Vec::new(),
        text_fields: Vec::new(),
    };
    host.create_collection(schema).await.unwrap();
    for (id, row) in rows() {
        let value =
            RecordWriteValue { id: id.to_string(), payload: serde_json::to_vec(&row).unwrap() };
        host.put(COLLECTION.to_string(), value).await.unwrap();
    }
    host
}

fn real_value(value: &StoredSqlValue) -> Value {
    match value {
        StoredSqlValue::Text(text) => json!(text),
        StoredSqlValue::Integer(number) => json!(number),
        StoredSqlValue::Real(number) => json!(number),
        StoredSqlValue::Boolean(flag) => json!(flag),
        StoredSqlValue::Null => Value::Null,
    }
}

fn test_value(value: &SqlValue) -> Value {
    match value {
        SqlValue::Text(text) => json!(text),
        SqlValue::Integer(number) => json!(number),
        SqlValue::Real(number) => json!(number),
        SqlValue::Boolean(flag) => json!(flag),
        SqlValue::Null => Value::Null,
    }
}

#[tokio::test]
async fn patch_and_aggregate_answer_as_the_real_data_layer_does() {
    let real = real_store().await;
    let host = test_host().await;

    real.patch(COLLECTION, "a", PATCH.as_bytes(), None).await.unwrap();
    host.patch(COLLECTION.to_string(), "a".to_string(), PATCH.as_bytes().to_vec()).await.unwrap();
    let stored = real.get(COLLECTION, "a", None).await.unwrap().value.unwrap();
    let patched = host.get(COLLECTION.to_string(), "a".to_string()).await.unwrap().unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&patched.payload).unwrap(),
        serde_json::from_slice::<Value>(&stored.payload).unwrap()
    );
    assert!(real.patch(COLLECTION, "none", b"{}", None).await.is_err());
    assert!(host.patch(COLLECTION.to_string(), "none".to_string(), b"{}".to_vec()).await.is_err());

    for pipeline in pipelines() {
        let text = pipeline.to_string();
        let real = real.aggregate(COLLECTION, &text, None).await.unwrap();
        let test = host.aggregate(COLLECTION.to_string(), text.clone()).await.unwrap();
        let real_rows: Vec<Vec<Value>> =
            real.rows.iter().map(|row| row.iter().map(real_value).collect()).collect();
        let test_rows: Vec<Vec<Value>> =
            test.rows.iter().map(|row| row.iter().map(test_value).collect()).collect();
        assert_eq!(test.columns, real.columns, "{text}");
        assert_eq!(test_rows, real_rows, "{text}");
    }
}

/// A cursor is the id of the last row of a page, so a reader that stops in the
/// middle of a page can go on from the last row it took.
#[tokio::test]
async fn a_cursor_is_the_id_of_the_last_row_on_both() {
    let real = real_store().await;
    let host = test_host().await;
    let filter = r#"{"subject_did":"did:s"}"#.to_string();

    for (limit, cursor) in [(1, None), (1, Some("a")), (2, Some("a")), (5, Some("c"))] {
        let cursor = cursor.map(str::to_string);
        let options = host_store::QueryOptions {
            filter: Some(filter.clone()),
            limit: Some(limit),
            cursor: cursor.clone(),
        };
        let real = real.query(COLLECTION, &options, None).await.unwrap().value;
        let options = QueryOptions { filter: Some(filter.clone()), limit: Some(limit), cursor };
        let test = host.query(COLLECTION.to_string(), options).await.unwrap();
        let real_ids: Vec<&str> = real.records.iter().map(|r| r.id.as_str()).collect();
        let test_ids: Vec<&str> = test.records.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(test_ids, real_ids);
        if let Some(next) = &real.next_cursor {
            assert_eq!(Some(next.as_str()), real_ids.last().copied());
        }
    }
}
