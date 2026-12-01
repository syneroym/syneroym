//! The signed size of an intent payload, measured the way the signer
//! measures it.

use serde_json::json;
use syneroym_signed_record::canonicalize_json_value;

use crate::intent::IntentPayload;

/// The length of the canonical JSON the signer hashes and bounds.
pub fn signed_payload_bytes(payload: &IntentPayload) -> usize {
    let value = json!(payload);
    serde_json::to_vec(&canonicalize_json_value(&value)).map_or(0, |bytes| bytes.len())
}
