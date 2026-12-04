//! Catalog service application logic, target-independent.
//!
//! The offering owner's intent: a signed `intent` record with a stable
//! content-derived id, edited only by producing a new version that
//! `supersedes` the last, plus the catalog-side publication limiter.

use serde_json::json;
use syneroym_app_host::{
    AppDataLayer, AppHost,
    types::data_layer::{CollectionSchema, IndexDefinition, IndexType},
};
use syneroym_roym_core::{
    admit,
    envelope::{Request, Response},
    services,
};

use crate::api;

/// Version 2 gave the service its first state. Version 3 renames the
/// service-location values inside signed offerings. Version 4 makes an offering
/// name its extension, and `booking.mode` is gone, so an older bundle is
/// refused. Version 5 moves slots to the scheduling service. Version 6
/// renames the record to `intent` and its collections, backup section and
/// stored ids with it. Version 7 gives the record a `kind`, a price and
/// in-return terms, so a stored row carries the kind and an older bundle is
/// refused. Version 8 adds the image collections and the image hashes an
/// `intents` row carries, so an older bundle is refused. Version 9 stores the
/// offering's attribute values and variants, so an older bundle that drops
/// them is refused. Version 10 stores the storefront and its history, the
/// offering's links and the renamed image owner field, so an older bundle is
/// refused. Version 11 adds the browse columns to each `intents` row and the
/// `intent_browse` rows a browse scan reads, so an older bundle is refused.
pub const SCHEMA_VERSION: u32 = 11;

pub const INTENTS: &str = "intents";
pub const INTENT_HISTORY: &str = "intent_history";
/// One row per offering, keyed by `intent_id`: the browse columns and the
/// projection a browse scan needs, with no signed envelope.
pub const INTENT_BROWSE: &str = "intent_browse";
/// The one current storefront, keyed by its fixed id `main`.
pub const STOREFRONTS: &str = "storefronts";
/// One row per signed storefront version, keyed by `record_id`.
pub const STOREFRONT_HISTORY: &str = "storefront_history";
/// The image owner id of the current storefront.
pub(crate) const STOREFRONT_OWNER: &str = "storefront";
/// One row per stored image or thumbnail hash.
pub const INTENT_IMAGES: &str = "intent_images";
/// One row per uploaded part, until a join consumes it.
pub const IMAGE_PARTS: &str = "image_parts";
pub const PUBLICATIONS: &str = "publications";
pub const SETTINGS: &str = "settings";
pub const PUBLICATION_LIMITS_KEY: &str = "publication_limits";

pub async fn status<H: AppHost>(_host: &H) -> Result<String, String> {
    Ok(json!({
        "service": services::CATALOG.name,
        "schema_version": SCHEMA_VERSION,
    })
    .to_string())
}

pub(crate) async fn ensure_coll<H: AppHost>(
    host: &H,
    name: &str,
    indexes: &[IndexDefinition],
) -> Result<(), String> {
    AppDataLayer::create_collection(
        host,
        CollectionSchema { name: name.to_string(), indexes: indexes.to_vec(), text_fields: vec![] },
    )
    .await
    .map_err(|e| e.to_string())
}

pub(crate) fn idx(field: &str, ty: IndexType) -> IndexDefinition {
    IndexDefinition { field_name: field.to_string(), type_: ty }
}

pub(crate) async fn ensure_intents<H: AppHost>(host: &H) -> Result<(), String> {
    ensure_coll(
        host,
        INTENTS,
        &[
            idx("kind", IndexType::String),
            idx("status", IndexType::String),
            idx("updated_at_secs", IndexType::Numeric),
        ],
    )
    .await
}

/// Creates the two image collections. Only the upload methods call this, so a
/// read never runs a schema write.
pub(crate) async fn ensure_images<H: AppHost>(host: &H) -> Result<(), String> {
    ensure_coll(host, IMAGE_PARTS, &[]).await?;
    ensure_coll(host, INTENT_IMAGES, &[]).await
}

/// Creates the two storefront collections.
pub(crate) async fn ensure_storefronts<H: AppHost>(host: &H) -> Result<(), String> {
    ensure_coll(host, STOREFRONTS, &[]).await?;
    ensure_coll(host, STOREFRONT_HISTORY, &[]).await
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

pub(crate) mod backup;
pub(crate) mod browse_ops;
pub(crate) mod image_ops;
pub(crate) mod intent_ops;
pub(crate) mod limits;
pub(crate) mod profile_addresses;
pub(crate) mod shop_ops;
pub(crate) mod signed_write;
pub(crate) mod storefront_ops;
