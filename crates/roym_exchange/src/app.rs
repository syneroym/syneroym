//! Exchange service application logic, target-independent.
//!
//! One service, two halves, never sharing a collection: the **server**
//! half (an exchange's own settings, publications and browse index) and the
//! **client** half (this person's own list of exchanges, the fan-out,
//! and the merge). The server half admits a stranger's signed bytes; the
//! client half never talks to a stranger directly -- it asks the node to
//! make one bounded call per exchange and reads back what the node
//! verified.

pub mod admission;
pub mod backup;
pub mod browse_ops;
mod checked_page;
pub mod client_find;
pub mod client_find_for_want;
pub mod client_runs;
pub mod client_sources;
mod counts;
pub mod drive;
pub mod evidence;
pub mod forward_search;
mod forwarding;
pub mod friends;
pub mod held;
pub mod hide_ops;
pub mod matching_jobs;
pub mod open_to;
pub mod publication_ops;
pub mod published_to;
pub mod reach;
mod remote_call;
pub mod reputation_client;
pub mod search_ops;
pub mod shop_browse;
pub mod shop_call;
pub mod status_cache;
pub mod synorg;
mod thumbnail_ops;
pub mod trust;
pub(crate) mod warning_log;

use serde::{Deserialize, Serialize};
use serde_json::json;
use syneroym_app_host::{
    AppDataLayer, AppHost, AppSigning,
    types::data_layer::{CollectionSchema, IndexDefinition, IndexType},
};
use syneroym_roym_core::{
    admit,
    envelope::{Request, Response},
    services, signing, store,
    wire_slot::SlotStore,
};

use crate::api;

/// The exchange bundle schema version. Bump when a stored exchange row changes
/// meaning, so an older bundle is refused instead of failing row by row.
pub const SCHEMA_VERSION: u32 = 15;

pub const SETTINGS: &str = "settings";
pub const PUBLICATIONS: &str = "publications";
pub const SEARCH_INDEX: &str = "search_index";
pub const THUMBNAILS: &str = "thumbnails";
pub const PUBLICATION_LOG: &str = "publication_log";
pub const WITHDRAWALS: &str = "withdrawals";
pub const PUBLISHED_TO: &str = "published_to";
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
/// never ride into an `export` bundle, where a stale or future `at_secs`
/// from another node would skew the importing node's prune schedule.
pub const NODE_STATE: &str = "node_state";
/// Per-caller wire slots and the salt that maps a caller DID to one.
pub const WIRE_SLOTS: &str = "wire_slots";
/// One queued match job per intent; node-local work, never exported.
pub const MATCH_JOBS: &str = "match_jobs";
/// One row per notification to send, poll or remember; node-local.
pub const NOTIFY_QUEUE: &str = "notify_queue";
/// A final notification refusal, keyed by receiver address and own intent.
pub const NOTIFY_STOPS: &str = "notify_stops";
/// The wants friend exchanges passed on. They are kept apart from the
/// publications, so no search reads them.
pub const FORWARDED_WANTS: &str = "forwarded_wants";
/// One row for each call kept for a friend exchange; node-local.
pub const FRIEND_SENDS: &str = "friend_sends";
/// The records this node sends to home exchanges, one row each. In no export:
/// `transaction` keeps the record and sends it again when it is not known here.
pub const REPUTATION_SENDS: &str = "reputation_sends";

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
        "service": services::EXCHANGE.name,
        "schema_version": SCHEMA_VERSION,
    })
    .to_string())
}

pub(in crate::app) async fn ensure_coll<H: AppHost>(
    host: &H,
    name: &str,
    indexes: &[IndexDefinition],
) -> Result<(), String> {
    store::ensure_coll(host, name, indexes).await
}

pub(in crate::app) fn idx(field: &str, ty: IndexType) -> IndexDefinition {
    store::idx(field, ty)
}

pub(in crate::app) async fn put_json<H: AppHost>(
    host: &H,
    collection: &str,
    id: &str,
    value: &impl Serialize,
) -> Result<(), String> {
    store::put_json(host, collection, id, value).await
}

pub(in crate::app) async fn get_json<H: AppHost, T: for<'de> Deserialize<'de>>(
    host: &H,
    collection: &str,
    id: &str,
) -> Result<Option<T>, String> {
    store::get_json(host, collection, id).await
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

/// `search_runs` rows are per-run working state. `run_id` is the filter
/// `run-envelope` narrows on; `at_secs` is the field
/// `begin_run` prunes by. Both halves of the service that touch this
/// collection create it with the same indexes.
pub(in crate::app) fn search_runs_indexes() -> [IndexDefinition; 2] {
    [idx("run_id", IndexType::String), idx("at_secs", IndexType::Numeric)]
}

/// `SEARCH_INDEX` is created with these everywhere it is created (a
/// literal list here would let one call site's indexes drift from
/// another's). `issuer` backs `rewrite_listed_windows`'s per-member
/// query, `intent_id`/`status` back the plain offering lookups, and
/// `listed_until_secs` backs the host-side listed-window filter.
pub(in crate::app) fn search_index_indexes() -> [IndexDefinition; 6] {
    [
        idx("intent_id", IndexType::String),
        idx("status", IndexType::String),
        idx("issuer", IndexType::String),
        idx("listed_until_secs", IndexType::Numeric),
        idx("kind", IndexType::String),
        idx("notify", IndexType::Boolean),
    ]
}

pub(in crate::app) async fn owner_did_or_node<H: AppHost>(host: &H) -> String {
    match AppSigning::signing_identity(host).await {
        Ok(id) => id.owner_did.unwrap_or(id.signing_did),
        Err(_) => String::new(),
    }
}

/// The DID this SynOrg's signed statements are issued under: the
/// installation's recorded owner. `None` when there is no owner -- such a
/// node can run an exchange but can issue nothing.
pub(in crate::app) async fn issuer_did<H: AppHost>(host: &H) -> Option<String> {
    signing::owner_did(host).await.ok()
}

pub(crate) fn no_exchange() -> Response {
    Response::invalid_params("no-exchange").with_data(json!({ "code": "no-exchange" }))
}

pub(crate) const WIRE_SLOT_LIMIT: u64 = 600;
pub const WIRE_SLOT_STORE: SlotStore =
    SlotStore { settings: WIRE_SLOTS, salt_id: "salt", counters: WIRE_SLOTS };

pub async fn invoke<H: AppHost>(host: &H, req: Request) -> Response {
    let caller = match admit::admit(host, api::WIRE_REACHABLE, &req.method).await {
        Ok(caller) => caller,
        Err(resp) => return resp,
    };
    let is_wire = api::WIRE_REACHABLE.iter().any(|(name, _)| *name == req.method);
    let counted_apart = api::COUNTED_APART.iter().find(|name| **name == req.method).copied();
    let counted_apart = counted_apart.map(|name| (name, &req.params));
    if is_wire && let Err(resp) = forwarding::wire_limits(host, counted_apart, &caller).await {
        return resp;
    }
    if let Some(resp) = api::dispatch(host, &req).await {
        return resp;
    }
    Response::method_not_found(&req.method)
}
