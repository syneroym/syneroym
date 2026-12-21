#![allow(clippy::cognitive_complexity, clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The ranked text read and `query` apply the same sieve, stage-4 after-step
//! and field masking to the same rows.

mod common;

use common::abac::{
    SERVICE_ID, build_host_state, deploy_with_mode, real_caller, row_authorizer_for,
    skip_if_missing_artifact,
};
use serde_json::json;
use syneroym_data_db::host_store::RecordWriteValue;
use syneroym_wit_interfaces::host::syneroym::data_layer::store::{
    Host as DataLayerHost, QueryOptions, RankedOptions,
};

#[tokio::test]
async fn stage4_and_cls_apply_equally_to_query_and_query_ranked() {
    let dir = tempfile::tempdir().unwrap();
    let Some(d) = deploy_with_mode(dir.path(), "deny_by_field").await else {
        skip_if_missing_artifact!("stage4_and_cls_apply_equally_to_query_and_query_ranked");
    };
    let store = d.storage_provider.open_service_db(SERVICE_ID, &d.key_store).await.unwrap();
    store
        .put(
            "profiles",
            &RecordWriteValue {
                id: "owned-by-alice-visible".to_string(),
                payload: json!({
                    "creator_uuid": "did:key:zAlice",
                    "title": "plumber",
                    "ssn": "999-88-7777"
                })
                .to_string()
                .into_bytes(),
            },
            SERVICE_ID,
            None,
        )
        .await
        .unwrap();

    let row_authorizer = row_authorizer_for(&d.engine);
    let mut host = build_host_state(
        d.key_store,
        d.storage_provider,
        d.blob_provider,
        real_caller("did:key:zAlice"),
        d.config_generation,
        d.policy,
        row_authorizer,
    );
    let filter = r#"{"title": {"$search": "plumber"}}"#.to_string();
    let query = DataLayerHost::query(
        &mut host,
        "profiles".to_string(),
        QueryOptions { filter: Some(filter.clone()), limit: None, cursor: None },
    )
    .await
    .unwrap();
    let ranked = DataLayerHost::query_ranked(
        &mut host,
        "profiles".to_string(),
        RankedOptions { filter, limit: None },
    )
    .await
    .unwrap();

    let query_ids: Vec<_> = query.records.iter().map(|r| r.id.as_str()).collect();
    let ranked_ids: Vec<_> = ranked.iter().map(|r| r.record.id.as_str()).collect();
    assert_eq!(query_ids, vec!["owned-by-alice-visible"]);
    assert_eq!(ranked_ids, query_ids);
    assert_eq!(query.records[0].payload, ranked[0].record.payload);
    let payload: serde_json::Value = serde_json::from_slice(&ranked[0].record.payload).unwrap();
    assert!(payload.get("ssn").is_none(), "masked field leaked: {payload:?}");
}
