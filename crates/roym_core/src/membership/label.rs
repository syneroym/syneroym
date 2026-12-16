//! A result's membership label: the verdict of one trusted authority, or
//! the reason no trusted authority vouched for the member.

use serde::{Deserialize, Serialize};

use super::{MembershipEvidence, MembershipVerdict};

/// One authority's evidence about one member, as a page carries it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MembershipPair {
    pub member_did: String,
    pub issuer_did: String,
    #[serde(default)]
    pub evidence: MembershipEvidence,
}

/// What a searcher is told about a result's membership.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum MembershipLabel {
    Verdict(MembershipVerdict),
    UnknownAuthority { issuer_did: String },
    NoCredential,
}
