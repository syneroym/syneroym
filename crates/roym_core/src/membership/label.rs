//! A result's membership label: the verdict of one trusted authority, or
//! the reason no trusted authority vouched for the member. Every verdict
//! names the authority that judged it, so the person can ask that authority
//! to check the member again.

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
    Verdict {
        /// The trusted authority whose evidence produced the verdict.
        issuer_did: String,
        #[serde(flatten)]
        verdict: MembershipVerdict,
    },
    UnknownAuthority {
        issuer_did: String,
    },
    NoCredential,
}

impl MembershipLabel {
    /// The trusted authority that produced this label, when a verdict did.
    pub fn verdict_issuer(&self) -> Option<&str> {
        match self {
            Self::Verdict { issuer_did, .. } => Some(issuer_did),
            Self::UnknownAuthority { .. } | Self::NoCredential => None,
        }
    }
}
