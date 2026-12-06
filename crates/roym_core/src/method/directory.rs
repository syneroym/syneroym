//! Wire types for the directory service contract between nodes.
//!
//! Types in this module must never use `deny_unknown_fields`, allowing
//! newer and older nodes to interoperate across schema additions. Fields
//! with natural empty values use `#[serde(default)]`, while identity and
//! sizing fields (`name`, `retention_secs`, `member_count`, `intent_id`)
//! remain required because defaulting them would produce misleading records.

use serde::{Deserialize, Serialize};

use crate::{
    area::Area,
    browse::{BrowseOutput, BrowseQuery, ResultCheck},
    directory::SearchHit,
    membership::MembershipEvidence,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublishInput {
    pub envelope: String,
    /// The owner's current storefront, so a directory can index the shop name
    /// next to the offering. Optional: an older client sends none, and the
    /// directory keeps the name it held.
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StandingInput {
    pub member_did: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StandingOutput {
    #[serde(default)]
    pub issuer_did: Option<String>,
    pub member_did: String,
    #[serde(default)]
    pub evidence: MembershipEvidence,
    pub answered_at_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchOutput {
    #[serde(default)]
    pub hits: Vec<SearchHit>,
    #[serde(default)]
    pub truncated: bool,
    #[serde(default)]
    pub directory: String,
    #[serde(default)]
    pub answered_at_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DirectoryInfoOutput {
    // Required fields: a default here would make a false claim about the remote directory.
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
    pub member_count: u64,
    #[serde(default)]
    pub issuer_did: Option<String>,
    #[serde(default)]
    pub signing_did: Option<String>,
}

/// One browse call from the buyer's node to one directory, with each result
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
