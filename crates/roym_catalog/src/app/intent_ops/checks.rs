//! The checks an `intent.set` and `intent.withdraw` run before they store a
//! version: validation, the want's time rules, and the signed size.

use serde_json::{Map, Value, json};
use syneroym_app_host::{AppDataLayer, AppHost, types::data_layer::DataLayerError};
use syneroym_roym_core::{
    envelope::Response,
    intent::{
        IntentError, IntentKind, IntentPayload, IntentStatus, attributes, links::LINK_RELATIONS,
        signed_payload_bytes,
    },
    link::{LINK_TYPE_INTENT, RecordLink},
    record::MAX_PAYLOAD_BYTES,
    taxonomy,
};

use crate::app::INTENTS;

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

/// The link checks run on the owner's node only, before it signs. They need
/// the owner's DID and the owner's offerings, so no verifier runs them. Like
/// [`check_attribute_types`], this is not part of [`before_signing`]:
/// `intent.withdraw` must never refuse to take an offering down because one
/// of its linked offerings was removed.
pub(crate) async fn check_links<H: AppHost>(
    host: &H,
    payload: &IntentPayload,
    owner: &str,
) -> Result<(), Response> {
    for link in &payload.links {
        if !LINK_RELATIONS.contains(&link.relation.as_str()) {
            return Err(link_refusal(
                "link-relation",
                format!("'{}' is not a relation this build knows", link.relation),
                "relation",
                &link.relation,
            ));
        }
        let parsed = match RecordLink::parse(&link.link) {
            Ok(parsed) => parsed,
            Err(_) => {
                return Err(link_refusal(
                    "link-target",
                    "a link names a record of this build".to_string(),
                    "link",
                    &link.link,
                ));
            }
        };
        if parsed.record_type != LINK_TYPE_INTENT
            || (parsed.owner_did == owner && parsed.id == payload.intent_id)
        {
            return Err(link_refusal(
                "link-target",
                "a link names another offering, not this one or another kind of record".to_string(),
                "link",
                &link.link,
            ));
        }
        if parsed.owner_did != owner {
            if link.shop_address.as_ref().is_none_or(|hint| hint.trim().is_empty()) {
                return Err(link_refusal(
                    "link-hint-required",
                    "a link to another person's offering carries that person's shop address"
                        .to_string(),
                    "link",
                    &link.link,
                ));
            }
            continue;
        }
        check_own_target(host, payload, &parsed.id, &link.link).await?;
    }
    Ok(())
}

/// The target row of a link to the owner's own offering, and whether the
/// version being saved may name it. An active offering links only to an active
/// offering; a draft may link to a draft too. A withdrawal may leave any id.
async fn check_own_target<H: AppHost>(
    host: &H,
    payload: &IntentPayload,
    intent_id: &str,
    link_text: &str,
) -> Result<(), Response> {
    #[derive(serde::Deserialize)]
    struct Target {
        kind: IntentKind,
        status: IntentStatus,
    }
    let target = match AppDataLayer::get(host, INTENTS.to_string(), intent_id.to_string()).await {
        Ok(Some(row)) => serde_json::from_slice::<Target>(&row.payload).ok(),
        Ok(None) | Err(DataLayerError::CollectionNotFound) => None,
        Err(e) => return Err(Response::internal_error(e.to_string())),
    };
    let allowed = match target {
        Some(Target { kind: IntentKind::Offer, status }) => match payload.status {
            IntentStatus::Active => status == IntentStatus::Active,
            IntentStatus::Draft => {
                matches!(status, IntentStatus::Draft | IntentStatus::Active)
            }
            IntentStatus::Withdrawn => true,
        },
        _ => false,
    };
    if !allowed {
        return Err(link_refusal(
            "link-unknown",
            "a link names one of the owner's offerings this version may show".to_string(),
            "link",
            link_text,
        ));
    }
    Ok(())
}

fn link_refusal(code: &str, message: String, key: &str, value: &str) -> Response {
    let mut data = Map::new();
    data.insert("code".to_string(), json!(code));
    data.insert("field".to_string(), json!("links"));
    data.insert(key.to_string(), json!(value));
    Response::invalid_params(message).with_data(Value::Object(data))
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
    if let Some(link) = error.data_link() {
        data.insert("link".to_string(), json!(link));
    }
    if data.is_empty() { response } else { response.with_data(Value::Object(data)) }
}

fn too_large(bytes: usize) -> Response {
    Response::invalid_params(format!(
        "intent is {bytes} bytes, over the {MAX_PAYLOAD_BYTES}-byte signed limit"
    ))
    .with_data(json!({ "code": "intent-too-large", "bytes": bytes, "max": MAX_PAYLOAD_BYTES }))
}
