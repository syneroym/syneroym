//! The answer a browse method sends. The client trusts only the signed
//! envelope inside each result; every other field is the source's claim.

use serde::{Deserialize, Serialize};

use crate::{
    browse::{AreaMatch, Facets, ItemPrice},
    membership::{MembershipLabel, MembershipPair},
    method::exchange::{FriendRef, friends::SearchPart},
};

/// One browse call's answer.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BrowseOutput {
    pub results: Vec<BrowseResult>,
    pub facets: Facets,
    /// An exchange sends each member's evidence from each authority once.
    /// A shop sends none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub memberships: Vec<MembershipPair>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
    pub truncated: Truncated,
    pub skipped_currency: SkippedCurrency,
    pub answered_at_secs: u64,
    /// The exchange that answered. A shop sends none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// The friend exchanges of the exchange that answered.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub friends: Vec<FriendRef>,
    /// What each friend gave, when the search was forwarded.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<SearchPart>,
}

/// One result: the signed offering, unchanged, plus the fields the source
/// adds. The client checks those fields against the verified payload.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BrowseResult {
    pub intent_id: String,
    pub record_id: String,
    pub envelope: String,
    pub issued_at_secs: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variant_ids: Vec<String>,
    pub area_match: AreaMatch,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumb: Option<ResultThumb>,
    /// The exchanges that hold this same version, when the answer joins
    /// friends' results. Empty means only the exchange that answered.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<String>,
}

/// The picture's hash and where the bytes came from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResultThumb {
    pub hash: String,
    pub source: ThumbSource,
    /// The bytes as unpadded base64url. Present only when the query asked
    /// for them and the source could read them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThumbSource {
    Shop,
    Exchange,
}

/// Which reads stopped at their limit, so the answer covers only that part.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Truncated {
    pub results: bool,
    pub facets: bool,
}

/// How many matching offerings are in another currency. A hint, not a
/// total.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkippedCurrency {
    pub count: u32,
    pub at_least: bool,
}

/// One result checked on this node. The id, title and price come from the
/// verified payload, never from the wrapper.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResultCheck {
    /// False when the envelope did not verify; the other fields then carry
    /// only what the wrapper said.
    pub verified: bool,
    pub intent_id: String,
    /// The envelope's issuer. Absent when the envelope did not verify.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issuer: Option<String>,
    pub title: String,
    pub price: Option<ItemPrice>,
    /// The area match computed from the verified payload and the query.
    pub area_match: AreaMatch,
    /// The routing id of the owner's `catalog`, from the verified payload.
    pub shop_address: Option<String>,
    /// Whether the verified payload has complete terms for agree as listed.
    #[serde(default)]
    pub can_agree_as_listed: bool,
    pub matches_query: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variant_ids: Vec<String>,
    pub thumb_ok: bool,
    /// This node's membership label from the exchange's signed evidence.
    /// Absent for a shop browse.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub membership: Option<MembershipLabel>,
}

impl ResultCheck {
    /// A result whose envelope did not verify. Nothing in it is trusted.
    pub fn unverified(intent_id: impl Into<String>) -> Self {
        Self {
            verified: false,
            intent_id: intent_id.into(),
            issuer: None,
            title: String::new(),
            price: None,
            area_match: AreaMatch::NoAreaStated,
            shop_address: None,
            can_agree_as_listed: false,
            matches_query: false,
            variant_ids: Vec::new(),
            thumb_ok: false,
            membership: None,
        }
    }
}
