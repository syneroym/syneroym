//! Inbox application logic, target-independent. The inbox stores match
//! notifications pushed by the person's own exchanges and holds the
//! allow-list and mutes that decide which of them are kept.

use serde_json::json;
use syneroym_app_host::{
    AppDataLayer, AppHost,
    types::data_layer::{CollectionSchema, IndexDefinition, IndexType},
};
use syneroym_roym_core::{
    admit,
    envelope::{Request, Response},
    services,
    wire_slot::SlotStore,
};

use crate::api;

pub mod allowed;
pub mod list;
pub mod mutes;
pub mod notify;

pub const SCHEMA_VERSION: u32 = 1;
pub const NOTIFICATIONS: &str = "notifications";
pub const ALLOWED: &str = "allowed";
pub const MUTES: &str = "mutes";
pub const WIRE_SLOTS: &str = "wire_slots";
pub(crate) const EVENT_MATCH: &str = "inbox.match";

/// Day counters and the salt live beside every other per-caller limit row.
pub(crate) const INBOX_STORE: SlotStore =
    SlotStore { settings: WIRE_SLOTS, salt_id: "salt", counters: WIRE_SLOTS };

fn idx(field: &str, ty: IndexType) -> IndexDefinition {
    IndexDefinition { field_name: field.to_string(), type_: ty }
}

pub(crate) async fn ensure_notifications<H: AppHost>(host: &H) -> Result<(), String> {
    AppDataLayer::create_collection(
        host,
        CollectionSchema {
            name: NOTIFICATIONS.to_string(),
            indexes: vec![
                idx("received_at_secs", IndexType::Numeric),
                idx("seen", IndexType::Boolean),
            ],
            text_fields: Vec::new(),
        },
    )
    .await
    .map_err(|e| e.to_string())
}

pub(crate) async fn ensure_allowed<H: AppHost>(host: &H) -> Result<(), String> {
    AppDataLayer::create_collection(
        host,
        CollectionSchema {
            name: ALLOWED.to_string(),
            indexes: Vec::new(),
            text_fields: Vec::new(),
        },
    )
    .await
    .map_err(|e| e.to_string())
}

pub(crate) async fn ensure_mutes<H: AppHost>(host: &H) -> Result<(), String> {
    AppDataLayer::create_collection(
        host,
        CollectionSchema {
            name: MUTES.to_string(),
            indexes: vec![idx("intent_id", IndexType::String)],
            text_fields: Vec::new(),
        },
    )
    .await
    .map_err(|e| e.to_string())
}

pub async fn status<H: AppHost>(_host: &H) -> Result<String, String> {
    Ok(json!({
        "service": services::INBOX.name,
        "schema_version": SCHEMA_VERSION,
    })
    .to_string())
}

#[must_use]
pub(crate) fn refused(code: &str) -> Response {
    Response::invalid_params(code)
}

pub async fn invoke<H: AppHost>(host: &H, req: Request) -> Response {
    if let Err(resp) = admit::admit(host, api::WIRE_REACHABLE, &req.method).await {
        return resp;
    }
    if let Some(resp) =
        admit::require_internal_method(host, &req, &["inbox.address", "inbox.set-allowed"]).await
    {
        return resp;
    }
    if let Some(resp) = api::dispatch(host, &req).await {
        return resp;
    }
    Response::method_not_found(&req.method)
}

#[cfg(test)]
mod tests;
