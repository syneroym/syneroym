//! The checks an `intent.set` and `intent.withdraw` run before they store a
//! version: validation, the want's time rules, and the signed size.

use serde_json::{Value, json};
use syneroym_roym_core::{
    envelope::Response,
    intent::{IntentError, IntentPayload, signed_payload_bytes},
    record::MAX_PAYLOAD_BYTES,
};

/// The refusals before anything is signed.
pub(crate) fn before_signing(payload: &IntentPayload, now: u64) -> Result<(), Response> {
    payload.validate().map_err(refusal)?;
    payload.validate_times(now).map_err(refusal)?;
    let bytes = signed_payload_bytes(payload);
    if bytes > MAX_PAYLOAD_BYTES {
        return Err(too_large(bytes));
    }
    Ok(())
}

/// The time rules run again with the signed envelope's issue time, so a clock
/// step cannot store a want that a verifier refuses.
pub(crate) fn after_signing(payload: &IntentPayload, issued_at_secs: u64) -> Result<(), Response> {
    payload.validate_times(issued_at_secs).map_err(refusal)
}

/// One refusal response, with the code and field a client reads.
pub(crate) fn refusal(error: IntentError) -> Response {
    let response = Response::invalid_params(error.to_string());
    let mut data = serde_json::Map::new();
    if let Some(code) = error.code() {
        data.insert("code".to_string(), json!(code));
    }
    if let Some(field) = error.field() {
        data.insert("field".to_string(), json!(field));
    }
    if let Some(reason) = error.reason() {
        data.insert("reason".to_string(), json!(reason));
    }
    if data.is_empty() { response } else { response.with_data(Value::Object(data)) }
}

fn too_large(bytes: usize) -> Response {
    Response::invalid_params(format!(
        "intent is {bytes} bytes, over the {MAX_PAYLOAD_BYTES}-byte signed limit"
    ))
    .with_data(json!({ "code": "intent-too-large", "bytes": bytes, "max": MAX_PAYLOAD_BYTES }))
}
