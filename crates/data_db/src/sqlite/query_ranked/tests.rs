use std::sync::Arc;

use rusqlite::types::Value;
use serde_json::Map;
use syneroym_data_keystore::KeyStore;
use syneroym_fdae::{CompiledSieve, DecisionTrace};
use syneroym_ucan::{Ability, Capability, ResourceUri, SessionContext};

use crate::{
    QueryAuth, ServiceStore, SqliteStorageProvider, StorageProvider,
    host_store::{DataLayerError, Mutation, RankedOptions, RecordWriteValue},
    test_support::schema_with,
};

async fn setup_store() -> Box<dyn ServiceStore> {
    let dir = tempfile::tempdir().unwrap();
    let dir = Box::leak(Box::new(dir));
    let provider = SqliteStorageProvider::new(dir.path(), false).unwrap();
    let key_store = Arc::new(KeyStore::new());
    provider.open_service_db("ranked-test-svc", &key_store).await.unwrap()
}

async fn seed(store: &dyn ServiceStore, rows: &[(&str, &str)]) {
    store
        .create_collection(&schema_with("items", vec![], vec!["title".to_string()]))
        .await
        .unwrap();
    for (id, title) in rows {
        let payload = serde_json::json!({ "title": title }).to_string().into_bytes();
        store
            .put("items", &RecordWriteValue { id: (*id).to_string(), payload }, "user", None)
            .await
            .unwrap();
    }
}

fn search(text: &str) -> String {
    format!(r#"{{"title": {{"$search": "{text}"}}}}"#)
}

#[tokio::test]
async fn ranked_read_orders_by_score_then_id_and_supports_short_words() {
    let store = setup_store().await;
    seed(
        store.as_ref(),
        &[
            ("z-best", "plumber plumber plumber"),
            ("a-worst", "plumber electrician carpenter mason baker waiter"),
            ("id-b", "painter"),
            ("id-a", "painter"),
        ],
    )
    .await;

    let ranked = store
        .query_ranked("items", &RankedOptions { filter: search("plumber"), limit: None }, None)
        .await
        .unwrap()
        .value;
    let ids: Vec<_> = ranked.iter().map(|r| r.record.id.as_str()).collect();
    assert_eq!(ids, vec!["z-best", "a-worst"]);
    assert!(ranked[0].score > ranked[1].score, "better match must score higher");

    let tie = store
        .query_ranked("items", &RankedOptions { filter: search("painter"), limit: None }, None)
        .await
        .unwrap()
        .value;
    let tie_ids: Vec<_> = tie.iter().map(|r| r.record.id.as_str()).collect();
    assert_eq!(tie_ids, vec!["id-a", "id-b"]);

    let short_rows = [("one", "ek"), ("two", "ek and many many other words here")];
    let store2 = setup_store().await;
    seed(store2.as_ref(), &short_rows).await;
    let ranked_short = store2
        .query_ranked("items", &RankedOptions { filter: search("ek"), limit: None }, None)
        .await
        .unwrap()
        .value;
    assert_eq!(ranked_short.len(), 2);
    assert!(ranked_short[0].score >= ranked_short[1].score);
    assert_eq!(ranked_short[0].record.id, "one");
}

#[tokio::test]
async fn ranked_read_refuses_missing_multiple_and_disallowed_search() {
    let store = setup_store().await;
    seed(store.as_ref(), &[("one", "plumber")]).await;

    let cases = [
        r#"{"title": "plumber"}"#.to_string(),
        r#"{"$and": [{"title": {"$search": "plumber"}}, {"title": {"$search": "pipe"}}]}"#
            .to_string(),
        r#"{"$or": [{"title": {"$search": "plumber"}}, {"title": "pipe"}]}"#.to_string(),
    ];
    for filter in cases {
        let err = store
            .query_ranked("items", &RankedOptions { filter, limit: None }, None)
            .await
            .unwrap_err();
        assert!(matches!(err, DataLayerError::SchemaViolation(_)), "got {err:?}");
    }
}

#[tokio::test]
async fn ranked_read_applies_the_sieve_and_masked_field_check_like_query() {
    let store = setup_store().await;
    store
        .create_collection(&schema_with("items", vec![], vec!["title".to_string()]))
        .await
        .unwrap();
    for (id, creator) in [("alice-row", "alice"), ("bob-row", "bob")] {
        store
            .put(
                "items",
                &RecordWriteValue {
                    id: id.to_string(),
                    payload: b"{\"title\":\"plumber\"}".to_vec(),
                },
                creator,
                None,
            )
            .await
            .unwrap();
    }

    let policy =
        syneroym_fdae::parse_and_validate(r#"{"version": "fdae/v1", "definitions": {}}"#).unwrap();
    let cap = Capability {
        with: ResourceUri(format!(
            "{}/collection/items",
            ResourceUri::service("ranked-test-svc", "ranked-test-svc").0
        )),
        can: Ability(Ability::DATA_LAYER_READ.to_string()),
        caveats: None,
    };
    let session = SessionContext {
        subject_did: "did:key:alice".to_string(),
        anchor_did: None,
        capabilities: vec![cap],
        claims: Map::new(),
        verified_at_secs: 0,
    };
    let sieve = CompiledSieve {
        where_clause: "creator_id = ?".to_string(),
        params: vec![Value::Text("alice".to_string())],
        masked_fields: Vec::new(),
        where_caveats: Vec::new(),
        trace: DecisionTrace {
            operation: Ability::DATA_LAYER_READ.to_string(),
            ..DecisionTrace::default()
        },
        abac_permissions: Vec::new(),
    };
    let auth = QueryAuth {
        policy: &policy,
        session: &session,
        service_id: "ranked-test-svc",
        resolved_sieve: Some(sieve),
    };
    let ranked = store
        .query_ranked(
            "items",
            &RankedOptions { filter: search("plumber"), limit: None },
            Some(&auth),
        )
        .await
        .unwrap();
    assert_eq!(ranked.value.len(), 1);
    assert_eq!(ranked.value[0].record.id, "alice-row");

    let masked_policy =
        syneroym_fdae::parse_and_validate(r#"{"version": "fdae/v1", "definitions": {}}"#).unwrap();
    let auth_masked = QueryAuth {
        policy: &masked_policy,
        session: &session,
        service_id: "ranked-test-svc",
        resolved_sieve: Some(CompiledSieve {
            where_clause: "1=1".to_string(),
            params: Vec::new(),
            masked_fields: vec!["title".to_string()],
            where_caveats: Vec::new(),
            trace: DecisionTrace::default(),
            abac_permissions: Vec::new(),
        }),
    };
    let err = store
        .query_ranked(
            "items",
            &RankedOptions { filter: search("plumber"), limit: None },
            Some(&auth_masked),
        )
        .await
        .unwrap_err();
    assert!(matches!(err, DataLayerError::PermissionDenied));
}

#[tokio::test]
async fn ranked_read_caps_the_limit_and_returns_empty_on_no_match() {
    let store = setup_store().await;
    store
        .create_collection(&schema_with("items", vec![], vec!["title".to_string()]))
        .await
        .unwrap();
    for chunk in 0..6 {
        let mut ops = Vec::new();
        for i in 0..200 {
            let id = format!("row-{:04}", chunk * 200 + i);
            let payload = br#"{"title":"common word"}"#.to_vec();
            ops.push(Mutation::Put(RecordWriteValue { id, payload }));
        }
        let len = ops.len();
        if chunk == 5 {
            ops.truncate(5);
        }
        store.batch_mutate("items", &ops, "user", None).await.unwrap();
        if len == 0 {
            break;
        }
    }

    let ranked = store
        .query_ranked("items", &RankedOptions { filter: search("common"), limit: Some(5000) }, None)
        .await
        .unwrap()
        .value;
    assert_eq!(ranked.len(), 1000);

    let none = store
        .query_ranked("items", &RankedOptions { filter: search("absent"), limit: None }, None)
        .await
        .unwrap()
        .value;
    assert!(none.is_empty());
}
