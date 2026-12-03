//! The owner's storefront: one signed record per person, saved and read by
//! the owner, verified by anyone.
//!
//! A storefront has no status: once saved it is served until the owner saves
//! another. It names only active offerings of the owner, so a later
//! withdrawal can leave an id in place but a draft's id never becomes public.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use syneroym_app_host::{
    AppDataLayer, AppHost,
    types::data_layer::{DataLayerError, RecordWriteValue},
};
use syneroym_roym_core::{
    clock,
    envelope::Response,
    intent::{IntentKind, IntentStatus},
    method::{
        NoParams, Reply, VerifyInput,
        storefront::{
            StorefrontGetOutput, StorefrontSetInput, StorefrontVerdict, StorefrontWriteOutput,
        },
        verify_with,
    },
    record::{MAX_PAYLOAD_BYTES, RECORD_STOREFRONT},
    storefront::{self, STOREFRONT_VERSION, StorefrontError, StorefrontPayload},
};

use super::{
    INTENTS, STOREFRONT_HISTORY, STOREFRONT_OWNER, STOREFRONTS, ensure_storefronts, image_ops,
    profile_addresses::addresses_from_profile,
    signed_write::{self, NewRecord, resolve_principal_and_owner},
};

#[cfg(test)]
mod tests;

/// The one current storefront row, keyed by `main`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct StorefrontRow {
    pub(crate) envelope: String,
    pub(crate) record_id: String,
    pub(crate) updated_at_secs: u64,
    pub(crate) version_count: u64,
    #[serde(default)]
    pub(crate) image_hashes: Vec<String>,
}

/// What an `intents` row says about an offering a storefront names.
#[derive(Debug, Deserialize)]
struct IntentState {
    kind: IntentKind,
    status: IntentStatus,
}

/// The current storefront, or `None` when this node has none. A plain `get`
/// with no `ensure_*` call: a read never creates a collection.
pub(crate) async fn load_row<H: AppHost>(host: &H) -> Result<Option<StorefrontRow>, String> {
    let row =
        match AppDataLayer::get(host, STOREFRONTS.to_string(), STOREFRONT_ID.to_string()).await {
            Ok(row) => row,
            Err(DataLayerError::CollectionNotFound) => return Ok(None),
            Err(e) => return Err(e.to_string()),
        };
    match row {
        Some(row) => serde_json::from_slice(&row.payload).map(Some).map_err(|e| e.to_string()),
        None => Ok(None),
    }
}

const STOREFRONT_ID: &str = "main";

pub(crate) async fn set<H: AppHost>(
    host: &H,
    input: StorefrontSetInput,
) -> Reply<StorefrontWriteOutput> {
    let now = clock::now_secs();
    let (principal, owner) = resolve_principal_and_owner(host, now).await?;
    let payload = build_payload(host, input).await?;
    check_shape(&payload)?;
    image_ops::check_stored(host, &payload.images).await?;
    check_active_ids(host, &payload).await?;

    let prior = match load_row(host).await {
        Ok(row) => row,
        Err(e) => return Err(Response::internal_error(e)),
    };
    let prior_hashes = prior.as_ref().map(|row| row.image_hashes.clone()).unwrap_or_default();
    let next_hashes = image_ops::owners::storefront_hashes(&payload);
    if let Err(e) = image_ops::owners::add_owners(host, STOREFRONT_OWNER, &next_hashes, true).await
    {
        return Err(Response::internal_error(e));
    }

    let payload_json =
        serde_json::to_string(&payload).map_err(|e| Response::internal_error(e.to_string()))?;
    let signed = signed_write::sign_draft(
        host,
        NewRecord {
            record_type: RECORD_STOREFRONT,
            version: STOREFRONT_VERSION,
            subject: owner.clone(),
            payload_json,
            supersedes: prior.as_ref().map(|row| row.record_id.clone()),
        },
        principal,
        &owner,
    )
    .await?;

    let next_count = prior.as_ref().map(|row| row.version_count).unwrap_or(0) + 1;
    persist(host, signed.envelope_json, &signed.record_id, next_count, &payload, now).await?;

    let removed: Vec<String> =
        prior_hashes.into_iter().filter(|hash| !next_hashes.contains(hash)).collect();
    if let Err(e) = image_ops::owners::remove_owners(host, STOREFRONT_OWNER, &removed).await {
        return Err(Response::internal_error(format!(
            "the storefront was saved and its old images were not removed: {e}"
        )));
    }

    Ok(StorefrontWriteOutput { record_id: signed.record_id, version_count: next_count })
}

pub(crate) async fn get<H: AppHost>(host: &H, _: NoParams) -> Reply<Option<StorefrontGetOutput>> {
    match load_row(host).await {
        Ok(Some(row)) => Ok(Some(StorefrontGetOutput {
            envelope: row.envelope,
            record_id: row.record_id,
            updated_at_secs: row.updated_at_secs,
            version_count: row.version_count,
        })),
        Ok(None) => Ok(None),
        Err(e) => Err(Response::internal_error(e)),
    }
}

pub(crate) async fn verify<H: AppHost>(_host: &H, input: VerifyInput) -> Reply<StorefrontVerdict> {
    verify_with(input, storefront::verify_envelope)
}

async fn build_payload<H: AppHost>(
    host: &H,
    input: StorefrontSetInput,
) -> Result<StorefrontPayload, Response> {
    let shop_address = match input.shop_address.filter(|value| !value.trim().is_empty()) {
        Some(address) => address,
        None => match addresses_from_profile(host).await {
            Ok(Some(addresses)) => addresses.shop.ok_or_else(shop_address_required)?,
            Ok(None) => return Err(shop_address_required()),
            Err(e) => return Err(Response::internal_error(e)),
        },
    };
    Ok(StorefrontPayload {
        name: input.name,
        lang: input.lang,
        about: input.about,
        images: input.images,
        collections: input.collections,
        featured: input.featured,
        shop_address,
    })
}

fn shop_address_required() -> Response {
    Response::invalid_params(
        "add your shop address to your profile (roymctl roym address prints it)",
    )
    .with_data(json!({ "code": "shop-address-required", "field": "shop_address" }))
}

/// The record's own shape and the signed size, as an offering checks both.
fn check_shape(payload: &StorefrontPayload) -> Result<(), Response> {
    payload.validate().map_err(refusal)?;
    let bytes = storefront::signed_payload_bytes(payload);
    if bytes > MAX_PAYLOAD_BYTES {
        return Err(Response::invalid_params(format!(
            "the storefront is {bytes} bytes, over the {MAX_PAYLOAD_BYTES}-byte signed limit"
        ))
        .with_data(json!({
            "code": "storefront-too-large",
            "bytes": bytes,
            "max": MAX_PAYLOAD_BYTES,
        })));
    }
    Ok(())
}

/// Every id a storefront names must be one of the owner's active offerings.
/// A draft's id would otherwise become public through the storefront, and a
/// stranger could re-derive it from its public slug.
async fn check_active_ids<H: AppHost>(
    host: &H,
    payload: &StorefrontPayload,
) -> Result<(), Response> {
    let collection_ids = payload.collections.iter().flat_map(|collection| &collection.intent_ids);
    for id in collection_ids.chain(&payload.featured) {
        let row = match AppDataLayer::get(host, INTENTS.to_string(), id.clone()).await {
            Ok(Some(row)) => row,
            Ok(None) | Err(DataLayerError::CollectionNotFound) => return Err(unknown_id(id)),
            Err(e) => return Err(Response::internal_error(e.to_string())),
        };
        let state: IntentState = match serde_json::from_slice(&row.payload) {
            Ok(state) => state,
            Err(_) => return Err(unknown_id(id)),
        };
        if state.kind != IntentKind::Offer || state.status != IntentStatus::Active {
            return Err(unknown_id(id));
        }
    }
    Ok(())
}

fn unknown_id(intent_id: &str) -> Response {
    Response::invalid_params("a storefront names only the owner's active offerings")
        .with_data(json!({ "code": "storefront-intent-unknown", "intent_id": intent_id }))
}

fn refusal(error: StorefrontError) -> Response {
    let mut data = Map::new();
    if let Some(code) = error.code() {
        data.insert("code".to_string(), json!(code));
    }
    if let Some(field) = error.field() {
        data.insert("field".to_string(), json!(field));
    }
    if let Some(collection) = error.data_collection() {
        data.insert("collection".to_string(), json!(collection));
    }
    let response = Response::invalid_params(error.message());
    if data.is_empty() { response } else { response.with_data(Value::Object(data)) }
}

/// The pointer row first, then the history row: a crash between the two
/// leaves the pointer on the previous valid version.
async fn persist<H: AppHost>(
    host: &H,
    envelope: String,
    record_id: &str,
    version_count: u64,
    payload: &StorefrontPayload,
    now: u64,
) -> Result<(), Response> {
    if let Err(e) = ensure_storefronts(host).await {
        return Err(Response::internal_error(e));
    }
    let row = StorefrontRow {
        envelope: envelope.clone(),
        record_id: record_id.to_string(),
        updated_at_secs: now,
        version_count,
        image_hashes: image_ops::owners::storefront_hashes(payload),
    };
    let row_bytes =
        serde_json::to_vec(&row).map_err(|e| Response::internal_error(e.to_string()))?;
    if let Err(e) = AppDataLayer::put(
        host,
        STOREFRONTS.to_string(),
        RecordWriteValue { id: STOREFRONT_ID.to_string(), payload: row_bytes },
    )
    .await
    {
        return Err(Response::internal_error(e.to_string()));
    }
    if let Err(e) = AppDataLayer::put(
        host,
        STOREFRONT_HISTORY.to_string(),
        RecordWriteValue { id: record_id.to_string(), payload: envelope.into_bytes() },
    )
    .await
    {
        return Err(Response::internal_error(e.to_string()));
    }
    Ok(())
}
