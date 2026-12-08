//! The host-side master-anchor reader for record verification.
//!
//! A live-key check uses `MasterAnchorResolver::resolve_master_anchor`, which
//! keeps the 24-hour freshness rule. A record verifier needs an entry even
//! from an older anchor, because a published revocation stays true. This
//! reader asks for an anchor of any signed age, and its short cache keeps a
//! single record check from going to the network twice.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

use syneroym_identity::substrate;
use tokio::time;

use super::MasterAnchorResolver;
use crate::dht_registry::AnchorRevocations;

/// A read that could not produce an anchor.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ReadError {
    #[error("'{0}' is not a did:key")]
    InvalidMaster(String),
    #[error("no readable master anchor: {0}")]
    Unreadable(String),
}

#[derive(Debug, Clone)]
struct Cached {
    at: Instant,
    result: Result<AnchorRevocations, ReadError>,
}

/// Reads a master's revoked-key entries, with a short cache.
#[derive(Debug)]
pub struct RevocationReader {
    resolver: Arc<dyn MasterAnchorResolver>,
    cache: Mutex<HashMap<String, Cached>>,
    timeout: Duration,
    found_ttl: Duration,
    failed_ttl: Duration,
    max_cached: usize,
}

/// The read timeout for one anchor lookup, the same bound the handshake uses.
const READ_TIMEOUT: Duration = Duration::from_secs(5);
/// How long a successful read is reused.
const FOUND_TTL: Duration = Duration::from_secs(300);
/// How long a failed read is reused, so a bad master cannot keep a caller
/// waiting on every record it names.
const FAILED_TTL: Duration = Duration::from_secs(60);
/// The cache bound. One caller that names many masters evicts expired
/// entries first, then the oldest, so it cannot empty the whole cache.
const MAX_CACHED: usize = 1024;

impl RevocationReader {
    pub fn new(resolver: Arc<dyn MasterAnchorResolver>) -> Self {
        Self::with_timings(resolver, READ_TIMEOUT, FOUND_TTL, FAILED_TTL, MAX_CACHED)
    }

    fn with_timings(
        resolver: Arc<dyn MasterAnchorResolver>,
        timeout: Duration,
        found_ttl: Duration,
        failed_ttl: Duration,
        max_cached: usize,
    ) -> Self {
        Self {
            resolver,
            cache: Mutex::new(HashMap::new()),
            timeout,
            found_ttl,
            failed_ttl,
            max_cached,
        }
    }

    /// `master` must be a `did:key`.
    pub async fn read(&self, master: &str) -> Result<AnchorRevocations, ReadError> {
        substrate::resolve_did_key(master)
            .map_err(|e| ReadError::InvalidMaster(format!("{master}: {e}")))?;

        if let Some(cached) = self.cached(master) {
            return cached;
        }

        let result =
            match time::timeout(self.timeout, self.resolver.resolve_master_anchor_any_age(master))
                .await
            {
                Ok(Ok(payload)) => Ok(AnchorRevocations {
                    entries: payload.revoked_keys,
                    signed_at_secs: payload.timestamp / 1_000_000,
                }),
                Ok(Err(e)) => Err(ReadError::Unreadable(e.to_string())),
                Err(_) => Err(ReadError::Unreadable("the read timed out".to_string())),
            };

        self.store(master, result.clone());
        result
    }

    fn cached(&self, master: &str) -> Option<Result<AnchorRevocations, ReadError>> {
        let cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
        let cached = cache.get(master)?;
        if cached.at.elapsed() > self.ttl_for(&cached.result) {
            return None;
        }
        Some(cached.result.clone())
    }

    fn ttl_for(&self, result: &Result<AnchorRevocations, ReadError>) -> Duration {
        match result {
            Ok(_) => self.found_ttl,
            Err(_) => self.failed_ttl,
        }
    }

    fn store(&self, master: &str, result: Result<AnchorRevocations, ReadError>) {
        let mut cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
        if cache.len() >= self.max_cached && !cache.contains_key(master) {
            cache.retain(|_, cached| cached.at.elapsed() <= self.ttl_for(&cached.result));
            if cache.len() >= self.max_cached
                && let Some(oldest) =
                    cache.iter().min_by_key(|(_, cached)| cached.at).map(|(key, _)| key.clone())
            {
                cache.remove(&oldest);
            }
        }
        cache.insert(master.to_string(), Cached { at: Instant::now(), result });
    }
}

#[cfg(test)]
mod tests;
