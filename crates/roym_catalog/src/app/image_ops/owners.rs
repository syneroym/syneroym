//! The owner list of an image row: who names a hash, and whether that
//! record's current version shows it.
//!
//! The rule these follow: a failure may hide an image or keep a blob, never
//! publish an image or delete one that a record still names. So entries are
//! added before a version is stored and removed after it, and a row and its
//! blob are deleted only when no record and no part still names the hash.

use std::collections::HashSet;

use syneroym_app_host::{AppDataLayer, AppHost, types::data_layer::DataLayerError};
use syneroym_roym_core::{
    image::ImageRef,
    intent::{IntentKind, IntentPayload, IntentStatus},
    storefront::StorefrontPayload,
};

use super::{Owner, get_image_row, put_row};
use crate::app::{IMAGE_PARTS, INTENT_IMAGES, STOREFRONT_OWNER};

/// Every hash one offering version names: each image and each thumbnail, once.
pub(crate) fn hashes(payload: &IntentPayload) -> Vec<String> {
    hashes_of(&payload.images)
}

/// The same for a storefront's images.
pub(crate) fn storefront_hashes(payload: &StorefrontPayload) -> Vec<String> {
    hashes_of(&payload.images)
}

fn hashes_of(images: &[ImageRef]) -> Vec<String> {
    let mut seen = HashSet::new();
    images
        .iter()
        .flat_map(|image| [&image.hash, &image.thumb_hash])
        .filter(|hash| seen.insert((*hash).clone()))
        .cloned()
        .collect()
}

/// Adds or updates this record's entry on each hash. A hash with no row is
/// skipped: the image is not on this node.
pub(crate) async fn add_owners<H: AppHost>(
    host: &H,
    intent_id: &str,
    hashes: &[String],
    shown: bool,
) -> Result<(), String> {
    for hash in hashes {
        let Some(mut row) = read_row(host, hash).await? else { continue };
        match row.owners.iter_mut().find(|o| o.owner_id == intent_id) {
            Some(owner) => owner.shown = shown,
            None => row.owners.push(Owner { owner_id: intent_id.to_string(), shown }),
        }
        put_row(host, INTENT_IMAGES, hash, &row).await?;
    }
    Ok(())
}

/// Removes this record's entry from each hash, then deletes a row and its
/// blob that nothing names any more.
pub(crate) async fn remove_owners<H: AppHost>(
    host: &H,
    intent_id: &str,
    hashes: &[String],
) -> Result<(), String> {
    for hash in hashes {
        let Some(mut row) = read_row(host, hash).await? else { continue };
        row.owners.retain(|o| o.owner_id != intent_id);
        if !row.owners.is_empty() || part_row_exists(host, hash).await? {
            put_row(host, INTENT_IMAGES, hash, &row).await?;
            continue;
        }
        if let Err(e) = AppDataLayer::delete(host, INTENT_IMAGES.to_string(), hash.clone()).await {
            return Err(e.to_string());
        }
        host.delete_blob(hash.clone()).await.map_err(|e| format!("{e:?}"))?;
    }
    Ok(())
}

/// The owner step of a backup restore: the same update `intent.set` runs,
/// with the row the import replaced as the prior version.
pub(crate) async fn update_after_import<H: AppHost>(
    host: &H,
    intent_id: &str,
    prior: Option<&IntentPayload>,
    next: &IntentPayload,
) -> Result<(), String> {
    let next_hashes = hashes(next);
    let shown = next.kind == IntentKind::Offer && next.status == IntentStatus::Active;
    add_owners(host, intent_id, &next_hashes, shown).await?;
    let prior_hashes = prior.map(hashes).unwrap_or_default();
    let removed: Vec<String> =
        prior_hashes.into_iter().filter(|hash| !next_hashes.contains(hash)).collect();
    remove_owners(host, intent_id, &removed).await
}

/// The storefront's own restore step. A storefront has no kind or status, so
/// its entry is always shown.
pub(crate) async fn update_after_storefront_import<H: AppHost>(
    host: &H,
    prior: Option<&StorefrontPayload>,
    next: &StorefrontPayload,
) -> Result<(), String> {
    let next_hashes = storefront_hashes(next);
    add_owners(host, STOREFRONT_OWNER, &next_hashes, true).await?;
    let prior_hashes = prior.map(storefront_hashes).unwrap_or_default();
    let removed: Vec<String> =
        prior_hashes.into_iter().filter(|hash| !next_hashes.contains(hash)).collect();
    remove_owners(host, STOREFRONT_OWNER, &removed).await
}

async fn read_row<H: AppHost>(host: &H, hash: &str) -> Result<Option<super::ImageRow>, String> {
    match get_image_row(host, hash).await {
        Ok(row) => Ok(row),
        Err(DataLayerError::CollectionNotFound) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

async fn part_row_exists<H: AppHost>(host: &H, hash: &str) -> Result<bool, String> {
    match AppDataLayer::get(host, IMAGE_PARTS.to_string(), hash.to_string()).await {
        Ok(row) => Ok(row.is_some()),
        Err(DataLayerError::CollectionNotFound) => Ok(false),
        Err(e) => Err(e.to_string()),
    }
}
