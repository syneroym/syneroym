//! The checks an `intent.set` and `intent.withdraw` run before they store a
//! version: validation, the want's time rules, and the signed size.

use serde_json::{Value, json};
use syneroym_roym_core::{
    envelope::Response,
    intent::{IntentError, IntentPayload, attributes, signed_payload_bytes},
    record::MAX_PAYLOAD_BYTES,
    taxonomy,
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

/// The attribute type check runs on the owner's node only, before it signs.
/// It is not part of [`before_signing`]: `intent.withdraw` goes through that
/// function and must never refuse to take an offering down because this
/// build's taxonomy changed.
pub(crate) fn check_attribute_types(payload: &IntentPayload) -> Result<(), Response> {
    let taxonomy = taxonomy::base()
        .ok_or_else(|| Response::internal_error("the base taxonomy does not parse"))?;
    attributes::check_types(payload, taxonomy).map_err(refusal)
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
    if let Some(attribute) = error.data_attribute() {
        data.insert("attribute".to_string(), json!(attribute));
    }
    if let Some(variant) = error.data_variant() {
        data.insert("variant".to_string(), json!(variant));
    }
    if data.is_empty() { response } else { response.with_data(Value::Object(data)) }
}

fn too_large(bytes: usize) -> Response {
    Response::invalid_params(format!(
        "intent is {bytes} bytes, over the {MAX_PAYLOAD_BYTES}-byte signed limit"
    ))
    .with_data(json!({ "code": "intent-too-large", "bytes": bytes, "max": MAX_PAYLOAD_BYTES }))
}
