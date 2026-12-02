//! `shop.image`: one part of an image that another node may read by hash.
//!
//! The method is in `catalog`'s admit table, so a stranger reaches it. It
//! reads nothing but the image row and the `intents` rows of the image's
//! owners, and it creates no collection: a call for a hash this node never
//! stored costs one row read and answers `image-not-found`.

use serde::Deserialize;
use syneroym_app_host::{AppDataLayer, AppHost, types::data_layer::DataLayerError};
use syneroym_roym_core::{
    envelope::Response,
    image::{self, MAX_SERVE_CHECKS},
    intent::{IntentKind, IntentStatus},
    method::{
        Reply,
        shop::{ImageReadInput, ImageReadOutput},
    },
};

use super::{
    INTENTS,
    image_ops::{self, get_image_row, read_part},
};

#[cfg(test)]
mod tests;

/// The three fields of an `intents` row that decide whether an image is
/// served. The row holds more; serde ignores what is not named here.
#[derive(Debug, Deserialize)]
pub(crate) struct ServeView {
    kind: IntentKind,
    status: IntentStatus,
    #[serde(default)]
    image_hashes: Vec<String>,
}

/// Whether this record's current version shows the hash: an active offering
/// that names it. A want, a draft, a withdrawn version, or a row written
/// before images existed serves nothing.
pub(crate) fn owner_serves(view: &ServeView, hash: &str) -> bool {
    view.kind == IntentKind::Offer
        && view.status == IntentStatus::Active
        && view.image_hashes.iter().any(|held| held == hash)
}

pub(crate) async fn image<H: AppHost>(host: &H, input: ImageReadInput) -> Reply<ImageReadOutput> {
    if !image::is_hash(&input.hash) {
        return Err(Response::invalid_params("hash is not 64 lowercase hex characters"));
    }
    let row = match get_image_row(host, &input.hash).await {
        Ok(Some(row)) => row,
        Ok(None) | Err(DataLayerError::CollectionNotFound) => {
            return Err(image_ops::image_not_found());
        }
        Err(e) => return Err(Response::internal_error(e.to_string())),
    };
    if !served_by_an_owner(host, &row.owners, &input.hash).await {
        return Err(image_ops::image_not_found());
    }
    read_part(host, row, input.offset).await
}

/// Reads the `intents` row of each candidate owner, entries marked `shown`
/// first, at most [`MAX_SERVE_CHECKS`] of them. The flag only orders the
/// read; the row itself decides.
async fn served_by_an_owner<H: AppHost>(host: &H, owners: &[image_ops::Owner], hash: &str) -> bool {
    let mut candidates: Vec<&image_ops::Owner> = owners.iter().collect();
    candidates.sort_by_key(|owner| !owner.shown);
    for owner in candidates.into_iter().take(MAX_SERVE_CHECKS) {
        if owner_row_serves(host, &owner.intent_id, hash).await {
            return true;
        }
    }
    false
}

/// A plain `get`, with no `ensure_*` call, so a stranger's call never runs a
/// schema write. A missing collection, a missing row, a row that does not
/// parse and a row written before images existed all count as an owner that
/// does not serve.
async fn owner_row_serves<H: AppHost>(host: &H, intent_id: &str, hash: &str) -> bool {
    let row = match AppDataLayer::get(host, INTENTS.to_string(), intent_id.to_string()).await {
        Ok(Some(row)) => row,
        Ok(None) | Err(_) => return false,
    };
    match serde_json::from_slice::<ServeView>(&row.payload) {
        Ok(view) => owner_serves(&view, hash),
        Err(_) => false,
    }
}
