//! Shared method input and output types for catalog operations.

use serde::{Deserialize, Serialize};

use crate::intent::{IntentKind, IntentStatus};

/// Input for methods identifying an offering by intent_id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IntentKeyInput {
    pub intent_id: String,
}

/// Output of `intent.get`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntentGetOutput {
    pub envelope: String,
    pub record_id: String,
    pub intent_id: String,
    pub kind: IntentKind,
    pub status: IntentStatus,
    pub updated_at_secs: u64,
}
