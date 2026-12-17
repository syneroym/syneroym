//! Server half: offering thumbnails stored at the directory.
//!
//! Each offering keeps at most one thumbnail (for its first image), validated
//! against the signed `thumb_hash`, the 32 KiB cap, and the JPEG header walk.
//! Replaying the current envelope with no thumbnail keeps the stored copy as
//! long as the signed `thumb_hash` still matches.

use serde::{Deserialize, Serialize};
use serde_json::json;
use syneroym_app_host::{
    AppDataLayer, AppHost,
    types::data_layer::{DataLayerError, IndexType},
};
use syneroym_roym_core::{
    disclosure,
    envelope::Response,
    image::{self, ImageError, MAX_THUMB_BYTES, MediaType},
    intent::IntentPayload,
};

use super::{THUMBNAILS, ensure_coll, get_json, idx, put_json};

const MAX_THUMB_B64_LEN: usize = (MAX_THUMB_BYTES as usize * 4).div_ceil(3);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(in crate::app) struct ThumbnailRow {
    pub(in crate::app) record_id: String,
    pub(in crate::app) hash: String,
    pub(in crate::app) data: String,
    pub(in crate::app) received_at_secs: u64,
}

async fn ensure_thumbnails<H: AppHost>(host: &H) -> Result<(), String> {
    ensure_coll(host, THUMBNAILS, &[idx("received_at_secs", IndexType::Numeric)]).await
}

fn mismatch(reason: &str, message: &str) -> Response {
    Response::invalid_params(message)
        .with_data(json!({ "code": "thumbnail-mismatch", "reason": reason }))
}

/// Validates an incoming thumbnail against the signed offering before any
/// write happens.
pub(in crate::app) fn validate_thumbnail(
    thumbnail: Option<&str>,
    payload: &IntentPayload,
) -> Result<Option<(String, String)>, Response> {
    let Some(encoded) = thumbnail else {
        return Ok(None);
    };
    let Some(expected_hash) = payload.images.first().map(|img| img.thumb_hash.as_str()) else {
        return Err(mismatch("no-image", "offering has no image for this thumbnail"));
    };
    if encoded.len() > MAX_THUMB_B64_LEN {
        return Err(mismatch("too-large", "thumbnail exceeds the 32 KiB limit"));
    }
    let bytes = disclosure::decode_base64url(encoded)
        .map_err(|_| mismatch("type", "thumbnail is not valid base64url"))?;
    if bytes.len() > MAX_THUMB_BYTES as usize {
        return Err(mismatch("too-large", "thumbnail exceeds the 32 KiB limit"));
    }
    if image::sha256_hex(&bytes) != expected_hash {
        return Err(mismatch("hash", "thumbnail hash does not match the signed offering"));
    }
    let scanned = match image::scan_thumbnail(&bytes) {
        Ok(scanned) => scanned,
        Err(ImageError::TooLarge) => {
            return Err(mismatch("too-large", "thumbnail dimensions exceed the limit"));
        }
        Err(_) => return Err(mismatch("type", "thumbnail failed image header validation")),
    };
    if scanned.media_type != MediaType::Jpeg {
        return Err(mismatch("type", "thumbnail must be a JPEG"));
    }
    Ok(Some((expected_hash.to_string(), encoded.to_string())))
}

async fn load_row<H: AppHost>(host: &H, intent_id: &str) -> Result<Option<ThumbnailRow>, String> {
    let row = match AppDataLayer::get(host, THUMBNAILS.to_string(), intent_id.to_string()).await {
        Ok(row) => row,
        Err(DataLayerError::CollectionNotFound) => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    match row {
        Some(r) => serde_json::from_slice(&r.payload).map(Some).map_err(|e| e.to_string()),
        None => Ok(None),
    }
}

/// Reads stored thumbnail bytes when `hash` still matches. A missing
/// collection or row means no stored copy, with no schema write.
pub(in crate::app) async fn get_data<H: AppHost>(
    host: &H,
    intent_id: &str,
    expected_hash: &str,
) -> Option<String> {
    let row = get_json::<H, ThumbnailRow>(host, THUMBNAILS, intent_id).await.ok().flatten()?;
    (row.hash == expected_hash).then_some(row.data)
}

/// Stores a newly sent thumbnail, or keeps the stored one when a publish
/// without a thumbnail still signs the same `thumb_hash`.
pub(in crate::app) async fn store_or_keep<H: AppHost>(
    host: &H,
    intent_id: &str,
    record_id: &str,
    validated: Option<(String, String)>,
    payload: &IntentPayload,
    now: u64,
) -> Result<(), String> {
    if let Some((hash, data)) = validated {
        ensure_thumbnails(host).await?;
        let row =
            ThumbnailRow { record_id: record_id.to_string(), hash, data, received_at_secs: now };
        return put_json(host, THUMBNAILS, intent_id, &row).await;
    }
    let Some(mut row) = load_row(host, intent_id).await? else {
        return Ok(());
    };
    let same_thumb = payload.images.first().is_some_and(|image| image.thumb_hash == row.hash);
    if same_thumb {
        row.record_id = record_id.to_string();
        row.received_at_secs = now;
        put_json(host, THUMBNAILS, intent_id, &row).await
    } else {
        delete_for(host, intent_id).await
    }
}

pub(in crate::app) async fn delete_for<H: AppHost>(
    host: &H,
    intent_id: &str,
) -> Result<(), String> {
    match AppDataLayer::delete(host, THUMBNAILS.to_string(), intent_id.to_string()).await {
        Ok(()) | Err(DataLayerError::CollectionNotFound) => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

pub(in crate::app) async fn prune_expired<H: AppHost>(host: &H, floor: u64) -> Result<(), String> {
    match AppDataLayer::delete_many(
        host,
        THUMBNAILS.to_string(),
        json!({ "received_at_secs": { "$lte": floor } }).to_string(),
    )
    .await
    {
        Ok(_) | Err(DataLayerError::CollectionNotFound) => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

pub(in crate::app) async fn clear_all<H: AppHost>(host: &H) -> Result<(), String> {
    match AppDataLayer::delete_many(host, THUMBNAILS.to_string(), json!({}).to_string()).await {
        Ok(_) | Err(DataLayerError::CollectionNotFound) => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}
