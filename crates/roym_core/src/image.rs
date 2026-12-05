//! An offering's images: the reference a signed record carries, and the
//! header walk that decides whether a picture may be stored at all.
//!
//! The owner's browser makes each image and its thumbnail, so this crate
//! never decodes a picture. It reads the type, the width and the height from
//! the first bytes and walks every segment or chunk, so a picture cannot
//! carry metadata that the browser's own step failed to remove.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{backup::bytes_to_hex, lang::LangTag};

mod scan;

pub use scan::{scan, scan_thumbnail};

/// The most images one offering names.
pub const MAX_IMAGES: usize = 8;
/// The most bytes one image may hold.
pub const MAX_IMAGE_BYTES: u64 = 2_000_000;
/// The most bytes one thumbnail may hold.
pub const MAX_THUMB_BYTES: u64 = 32_768;
/// The largest side an image may declare.
pub const MAX_IMAGE_SIDE: u32 = 4_096;
/// The largest side a thumbnail may declare.
pub const MAX_THUMB_SIDE: u32 = 512;
/// The most bytes one upload part may carry.
pub const IMAGE_PART_BYTES: usize = 524_288;
/// Four upload parts cover [`MAX_IMAGE_BYTES`].
pub const MAX_IMAGE_PARTS: usize = 4;
/// The most bytes one read part carries. A read crosses the network inside a
/// short time limit, so it is smaller than an upload part.
pub const READ_PART_BYTES: usize = 262_144;
/// The most owner rows one image read checks.
pub const MAX_SERVE_CHECKS: usize = 8;
/// The most bytes one image's alt text may hold.
pub const MAX_ALT_LEN: usize = 512;

/// Lowercase hex SHA-256 digest of `bytes`.
#[must_use]
pub fn sha256_hex(bytes: &[u8]) -> String {
    bytes_to_hex(&Sha256::digest(bytes))
}

/// The image types the node accepts, named by their media type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MediaType {
    #[serde(rename = "image/jpeg")]
    Jpeg,
    #[serde(rename = "image/png")]
    Png,
    #[serde(rename = "image/webp")]
    Webp,
}

impl MediaType {
    /// The wire spelling, for a `data:` URL or an error line.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Jpeg => "image/jpeg",
            Self::Png => "image/png",
            Self::Webp => "image/webp",
        }
    }
}

/// One image an offering names, under the owner's signature.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageRef {
    /// The SHA-256 of the stored bytes, as 64 lowercase hex characters.
    pub hash: String,
    pub media_type: MediaType,
    /// 1..=[`MAX_IMAGE_SIDE`].
    pub width: u32,
    /// 1..=[`MAX_IMAGE_SIDE`].
    pub height: u32,
    /// 1..=[`MAX_IMAGE_BYTES`].
    pub bytes: u64,
    /// The thumbnail's hash, 64 lowercase hex characters.
    pub thumb_hash: String,
    /// A short description for a reader who cannot see the picture. Empty
    /// when the owner gave none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub alt: String,
    /// The language of `alt`. Required when `alt` is not empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lang: Option<LangTag>,
}

/// What the header walk read from one picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scanned {
    pub media_type: MediaType,
    pub width: u32,
    pub height: u32,
}

/// Why a picture may not be stored.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ImageError {
    #[error("not a readable JPEG, PNG or WebP")]
    NotAnImage,
    #[error("an image side is out of range")]
    TooLarge,
    /// The picture carries a segment or chunk that is not on the allowed
    /// list, or bytes after its end marker.
    #[error("the image carries {0} metadata")]
    Metadata(String),
}

/// Whether `s` is a SHA-256 written the one way this product writes it.
#[must_use]
pub fn is_hash(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[cfg(test)]
mod tests;
