//! Directory/exchange service application logic, target-independent.

pub mod admission;
pub mod backup;
pub mod browse_ops;
mod checked_page;
pub mod client_find;
pub mod client_runs;
pub mod client_sources;
pub mod drive;
pub mod held;
pub mod hide_ops;
pub mod publication_ops;
mod remote_call;
pub mod search_ops;
pub mod shop_browse;
pub mod shop_call;
pub mod status_cache;
pub mod synorg;
mod thumbnail_ops;
pub mod trust;

use serde::{Deserialize, Serialize};
use serde_json::json;
use syneroym_app_host::{
    AppDataLayer, AppHost, AppSigning,
    types::data_layer::{CollectionSchema, IndexDefinition, IndexType},
};
use syneroym_roym_core::{
    admit,
    directory::DIRECTORY_SCHEMA_VERSION,
    envelope::{Request, Response},
    services, signing,
};

use crate::api;

pub const SCHEMA_VERSION: u32 = DIRECTORY_SCHEMA_VERSION;

pub const SETTINGS: &str = "settings";
pub const PUBLICATIONS: &str = "publications";
pub const SEARCH_INDEX: &str = "search_index";
pub const THUMBNAILS: &str = "thumbnails";
pub const PUBLICATION_LOG: &str = "publication_log";
pub const SOURCES: &str = "sources";
pub const SEARCH_RUNS: &str = "search_runs";
pub const RUNS: &str = "runs";
pub const HELD_MEMBERSHIPS: &str = "held_memberships";
pub const TRUSTED_AUTHORITIES: &str = "trusted_authorities";
pub const STATUS_CACHE: &str = "status_cache";
pub const AUTHORITY_STATE: &str = "authority_state";
pub const DECISIONS: &str = "decisions";
/// Transient per-node bookkeeping (the retention-prune rate marker and the
/// pending policy rewrite cursor). Deliberately its own collection: it must
/// never ride into an `export` bundle.
pub const NODE_STATE: &str = "node_state";

pub(in crate::app) const SETTINGS_KEY: &str = "synorg";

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

pub async fn status<H: AppHost>(_host: &H) -> Result<String, String> {
    Ok(json!({
        "service": services::DIRECTORY.name,
        "schema_version": SCHEMA_VERSION,
    })
    .to_string())
}

pub(in crate::app) async fn ensure_coll<H: AppHost>(
    host: &H,
    name: &str,
    indexes: &[IndexDefinition],
) -> Result<(), String> {
    syneroym_roym_core::store::ensure_coll(host, name, indexes).await
}

pub(in crate::app) fn idx(field: &str, ty: IndexType) -> IndexDefinition {
    syneroym_roym_core::store::idx(field, ty)
}

pub(in crate::app) async fn put_json<H: AppHost>(
    host: &H,
    collection: &str,
    id: &str,
    value: &impl Serialize,
) -> Result<(), String> {
    syneroym_roym_core::store::put_json(host, collection, id, value).await
}

pub(in crate::app) async fn get_json<H: AppHost, T: for<'de> Deserialize<'de>>(
    host: &H,
    collection: &str,
    id: &str,
) -> Result<Option<T>, String> {
    syneroym_roym_core::store::get_json(host, collection, id).await
}

pub(in crate::app) const SEARCH_TEXT_FIELDS: [&str; 1] = ["text"];

/// `search_index` with its text field. Every place that creates the
/// collection calls this, so the text index exists before the first row.
pub(in crate::app) async fn ensure_search_index<H: AppHost>(host: &H) -> Result<(), String> {
    AppDataLayer::create_collection(
        host,
        CollectionSchema {
            name: SEARCH_INDEX.to_string(),
            indexes: search_index_indexes().to_vec(),
            text_fields: SEARCH_TEXT_FIELDS.iter().map(|&s| s.to_string()).collect(),
        },
    )
    .await
    .map_err(|e| e.to_string())
}

pub(in crate::app) fn search_runs_indexes() -> [IndexDefinition; 2] {
    [idx("run_id", IndexType::String), idx("at_secs", IndexType::Numeric)]
}

pub(in crate::app) fn search_index_indexes() -> [IndexDefinition; 4] {
    [
        idx("intent_id", IndexType::String),
        idx("status", IndexType::String),
        idx("issuer", IndexType::String),
        idx("listed_until_secs", IndexType::Numeric),
    ]
}

pub(in crate::app) async fn owner_did_or_node<H: AppHost>(host: &H) -> String {
    match AppSigning::signing_identity(host).await {
        Ok(id) => id.owner_did.unwrap_or(id.signing_did),
        Err(_) => String::new(),
    }
}

/// The DID this SynOrg's signed statements are issued under.
pub(in crate::app) async fn issuer_did<H: AppHost>(host: &H) -> Option<String> {
    signing::owner_did(host).await.ok()
}

pub(crate) fn no_exchange() -> Response {
    Response::invalid_params("no-exchange").with_data(json!({ "code": "no-exchange" }))
}

pub async fn invoke<H: AppHost>(host: &H, req: Request) -> Response {
    if let Err(resp) = admit::admit(host, api::WIRE_REACHABLE, &req.method).await {
        return resp;
    }
    if let Some(resp) = api::dispatch(host, &req).await {
        return resp;
    }
    Response::method_not_found(&req.method)
}
