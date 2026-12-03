//! The links one offering may carry to other records.
//!
//! Every verifier checks the shape. The owner's node additionally checks the
//! relation code and the target, because those need the owner's DID and the
//! owner's offerings.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::{
    intent::{IntentError, MAX_SHOP_ADDRESS_LEN, valid_token},
    link::RecordLink,
};

/// The most links one offering may carry.
pub const MAX_LINKS: usize = 16;
/// The longest a relation code may be.
pub const MAX_RELATION_LEN: usize = 32;
/// The relation codes the owner's node accepts when it saves an offering.
pub const LINK_RELATIONS: [&str; 4] = ["related", "accessory", "alternative", "part-of"];

/// One link from an offering to another record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntentLink {
    /// A code of `[a-z0-9-]`, 1 to 32 characters.
    pub relation: String,
    /// A record link.
    pub link: String,
    /// The routing id of the target owner's `catalog`, needed when the target
    /// belongs to another person.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shop_address: Option<String>,
}

/// The shape rules every node checks: the count, a token relation, a parsed
/// link, a bounded hint, and no pair of relation and link twice.
pub(crate) fn validate(links: &[IntentLink]) -> Result<(), IntentError> {
    if links.len() > MAX_LINKS {
        return Err(IntentError::LinksTooMany);
    }
    let mut seen = HashSet::with_capacity(links.len());
    for link in links {
        if !valid_token(&link.relation, MAX_RELATION_LEN)
            || RecordLink::parse(&link.link).is_err()
            || link
                .shop_address
                .as_ref()
                .is_some_and(|hint| hint.trim().is_empty() || hint.len() > MAX_SHOP_ADDRESS_LEN)
        {
            return Err(IntentError::LinkShape(link.link.clone()));
        }
        if !seen.insert((link.relation.clone(), link.link.clone())) {
            return Err(IntentError::LinkShape(link.link.clone()));
        }
    }
    Ok(())
}
