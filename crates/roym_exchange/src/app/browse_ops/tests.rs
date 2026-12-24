use serde_json::json;
use syneroym_app_host::types::invocation::CallerOrigin;
use syneroym_roym_core::{
    envelope::Request,
    method::exchange::{ExchangeSettings, SearchInput},
    store,
    testing::TestHost,
};

use super::*;
use crate::app::{SETTINGS, SETTINGS_KEY, WIRE_SLOTS, drive, forward_search, invoke};

#[tokio::test]
async fn a_search_with_remote_authorities_makes_no_outbound_call() {
    let host = TestHost::default();
    host.set_now(clock::now_secs());
    let settings: ExchangeSettings = serde_json::from_value(json!({
        "name": "Guild",
        "rules": "r",
        "area": [],
        "categories": ["gardening"],
        "support_contact": "s@example.org",
        "dispute_path": "d",
        "retention_secs": 2_592_000,
        "publication_limits": { "window_secs": 86400, "max_per_window": 20 },
        "policy": { "mode": "members", "authorities": [
            { "address": "remote-address", "issuer_did": "did:key:zRemote", "label": "Remote" },
            { "address": "own-address", "issuer_did": "did:key:zOwn", "label": "Own" }
        ]},
        "status_cache_secs": 900
    }))
    .unwrap();
    store::ensure_coll(&host, SETTINGS, &[]).await.unwrap();
    store::put_json(&host, SETTINGS, SETTINGS_KEY, &settings).await.unwrap();
    let query = serde_json::from_value(json!({ "category": "gardening" })).unwrap();
    let _ =
        forward_search::search(&host, SearchInput { query, ..Default::default() }).await.unwrap();
    assert!(host.last_call().is_none(), "search made an outbound call: {:?}", host.last_call());
    assert!(host.tracked_calls().is_empty());
}

fn search_request() -> Request {
    Request { method: "exchange.search".to_string(), params: json!({ "query": {} }) }
}

#[tokio::test]
async fn the_601st_verified_call_in_an_hour_is_rate_limited_before_any_work() {
    let host = TestHost::default();
    host.set_now(clock::now_secs());
    host.set_service_id("did:key:zOwnExchange");
    host.set_caller_origin(CallerOrigin::Verified("did:key:zCaller".to_string()));
    for _ in 0..600 {
        let resp = invoke(&host, search_request()).await;
        assert!(resp.error.is_none(), "call under limit failed: {resp:?}");
    }
    // The 601st carries an invalid query: rate-limited must come first.
    let resp = invoke(
        &host,
        Request {
            method: "exchange.search".to_string(),
            params: json!({ "query": { "page": { "size": 0 } } }),
        },
    )
    .await;
    let err = resp.error.expect("refused");
    assert_eq!(err.code, -32602);
    assert_eq!(err.message, "rate-limited");
    assert!(err.data.is_none());
}

#[tokio::test]
async fn an_anonymous_search_is_not_counted_and_the_own_did_is_skipped() {
    let host = TestHost::default();
    host.set_now(clock::now_secs());
    host.set_service_id("did:key:zOwnExchange");
    host.set_caller_origin(CallerOrigin::Anonymous);
    for _ in 0..2 {
        let resp = invoke(&host, search_request()).await;
        assert!(resp.error.is_none(), "{resp:?}");
    }
    assert!(host.stored_rows(WIRE_SLOTS).is_empty());

    host.set_caller_origin(CallerOrigin::Verified("did:key:zOwnExchange".to_string()));
    for _ in 0..3 {
        let resp = invoke(&host, search_request()).await;
        assert!(resp.error.is_none(), "{resp:?}");
    }
    assert!(host.stored_rows(WIRE_SLOTS).is_empty());
}

#[tokio::test]
async fn the_drive_prunes_old_wire_slot_counters() {
    let host = TestHost::default();
    let now = clock::now_secs();
    host.set_now(now);
    let old = now / 3_600 - 5;
    let old_id = format!("count:slot:1:{old}");
    store::ensure_coll(&host, WIRE_SLOTS, &[]).await.unwrap();
    store::put_json(&host, WIRE_SLOTS, &old_id, &json!({ "n": 1 })).await.unwrap();
    let _ = drive::drive_until(&host, clock::now_ms() as u64 + 5_000).await;
    assert!(
        !host.stored_rows(WIRE_SLOTS).iter().any(|(id, _)| id == &old_id),
        "old slot row survived the drive prune"
    );
}

#[tokio::test]
async fn the_drive_continues_pruning_from_the_last_examined_row() {
    let host = TestHost::default();
    let now = clock::now_secs();
    host.set_now(now);
    store::ensure_coll(&host, WIRE_SLOTS, &[]).await.unwrap();
    let current = now / 3_600;
    for n in 0..201 {
        let id = format!("count:slot:a{n:03}:{current}");
        store::put_json(&host, WIRE_SLOTS, &id, &json!({ "n": 1 })).await.unwrap();
    }
    let old_id = format!("count:slot:z:{}", current - 5);
    store::put_json(&host, WIRE_SLOTS, &old_id, &json!({ "n": 1 })).await.unwrap();

    let _ = drive::drive_until(&host, clock::now_ms() as u64 + 5_000).await;
    assert!(
        host.stored_rows(WIRE_SLOTS).iter().any(|(id, _)| id == &old_id),
        "the first drive stops inside the current rows"
    );
    let _ = drive::drive_until(&host, clock::now_ms() as u64 + 5_000).await;
    assert!(
        !host.stored_rows(WIRE_SLOTS).iter().any(|(id, _)| id == &old_id),
        "the next drive continues after the saved cursor and deletes the old row"
    );
}
