use serde_json::json;
use syneroym_roym_core::{clock, method::exchange::ExchangeSettings, store, testing::TestHost};

use super::open_to_admits;
use crate::app::{
    STATUS_CACHE,
    status_cache::{self, CacheRow, CacheRowMap},
};

const AUTHORITY: &str = "did:key:hAuthority";

fn settings() -> ExchangeSettings {
    serde_json::from_value(json!({
        "name": "Guild", "rules": "r", "area": [], "categories": [],
        "support_contact": "s@example.org", "dispute_path": "d",
        "retention_secs": 2_592_000,
        "publication_limits": { "window_secs": 86400, "max_per_window": 20 },
        "policy": {
            "mode": "members",
            "authorities": [
                { "address": "did:key:hAuthorityAddr", "issuer_did": AUTHORITY, "label": "Guild" }
            ]
        },
        "status_cache_secs": 900
    }))
    .unwrap()
}

fn row(from: u64, until: u64) -> CacheRow {
    CacheRow {
        issuer_did: AUTHORITY.to_string(),
        member_did: "did:key:hWanter".to_string(),
        evidence: Default::default(),
        authority_updated_at_secs: 1,
        read_at_secs: 1,
        listed_windows_synced: false,
        valid_from_secs: from,
        valid_until_secs: until,
        intent_suspensions: Vec::new(),
    }
}

#[tokio::test]
async fn open_to_members_passes_without_a_row_and_checks_a_cached_one() {
    let host = TestHost::default();
    let settings = settings();
    let wanter = "did:key:hWanter";
    let mut cache = CacheRowMap::new();
    assert!(open_to_admits(&host, &settings, None, wanter, &mut cache).await.unwrap());
    assert!(
        open_to_admits(&host, &settings, Some("did:key:hOther"), wanter, &mut cache).await.unwrap()
    );
    assert!(open_to_admits(&host, &settings, Some(AUTHORITY), wanter, &mut cache).await.unwrap());

    let now = clock::now_secs();
    let key = status_cache::cache_key(AUTHORITY, wanter);
    store::put_json(&host, STATUS_CACHE, &key, &row(now - 10, now + 100)).await.unwrap();
    let mut cache = CacheRowMap::new();
    assert!(open_to_admits(&host, &settings, Some(AUTHORITY), wanter, &mut cache).await.unwrap());
    store::put_json(&host, STATUS_CACHE, &key, &row(now - 100, now - 10)).await.unwrap();
    let mut cache = CacheRowMap::new();
    assert!(!open_to_admits(&host, &settings, Some(AUTHORITY), wanter, &mut cache).await.unwrap());
}
