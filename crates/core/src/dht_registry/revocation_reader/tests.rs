use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use syneroym_identity::{Identity, substrate};
use tokio::time;

use super::*;
use crate::dht_registry::{MasterAnchorPayload, RevocationReason, RevokedKey};

#[derive(Debug)]
struct FakeResolver {
    calls: AtomicUsize,
    result: Mutex<Result<MasterAnchorPayload, String>>,
    delay: Duration,
}

impl FakeResolver {
    fn answering(payload: MasterAnchorPayload) -> Arc<Self> {
        Arc::new(Self {
            calls: AtomicUsize::new(0),
            result: Mutex::new(Ok(payload)),
            delay: Duration::ZERO,
        })
    }

    fn failing() -> Arc<Self> {
        Arc::new(Self {
            calls: AtomicUsize::new(0),
            result: Mutex::new(Err("registry unreachable".to_string())),
            delay: Duration::ZERO,
        })
    }

    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

#[async_trait::async_trait]
impl MasterAnchorResolver for FakeResolver {
    async fn resolve_master_anchor(
        &self,
        _master_id: &str,
    ) -> Result<MasterAnchorPayload, anyhow::Error> {
        Err(anyhow::anyhow!("this fake is for the any-age read"))
    }

    async fn resolve_master_anchor_any_age(
        &self,
        _master_id: &str,
    ) -> Result<MasterAnchorPayload, anyhow::Error> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        time::sleep(self.delay).await;
        self.result.lock().unwrap().clone().map_err(anyhow::Error::msg)
    }
}

fn master() -> String {
    let key = Identity::generate().unwrap();
    substrate::derive_did_key(&key.public_key())
}

fn payload(timestamp: u64) -> MasterAnchorPayload {
    MasterAnchorPayload {
        revoked_keys: vec![
            RevokedKey::new(
                "did:key:revoked".to_string(),
                1_000,
                900,
                RevocationReason::Compromised,
            )
            .unwrap(),
        ],
        timestamp,
        ..Default::default()
    }
}

fn reader(
    resolver: Arc<FakeResolver>,
    timeout: Duration,
    found_ttl: Duration,
    failed_ttl: Duration,
    max_cached: usize,
) -> RevocationReader {
    RevocationReader::with_timings(resolver, timeout, found_ttl, failed_ttl, max_cached)
}

#[tokio::test]
async fn a_read_returns_the_entries_and_the_signed_time_in_seconds() {
    let resolver = FakeResolver::answering(payload(1_700_000_000_000_000));
    let reader = reader(
        resolver,
        Duration::from_secs(1),
        Duration::from_secs(300),
        Duration::from_secs(60),
        MAX_CACHED,
    );
    let anchor = reader.read(&master()).await.unwrap();
    assert_eq!(anchor.signed_at_secs, 1_700_000_000);
    assert_eq!(anchor.entries[0].effective_from(), 900);
}

#[tokio::test]
async fn a_second_read_inside_the_ttl_does_not_call_the_resolver() {
    let resolver = FakeResolver::answering(payload(1_700_000_000_000_000));
    let reader = RevocationReader::new(resolver.clone());
    let master = master();
    reader.read(&master).await.unwrap();
    reader.read(&master).await.unwrap();
    assert_eq!(resolver.calls(), 1);
}

#[tokio::test]
async fn a_failure_is_cached_and_retried_after_its_ttl() {
    let resolver = FakeResolver::failing();
    let reader = reader(
        resolver.clone(),
        Duration::from_secs(1),
        Duration::from_secs(300),
        Duration::ZERO,
        MAX_CACHED,
    );
    let master = master();
    assert!(reader.read(&master).await.is_err());
    assert!(reader.read(&master).await.is_err());
    assert_eq!(resolver.calls(), 2);
}

#[tokio::test]
async fn a_failure_is_cached_for_its_nonzero_ttl() {
    let resolver = FakeResolver::failing();
    let reader = reader(
        resolver.clone(),
        Duration::from_secs(1),
        Duration::from_secs(300),
        Duration::from_secs(60),
        MAX_CACHED,
    );
    let master = master();
    assert!(reader.read(&master).await.is_err());
    assert!(reader.read(&master).await.is_err());
    assert_eq!(resolver.calls(), 1);
}

#[tokio::test]
async fn a_resolver_that_never_answers_gives_unreadable_after_the_timeout() {
    let resolver = Arc::new(FakeResolver {
        calls: AtomicUsize::new(0),
        result: Mutex::new(Ok(payload(1_700_000_000_000_000))),
        delay: Duration::from_millis(200),
    });
    let reader = reader(
        resolver,
        Duration::from_millis(20),
        Duration::from_secs(300),
        Duration::from_secs(60),
        MAX_CACHED,
    );
    assert!(matches!(reader.read(&master()).await, Err(ReadError::Unreadable(_))));
}

#[tokio::test]
async fn a_non_did_key_master_is_refused_without_a_lookup() {
    let resolver = FakeResolver::answering(payload(1));
    let reader = RevocationReader::new(resolver.clone());
    assert!(matches!(reader.read("did:web:example.com").await, Err(ReadError::InvalidMaster(_))));
    assert_eq!(resolver.calls(), 0);
}

#[tokio::test]
async fn a_full_cache_evicts_expired_entries_first_without_clearing_itself() {
    let resolver = FakeResolver::answering(payload(1_000_000));
    let reader = reader(resolver, Duration::from_secs(1), Duration::ZERO, Duration::ZERO, 2);
    reader.read(&master()).await.unwrap();
    reader.read(&master()).await.unwrap();
    reader.read(&master()).await.unwrap();
    assert_eq!(reader.cache.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn a_full_cache_of_fresh_entries_evicts_the_oldest() {
    let resolver = FakeResolver::answering(payload(1_000_000));
    let reader = reader(
        resolver.clone(),
        Duration::from_secs(1),
        Duration::from_secs(300),
        Duration::from_secs(60),
        2,
    );
    let first = master();
    let second = master();
    reader.read(&first).await.unwrap();
    reader.read(&second).await.unwrap();
    reader.read(&master()).await.unwrap();
    assert_eq!(resolver.calls(), 3);
    assert_eq!(reader.cache.lock().unwrap().len(), 2);

    reader.read(&first).await.unwrap();
    assert_eq!(resolver.calls(), 4, "the oldest entry must have been evicted");
}
