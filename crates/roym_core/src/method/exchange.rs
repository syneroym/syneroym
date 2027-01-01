//! Wire types for the exchange service contract between nodes.
//!
//! Types in this module must never use `deny_unknown_fields`, allowing
//! newer and older nodes to interoperate across schema additions. Fields
//! with natural empty values use `#[serde(default)]`, while identity and
//! sizing fields (`name`, `retention_secs`, `member_count`, `intent_id`)
//! remain required because defaulting them would produce misleading records.

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{
    area::Area,
    browse::{BrowseOutput, BrowseQuery, ResultCheck},
    envelope::Response,
    exchange::{
        MAX_HOPS, MAX_RETENTION_SECS, MAX_VISITED, MIN_RETENTION_SECS, SynOrgSettingsError,
        validate_authority_fields,
    },
    person,
    safety::PublicationLimits,
};

pub mod friends;
pub mod opinions;
pub mod reputation;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublishInput {
    pub envelope: String,
    /// The owner's current storefront, so an exchange can index the shop name
    /// next to the offering. Optional: an older client sends none, and the
    /// exchange keeps the name it held.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub storefront: Option<String>,
    /// Unpadded base64url of the first image's thumbnail, so a browse result
    /// can show a picture while the owner's node is offline.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumbnail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublishOutput {
    // Required field: a default offering ID would produce a false record reference.
    pub intent_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub withdrawn: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExchangeInfoOutput {
    // Required fields: a default here would make a false claim about the remote exchange.
    pub name: String,
    #[serde(default)]
    pub rules: String,
    #[serde(default)]
    pub area: Vec<Area>,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub support_contact: String,
    #[serde(default)]
    pub dispute_path: String,
    pub retention_secs: u64,
    pub policy: PublishingPolicy,
    #[serde(default = "default_status_cache_secs")]
    pub status_cache_secs: u64,
    #[serde(default)]
    pub issuer_did: Option<String>,
    #[serde(default)]
    pub signing_did: Option<String>,
    #[serde(default)]
    pub address: String,
    #[serde(default)]
    pub authorities: Vec<AuthorityStatusView>,
    #[serde(default)]
    pub matching: MatchingCounts,
    #[serde(default)]
    pub friends: Vec<FriendRef>,
    #[serde(default)]
    pub evidence_members_only: bool,
}

/// Matching counts since the node started counting. Every field defaults to
/// zero so an older exchange's `exchange.info` still reads.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchingCounts {
    #[serde(default)]
    pub wants_cut: u64,
    #[serde(default)]
    pub offerings_cut: u64,
    #[serde(default)]
    pub notifications_cut: u64,
    #[serde(default)]
    pub notifications_oversize: u64,
    #[serde(default)]
    pub notifications_evicted: u64,
    #[serde(default)]
    pub dropped_stale: u64,
    #[serde(default)]
    pub daily_limited: u64,
    #[serde(default)]
    pub jobs_dropped: u64,
    #[serde(default)]
    pub notifications_stopped: u64,
    /// Wants and matches not kept for a friend because its share was full.
    #[serde(default)]
    pub forwards_cut: u64,
    /// Wants and matches a friend refused too often.
    #[serde(default)]
    pub forwards_refused: u64,
}

/// One authority in `exchange.info`, with its last successful read and
/// whether it is stale. `last_error` stays local; a stranger has no need
/// to learn why an authority does not answer this exchange.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthorityStatusView {
    #[serde(default)]
    pub issuer_did: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub last_ok_secs: Option<u64>,
    #[serde(default)]
    pub stale: bool,
}

/// One authority's full state, for the owner's `exchange.authority-states`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthorityStateView {
    #[serde(default)]
    pub issuer_did: String,
    #[serde(default)]
    pub address: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub last_ok_secs: Option<u64>,
    #[serde(default)]
    pub last_full_secs: Option<u64>,
    #[serde(default)]
    pub first_seen_secs: Option<u64>,
    #[serde(default)]
    pub last_error: Option<String>,
    #[serde(default)]
    pub stale: bool,
    /// True while a change pass or a full read is open.
    #[serde(default)]
    pub reading: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthorityStatesOutput {
    #[serde(default)]
    pub authorities: Vec<AuthorityStateView>,
}

pub const MIN_STATUS_CACHE_SECS: u64 = 60;
pub const MAX_STATUS_CACHE_SECS: u64 = 86_400;
pub const DEFAULT_STATUS_CACHE_SECS: u64 = 900;
pub const MAX_POLICY_AUTHORITIES: usize = 8;
pub const MAX_POLICY_LABEL_LEN: usize = 64;
pub const MAX_FRIENDS: usize = 4;

fn default_status_cache_secs() -> u64 {
    DEFAULT_STATUS_CACHE_SECS
}

fn default_max_hops() -> u8 {
    MAX_HOPS
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PolicyMode {
    Open,
    Members,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthorityRef {
    pub address: String,
    pub issuer_did: String,
    #[serde(default)]
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublishingPolicy {
    pub mode: PolicyMode,
    #[serde(default)]
    pub authorities: Vec<AuthorityRef>,
}

impl PublishingPolicy {
    pub fn validate(&self) -> Result<(), String> {
        if self.authorities.len() > MAX_POLICY_AUTHORITIES {
            return Err(format!("at most {MAX_POLICY_AUTHORITIES} authorities are allowed"));
        }
        match self.mode {
            PolicyMode::Members if self.authorities.is_empty() => {
                return Err("mode members needs at least one authority".to_string());
            }
            PolicyMode::Open => {}
            PolicyMode::Members => {}
        }
        for (index, a) in self.authorities.iter().enumerate() {
            if !person::is_did_key_address(&a.address) {
                return Err(
                    "authority address must be a did:key within the length limit".to_string()
                );
            }
            if !person::is_did_key_address(&a.issuer_did) {
                return Err(
                    "authority issuer_did must be a did:key within the length limit".to_string()
                );
            }
            if a.label.len() > MAX_POLICY_LABEL_LEN {
                return Err(format!("authority label is over {MAX_POLICY_LABEL_LEN} bytes"));
            }
            if self.authorities[..index].iter().any(|b| b.issuer_did == a.issuer_did) {
                return Err(format!("authority issuer '{}' is listed twice", a.issuer_did));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FriendRef {
    pub address: String,
    #[serde(default)]
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExchangeSettings {
    pub name: String,
    #[serde(default)]
    pub rules: String,
    #[serde(default)]
    pub area: Vec<Area>,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub support_contact: String,
    #[serde(default)]
    pub dispute_path: String,
    pub retention_secs: u64,
    #[serde(default)]
    pub publication_limits: PublicationLimits,
    pub policy: PublishingPolicy,
    #[serde(default = "default_status_cache_secs")]
    pub status_cache_secs: u64,
    #[serde(default)]
    pub friends: Vec<FriendRef>,
    /// Steps a search may take from this exchange to its friends. 0 asks no
    /// friend.
    #[serde(default = "default_max_hops")]
    pub max_hops: u8,
    /// True when only a member of a listed authority may publish evidence.
    #[serde(default)]
    pub evidence_members_only: bool,
}

impl ExchangeSettings {
    pub fn validate(&self) -> Result<(), String> {
        validate_authority_fields(
            &self.name,
            &self.rules,
            &self.area,
            &self.categories,
            &self.support_contact,
            &self.dispute_path,
        )
        .map_err(|e| match e {
            SynOrgSettingsError::Area(inner) => inner.to_string(),
            other => other.to_string(),
        })?;
        if self.retention_secs < MIN_RETENTION_SECS || self.retention_secs > MAX_RETENTION_SECS {
            return Err("retention_secs is out of bounds".to_string());
        }
        self.publication_limits.validate().map_err(|e| e.to_string())?;
        if self.status_cache_secs < MIN_STATUS_CACHE_SECS
            || self.status_cache_secs > MAX_STATUS_CACHE_SECS
        {
            return Err(format!(
                "status_cache_secs must be between {MIN_STATUS_CACHE_SECS} and \
                 {MAX_STATUS_CACHE_SECS}"
            ));
        }
        self.policy.validate()?;
        if let Some(fault) = friends::friend_list_fault(&self.friends) {
            return Err(fault.message());
        }
        if self.max_hops > MAX_HOPS {
            return Err(format!("max_hops must be between 0 and {MAX_HOPS}"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HideInput {
    pub intent_id: String,
    pub rule: String,
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until_secs: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnhideInput {
    pub decision_record_id: String,
    #[serde(default)]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HideDecisionsInput {
    #[serde(default)]
    pub intent_id: Option<String>,
}

/// One wire search call. Unknown fields are ignored, so a newer peer can send
/// fields this exchange does not read yet.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchInput {
    pub query: BrowseQuery,
    /// Steps the search may still take to friend exchanges. Absent means none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hops: Option<u8>,
    /// Time the caller gives this exchange for the whole answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget_ms: Option<u32>,
    /// The exchanges this search already went through.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub visited: Vec<String>,
}

impl SearchInput {
    /// Refuses a `visited` list that is too long, or that holds something that
    /// is not a node address.
    pub fn check_visited(&self) -> Result<(), Response> {
        check_visited(&self.visited)
    }
}

/// Refuses a list of passed exchanges that is too long, or that holds something
/// that is not a node address.
pub fn check_visited(visited: &[String]) -> Result<(), Response> {
    if visited.len() <= MAX_VISITED
        && visited.iter().all(|address| person::is_did_key_address(address))
    {
        return Ok(());
    }
    Err(Response::invalid_params(format!(
        "visited must hold at most {MAX_VISITED} did:key addresses"
    ))
    .with_data(json!({ "code": "visited" })))
}

/// One browse call from the buyer's node to one exchange, with each result
/// checked on this node. Local input, so unknown fields are refused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BrowseSourceInput {
    pub source: String,
    #[serde(default)]
    pub query: BrowseQuery,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BrowseSourceOutput {
    pub answer: BrowseOutput,
    pub checks: Vec<ResultCheck>,
}

/// One browse call from the buyer's node to one shop, with each result
/// checked on this node. Local input, so unknown fields are refused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShopBrowseInput {
    pub shop_address: String,
    #[serde(default)]
    pub query: BrowseQuery,
}
