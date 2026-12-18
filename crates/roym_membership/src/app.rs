//! Membership authority application logic, target-independent.

pub mod backup;
pub mod changes;
pub mod credential_ops;
pub mod moderation_ops;
pub mod readers;
pub mod status;
pub mod synorg;

use serde::{Deserialize, Serialize};
use serde_json::json;
use syneroym_app_host::{AppHost, AppSigning};
use syneroym_roym_core::{
    admit,
    envelope::{Request, Response},
    services, signing,
};

use crate::api;

pub const SCHEMA_VERSION: u32 = 2;

pub const SETTINGS: &str = "settings";
pub const MEMBERS: &str = "members";
pub const CREDENTIALS: &str = "credentials";
pub const REVOCATIONS: &str = "revocations";
pub const DECISIONS: &str = "moderation_decisions";
pub const STATUS: &str = "status";
pub const READERS: &str = "readers";

pub(in crate::app) const SETTINGS_KEY: &str = "synorg";

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DidInput {
    pub did: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MemberFilterInput {
    pub member_did: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct RemovedOutput {
    pub removed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct SignedRecordOutput {
    pub record_id: String,
    pub envelope: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct IssuedRecordsOutput {
    pub records: Vec<status::IssuedRecordRow>,
}

pub async fn status<H: AppHost>(_host: &H) -> Result<String, String> {
    Ok(json!({
        "service": services::MEMBERSHIP.name,
        "schema_version": SCHEMA_VERSION,
    })
    .to_string())
}

pub(in crate::app) use syneroym_roym_core::store::{ensure_coll, get_json, idx, put_json};

pub(in crate::app) async fn owner_did_or_node<H: AppHost>(host: &H) -> String {
    match AppSigning::signing_identity(host).await {
        Ok(id) => id.owner_did.unwrap_or(id.signing_did),
        Err(_) => String::new(),
    }
}

/// The DID this authority's signed statements are issued under.
pub(in crate::app) async fn issuer_did<H: AppHost>(host: &H) -> Option<String> {
    signing::owner_did(host).await.ok()
}

pub(crate) fn no_authority() -> Response {
    Response::invalid_params("no-authority").with_data(json!({ "code": "no-authority" }))
}

pub(in crate::app) async fn require_authority<H: AppHost>(host: &H) -> Result<(), Response> {
    match synorg::load_settings(host).await {
        Ok(Some(_)) => Ok(()),
        Ok(None) => Err(no_authority()),
        Err(e) => Err(Response::internal_error(e)),
    }
}

pub async fn invoke<H: AppHost>(host: &H, req: Request) -> Response {
    let Request { method, .. } = &req;
    if let Err(resp) = admit::admit(host, api::WIRE_REACHABLE, method).await {
        return resp;
    }
    if let Some(resp) = readers::require_reader(host, method).await {
        return resp;
    }
    if let Some(resp) = api::dispatch(host, &req).await {
        return resp;
    }
    Response::method_not_found(method)
}
