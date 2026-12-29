//! The membership pairs that travel with what an exchange shows about people.

use std::collections::HashSet;

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    envelope::Response,
    membership::MembershipPair,
    method::exchange::{ExchangeSettings, opinions::MAX_AUTHOR_PAIRS_BYTES},
};

use super::super::status_cache::{self, AuthorityView, CacheRowMap};

/// The pairs of each author of an answer, each read once. A person whose pairs
/// are too large is named as left out, so that a reader does not take them for
/// a person with no membership.
pub(super) struct Memberships<'a, H> {
    host: &'a H,
    settings: &'a ExchangeSettings,
    views: &'a [AuthorityView<'a>],
    now: u64,
    cache: CacheRowMap,
    done: HashSet<String>,
}

/// What one person adds to an answer.
#[derive(Default)]
pub(super) struct AuthorPairs {
    pub pairs: Vec<MembershipPair>,
    pub left_out: Option<String>,
}

impl<'a, H: AppHost> Memberships<'a, H> {
    pub(super) fn new(
        host: &'a H,
        settings: &'a ExchangeSettings,
        views: &'a [AuthorityView<'a>],
        now: u64,
    ) -> Self {
        Self { host, settings, views, now, cache: CacheRowMap::new(), done: HashSet::new() }
    }

    /// Says that the pairs of a person are in the answer, so that they are not
    /// given again. Not before that: an item that does not fit takes its pairs
    /// with it, and a later item of the same person must still bring them.
    pub(super) fn given(&mut self, did: &str) {
        self.done.insert(did.to_string());
    }

    /// The pairs of a person, or nothing when the answer holds them already.
    pub(super) async fn of(&mut self, did: &str) -> Result<AuthorPairs, Response> {
        if self.done.contains(did) {
            return Ok(AuthorPairs::default());
        }
        let pairs = status_cache::valid_pairs_for(
            self.host,
            &self.settings.policy,
            self.views,
            did,
            self.now,
            &mut self.cache,
        )
        .await
        .map_err(Response::internal_error)?;
        let pairs: Vec<MembershipPair> = pairs
            .into_iter()
            .map(|(authority, evidence)| MembershipPair {
                member_did: did.to_string(),
                issuer_did: authority.issuer_did,
                evidence,
            })
            .collect();
        let bytes =
            serde_json::to_vec(&pairs).map_err(|e| Response::internal_error(e.to_string()))?;
        Ok(if bytes.len() > MAX_AUTHOR_PAIRS_BYTES {
            AuthorPairs { pairs: Vec::new(), left_out: Some(did.to_string()) }
        } else {
            AuthorPairs { pairs, left_out: None }
        })
    }
}
