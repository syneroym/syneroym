//! Shared method input and output types for catalog operations.

use serde::{Deserialize, Serialize};

use crate::intent::IntentStatus;

/// Input for methods identifying a listing by listing_id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IntentKeyInput {
    #[serde(rename = "listing_id")]
    pub intent_id: String,
}

/// Output of `listing.get`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntentGetOutput {
    pub envelope: String,
    pub record_id: String,
    #[serde(rename = "listing_id")]
    pub intent_id: String,
    pub status: IntentStatus,
    pub updated_at_secs: u64,
}
