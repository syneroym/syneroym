//! Types for the membership authority service.

use serde::{Deserialize, Serialize};

use super::exchange::MAX_POLICY_LABEL_LEN;
use crate::{
    area::Area,
    exchange::{SynOrgSettingsError, validate_authority_fields},
    membership::MembershipEvidence,
};

/// Exchanges one authority's reader list may hold.
pub const MAX_READERS: usize = 32;
/// Same bound as a policy authority label.
pub const MAX_READER_LABEL_LEN: usize = MAX_POLICY_LABEL_LEN;

/// One exchange allowed to read the authority's changes feed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReaderRow {
    pub address: String,
    #[serde(default)]
    pub label: String,
    pub added_at_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReaderListOutput {
    pub readers: Vec<ReaderRow>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReaderAddInput {
    pub address: String,
    #[serde(default)]
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReaderRemoveInput {
    pub address: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReaderRemoveOutput {
    pub removed: bool,
}

/// A SynOrg's own statement about itself as a membership authority.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AuthoritySettings {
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
}

impl AuthoritySettings {
    pub fn validate(&self) -> Result<(), SynOrgSettingsError> {
        validate_authority_fields(
            &self.name,
            &self.rules,
            &self.area,
            &self.categories,
            &self.support_contact,
            &self.dispute_path,
        )
    }
}

/// `membership.info` answer. `None` when this node runs no authority.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MembershipInfoOutput {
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
    pub member_count: u64,
    #[serde(default)]
    pub issuer_did: Option<String>,
    #[serde(default)]
    pub signing_did: Option<String>,
    #[serde(default)]
    pub address: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusInput {
    pub member_did: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusOutput {
    #[serde(default)]
    pub issuer_did: Option<String>,
    pub member_did: String,
    #[serde(default)]
    pub evidence: MembershipEvidence,
    pub answered_at_secs: u64,
}

/// `membership.changes` input. One pass pages through the status rows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MembershipChangesInput {
    pub since_secs: u64,
    #[serde(default)]
    pub after_member: Option<String>,
    #[serde(default)]
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MembershipChangesNext {
    pub since_secs: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_member: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemberStatusRow {
    pub member_did: String,
    #[serde(default)]
    pub evidence: MembershipEvidence,
    pub updated_at_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MembershipChangesOutput {
    pub issuer_did: String,
    pub members: Vec<MemberStatusRow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<MembershipChangesNext>,
    pub reload: bool,
    pub answered_at_secs: u64,
}
