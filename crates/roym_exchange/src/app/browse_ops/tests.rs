use serde_json::json;
use syneroym_roym_core::{
    method::exchange::{ExchangeSettings, SearchInput},
    testing::TestHost,
};

use super::*;
use crate::app::{SETTINGS, SETTINGS_KEY};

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
    syneroym_roym_core::store::ensure_coll(&host, SETTINGS, &[]).await.unwrap();
    syneroym_roym_core::store::put_json(&host, SETTINGS, SETTINGS_KEY, &settings).await.unwrap();
    let query = serde_json::from_value(json!({ "category": "gardening" })).unwrap();
    let _ = browse(&host, SearchInput { query }).await.unwrap();
    assert!(host.last_call().is_none(), "search made an outbound call: {:?}", host.last_call());
    assert!(host.tracked_calls().is_empty());
}
