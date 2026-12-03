//! The image upload and read methods of `catalog`: parts, the joined image,
//! its thumbnail, and the row that names them.
//!
//! An upload arrives in parts because the Hub's route to its own node caps a
//! request at 1 MiB. Each part is stored as its own blob until the join, so a
//! stopped call leaves blobs that cost storage and nothing else.

use serde::{Deserialize, Serialize};
use serde_json::json;
use syneroym_app_host::{
    AppBlobReader, AppDataLayer, AppHost,
    types::{
        blob_store::BlobError,
        data_layer::{DataLayerError, RecordWriteValue},
    },
};
use syneroym_roym_core::{
    clock,
    disclosure::{decode_base64url, encode_base64url},
    envelope::Response,
    image::{
        self, IMAGE_PART_BYTES, ImageError, ImageRef, MAX_IMAGE_BYTES, MAX_IMAGE_PARTS,
        MAX_THUMB_BYTES, MediaType, READ_PART_BYTES, Scanned,
    },
    method::{
        Reply,
        shop::{
            ImagePartInput, ImagePartOutput, ImagePutInput, ImagePutOutput, ImageReadInput,
            ImageReadOutput,
        },
    },
};

use super::{IMAGE_PARTS, INTENT_IMAGES, ensure_images};

pub(crate) mod owners;

#[cfg(test)]
mod tests;

/// One uploaded part, so a later join can find it by hash.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct PartRow {
    hash: String,
    bytes: u64,
    created_at_secs: u64,
}

/// Who names an image, and whether that record's current version shows it.
/// `shown` is a hint for which owner rows to read first, never a decision.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Owner {
    /// An `intent_id`, or the word `storefront`.
    pub(crate) owner_id: String,
    pub(crate) shown: bool,
}

/// One row per image or thumbnail hash. A row may hold both roles: an image
/// that is already small enough gives the same bytes as its thumbnail, and
/// bytes stored as a thumbnail may later be uploaded as a full image.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct ImageRow {
    pub(crate) hash: String,
    pub(crate) media_type: MediaType,
    pub(crate) bytes: u64,
    pub(crate) width: u32,
    pub(crate) height: u32,
    /// The hash of the image this row is a thumbnail of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) thumb_of: Option<String>,
    /// The hash of this image's thumbnail.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) thumb_hash: Option<String>,
    #[serde(default)]
    pub(crate) owners: Vec<Owner>,
    pub(crate) created_at_secs: u64,
}

/// `invalid_params` with a refusal code a client reads.
fn refusal(message: impl Into<String>, code: &str) -> Response {
    Response::invalid_params(message).with_data(json!({ "code": code }))
}

pub(crate) fn storage_full() -> Response {
    refusal("the image store is full", "storage-full")
}

pub(crate) fn image_part_unknown() -> Response {
    refusal("an image part is no longer stored; upload it again", "image-part-unknown")
}

pub(crate) fn image_not_found() -> Response {
    refusal("no such image", "image-not-found")
}

fn image_too_large(which: &str) -> Response {
    refusal("the image is larger than the limit", "image-too-large")
        .with_data(json!({ "code": "image-too-large", "image": which }))
}

fn image_type(which: &str, detail: &str) -> Response {
    refusal(detail, "image-type").with_data(json!({ "code": "image-type", "image": which }))
}

/// One part's blob failed. A part whose blob is gone is uploaded again.
pub(crate) fn blob_error_response(error: BlobError) -> Response {
    match error {
        BlobError::QuotaExceeded => storage_full(),
        BlobError::NotFound => image_part_unknown(),
        BlobError::Internal(text) => Response::internal_error(text),
    }
}

/// The walk refused a picture. `which` is `full`, `thumb` or `part`.
fn scan_error_response(error: ImageError, which: &str) -> Response {
    match error {
        ImageError::NotAnImage => image_type(which, "not a readable JPEG, PNG or WebP"),
        ImageError::TooLarge => image_too_large(which),
        ImageError::Metadata(segment) => {
            refusal(format!("the image carries {segment} metadata"), "image-metadata")
                .with_data(json!({ "code": "image-metadata", "segment": segment, "image": which }))
        }
    }
}

pub(super) async fn put_row<H: AppHost, T: Serialize>(
    host: &H,
    collection: &str,
    id: &str,
    value: &T,
) -> Result<(), String> {
    let payload = serde_json::to_vec(value).map_err(|e| e.to_string())?;
    AppDataLayer::put(
        host,
        collection.to_string(),
        RecordWriteValue { id: id.to_string(), payload },
    )
    .await
    .map_err(|e| e.to_string())
}

async fn get_row<H: AppHost, T: for<'de> Deserialize<'de>>(
    host: &H,
    collection: &str,
    id: &str,
) -> Result<Option<T>, DataLayerError> {
    let Some(row) = AppDataLayer::get(host, collection.to_string(), id.to_string()).await? else {
        return Ok(None);
    };
    Ok(serde_json::from_slice(&row.payload).ok())
}

pub(super) async fn get_image_row<H: AppHost>(
    host: &H,
    hash: &str,
) -> Result<Option<ImageRow>, DataLayerError> {
    get_row(host, INTENT_IMAGES, hash).await
}

/// Stores one part and its row.
pub(crate) async fn image_part<H: AppHost>(
    host: &H,
    input: ImagePartInput,
) -> Reply<ImagePartOutput> {
    let bytes = match decode_base64url(&input.data) {
        Ok(b) => b,
        Err(_) => return Err(Response::invalid_params("a part is not unpadded base64url")),
    };
    if bytes.is_empty() || bytes.len() > IMAGE_PART_BYTES {
        return Err(image_too_large("part"));
    }
    if let Err(e) = ensure_images(host).await {
        return Err(Response::internal_error(e));
    }
    let part_hash = match host.put_blob(bytes.clone()).await {
        Ok(h) => h,
        Err(e) => return Err(blob_error_response(e)),
    };
    let row = PartRow {
        hash: part_hash.clone(),
        bytes: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
        created_at_secs: clock::now_secs(),
    };
    if let Err(e) = put_row(host, IMAGE_PARTS, &part_hash, &row).await {
        return Err(Response::internal_error(e));
    }
    Ok(ImagePartOutput { part_hash, bytes: row.bytes })
}

/// Joins the parts, checks the picture, stores it and its thumbnail, and
/// answers the reference the offering names.
pub(crate) async fn image_put<H: AppHost>(host: &H, input: ImagePutInput) -> Reply<ImagePutOutput> {
    if let Err(e) = ensure_images(host).await {
        return Err(Response::internal_error(e));
    }
    let (parts, thumb_part) = match load_parts(host, &input).await {
        Ok(p) => p,
        Err(resp) => return Err(resp),
    };
    let joined = match join_parts(host, &parts).await {
        Ok(j) => j,
        Err(resp) => return Err(resp),
    };
    let thumbnail = match host.get_blob(input.thumb_part.clone()).await {
        Ok(b) => b,
        Err(e) => return Err(blob_error_response(e)),
    };
    let full_scan = match image::scan(&joined) {
        Ok(s) => s,
        Err(e) => return Err(scan_error_response(e, "full")),
    };
    let thumb_scan = match image::scan_thumbnail(&thumbnail) {
        Ok(s) => s,
        Err(e) => return Err(scan_error_response(e, "thumb")),
    };
    if thumb_scan.media_type != MediaType::Jpeg {
        return Err(image_type("thumb", "a thumbnail must be a JPEG"));
    }

    let stored = match store_and_merge(host, &joined, full_scan, &thumbnail, thumb_scan).await {
        Ok(s) => s,
        Err(resp) => return Err(resp),
    };
    if let Err(e) = delete_used_parts(host, &parts, &thumb_part, &stored).await {
        return Err(Response::internal_error(e));
    }
    if stored.thumb_hash != input.thumb_part
        && let Err(e) = delete_unused_blob(host, &input.thumb_part).await
    {
        return Err(Response::internal_error(e));
    }
    Ok(ImagePutOutput {
        hash: stored.hash,
        media_type: full_scan.media_type,
        width: full_scan.width,
        height: full_scan.height,
        bytes: stored.bytes,
        thumb_hash: stored.thumb_hash,
    })
}

/// The rows of every named part, newest read first so a missing row fails
/// before a blob is read.
async fn load_parts<H: AppHost>(
    host: &H,
    input: &ImagePutInput,
) -> Result<(Vec<PartRow>, PartRow), Response> {
    if input.parts.is_empty() || input.parts.len() > MAX_IMAGE_PARTS {
        return Err(image_part_unknown());
    }
    let mut rows = Vec::with_capacity(input.parts.len());
    for hash in &input.parts {
        let row: Option<PartRow> = get_row(host, IMAGE_PARTS, hash)
            .await
            .map_err(|e| Response::internal_error(e.to_string()))?;
        rows.push(row.ok_or_else(image_part_unknown)?);
    }
    let thumb: Option<PartRow> = get_row(host, IMAGE_PARTS, &input.thumb_part)
        .await
        .map_err(|e| Response::internal_error(e.to_string()))?;
    let thumb = thumb.ok_or_else(image_part_unknown)?;
    let total: u64 = rows.iter().map(|r| r.bytes).sum();
    if total == 0 || total > MAX_IMAGE_BYTES {
        return Err(image_too_large("full"));
    }
    if thumb.bytes == 0 || thumb.bytes > MAX_THUMB_BYTES {
        return Err(image_too_large("thumb"));
    }
    Ok((rows, thumb))
}

async fn join_parts<H: AppHost>(host: &H, parts: &[PartRow]) -> Result<Vec<u8>, Response> {
    let mut joined = Vec::new();
    for part in parts {
        let bytes = host.get_blob(part.hash.clone()).await.map_err(blob_error_response)?;
        joined.extend_from_slice(&bytes);
    }
    Ok(joined)
}

/// What the join stored: the image's hash, its size, and the thumbnail the
/// answer carries (the stored one when the image already had one).
struct Stored {
    hash: String,
    bytes: u64,
    thumb_hash: String,
}

async fn store_and_merge<H: AppHost>(
    host: &H,
    joined: &[u8],
    full_scan: Scanned,
    thumbnail: &[u8],
    thumb_scan: Scanned,
) -> Result<Stored, Response> {
    let hash = match host.put_blob(joined.to_vec()).await {
        Ok(h) => h,
        Err(e) => return Err(blob_error_response(e)),
    };
    let new_thumb = match host.put_blob(thumbnail.to_vec()).await {
        Ok(h) => h,
        Err(e) => return Err(blob_error_response(e)),
    };
    let existing =
        get_image_row(host, &hash).await.map_err(|e| Response::internal_error(e.to_string()))?;
    // A stored image keeps its first thumbnail: a second upload of the same
    // image with another thumbnail does not replace it.
    let thumb_hash = match existing.as_ref().and_then(|r| r.thumb_hash.clone()) {
        Some(stored) if stored != new_thumb => stored,
        _ => new_thumb.clone(),
    };
    let now = clock::now_secs();
    merge_role(
        host,
        &hash,
        full_scan,
        u64::try_from(joined.len()).unwrap_or(u64::MAX),
        Some(thumb_hash.clone()),
        None,
        now,
    )
    .await?;
    if thumb_hash == new_thumb {
        merge_role(
            host,
            &thumb_hash,
            thumb_scan,
            u64::try_from(thumbnail.len()).unwrap_or(u64::MAX),
            None,
            Some(hash.clone()),
            now,
        )
        .await?;
    }
    Ok(Stored { hash, bytes: u64::try_from(joined.len()).unwrap_or(u64::MAX), thumb_hash })
}

/// Writes a role into a row, keeping every role and owner that is already
/// there.
async fn merge_role<H: AppHost>(
    host: &H,
    hash: &str,
    scanned: Scanned,
    bytes: u64,
    thumb_hash: Option<String>,
    thumb_of: Option<String>,
    now: u64,
) -> Result<(), Response> {
    let existing =
        get_image_row(host, hash).await.map_err(|e| Response::internal_error(e.to_string()))?;
    let (stored_thumb_of, stored_thumb_hash, owners, created_at_secs) = match existing {
        Some(row) => (row.thumb_of, row.thumb_hash, row.owners, row.created_at_secs),
        None => (None, None, Vec::new(), now),
    };
    let row = ImageRow {
        hash: hash.to_string(),
        media_type: scanned.media_type,
        bytes,
        width: scanned.width,
        height: scanned.height,
        thumb_of: thumb_of.or(stored_thumb_of),
        thumb_hash: stored_thumb_hash.or(thumb_hash),
        owners,
        created_at_secs,
    };
    put_row(host, INTENT_IMAGES, hash, &row).await.map_err(Response::internal_error)
}

/// Deletes every used part row, and a part's blob only when no row and no
/// record still names its hash.
async fn delete_used_parts<H: AppHost>(
    host: &H,
    parts: &[PartRow],
    thumb_part: &PartRow,
    stored: &Stored,
) -> Result<(), String> {
    for part in parts.iter().chain(std::iter::once(thumb_part)) {
        if let Err(e) = AppDataLayer::delete(host, IMAGE_PARTS.to_string(), part.hash.clone()).await
        {
            return Err(e.to_string());
        }
        if part.hash != stored.hash && part.hash != stored.thumb_hash {
            delete_unused_blob(host, &part.hash).await?;
        }
    }
    Ok(())
}

/// Deletes a blob when no `intent_images` row holds its hash.
async fn delete_unused_blob<H: AppHost>(host: &H, hash: &str) -> Result<(), String> {
    match get_image_row(host, hash).await {
        Ok(Some(_)) => Ok(()),
        Ok(None) => host.delete_blob(hash.to_string()).await.map_err(|e| format!("{e:?}")),
        Err(DataLayerError::CollectionNotFound) => {
            host.delete_blob(hash.to_string()).await.map_err(|e| format!("{e:?}"))
        }
        Err(e) => Err(e.to_string()),
    }
}

/// Reads one part of any stored image. No owner check: this is the owner's
/// own editor, and a draft's image is read here too.
pub(crate) async fn image_get<H: AppHost>(
    host: &H,
    input: ImageReadInput,
) -> Reply<ImageReadOutput> {
    if !image::is_hash(&input.hash) {
        return Err(Response::invalid_params("hash is not 64 lowercase hex characters"));
    }
    let row = match get_image_row(host, &input.hash).await {
        Ok(Some(r)) => r,
        Ok(None) | Err(DataLayerError::CollectionNotFound) => return Err(image_not_found()),
        Err(e) => return Err(Response::internal_error(e.to_string())),
    };
    read_part(host, row, input.offset).await
}

/// Reads one part of a stored image, from `offset` bytes in.
pub(crate) async fn read_part<H: AppHost>(
    host: &H,
    row: ImageRow,
    offset: u64,
) -> Reply<ImageReadOutput> {
    if offset > row.bytes {
        return Err(Response::invalid_params("offset is past the end of the image"));
    }
    let wanted = usize::try_from((row.bytes - offset).min(READ_PART_BYTES as u64)).unwrap_or(0);
    // A read at exactly the end is an empty last part, not a session.
    let data = match wanted {
        0 => Vec::new(),
        wanted => read_blob_range(host, &row.hash, offset, wanted).await?,
    };
    Ok(ImageReadOutput {
        hash: row.hash,
        media_type: row.media_type,
        bytes: row.bytes,
        offset,
        data: encode_base64url(&data),
        done: offset + u64::try_from(data.len()).unwrap_or(u64::MAX) == row.bytes,
    })
}

async fn read_blob_range<H: AppHost>(
    host: &H,
    hash: &str,
    offset: u64,
    wanted: usize,
) -> Result<Vec<u8>, Response> {
    let mut reader = match host.open_download(hash.to_string(), offset).await {
        Ok(r) => r,
        Err(BlobError::NotFound) => return Err(image_not_found()),
        Err(e) => return Err(Response::internal_error(format!("{e:?}"))),
    };
    let mut out = Vec::with_capacity(wanted);
    while out.len() < wanted {
        let ask = u32::try_from(wanted - out.len()).unwrap_or(u32::MAX);
        let chunk = match reader.read(ask).await {
            Ok(c) => c,
            Err(e) => return Err(Response::internal_error(format!("{e:?}"))),
        };
        if chunk.is_empty() {
            return Err(Response::internal_error(
                "the stored image ended before its recorded size",
            ));
        }
        out.extend_from_slice(&chunk);
    }
    Ok(out)
}

/// The image a `intent.set` may name: the stored row must agree with every
/// signed field.
pub(crate) async fn check_stored<H: AppHost>(
    host: &H,
    images: &[ImageRef],
) -> Result<(), Response> {
    for image_ref in images {
        let row = match get_image_row(host, &image_ref.hash).await {
            Ok(Some(r)) => r,
            Ok(None) | Err(DataLayerError::CollectionNotFound) => {
                return Err(image_unknown(&image_ref.hash));
            }
            Err(e) => return Err(Response::internal_error(e.to_string())),
        };
        let agrees = row.media_type == image_ref.media_type
            && row.bytes == image_ref.bytes
            && row.width == image_ref.width
            && row.height == image_ref.height
            && row.thumb_hash.as_deref() == Some(image_ref.thumb_hash.as_str());
        if !agrees {
            return Err(image_unknown(&image_ref.hash));
        }
    }
    Ok(())
}

fn image_unknown(hash: &str) -> Response {
    refusal("this image is not stored on this node", "image-unknown")
        .with_data(json!({ "code": "image-unknown", "hash": hash }))
}
