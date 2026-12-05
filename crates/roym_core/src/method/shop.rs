//! Wire types for the shop reads another node may make, and the table of
//! method names a buyer's node may ask for.
//!
//! The wire types never use `deny_unknown_fields`, allowing newer and older
//! nodes to interoperate across schema additions. `ImageReadInput` is read by
//! both a local method and a wire method, so it ignores unknown fields too.
//!
//! `ImagePartInput`, `ImagePutInput` and `ShopCallInput` are local inputs, so
//! they refuse a field they do not know.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{browse::BROWSE_CALL_CAP_BYTES, image::MediaType};

/// One upload part, as unpadded base64url.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImagePartInput {
    pub data: String,
}

/// What the owner's node answers for one stored part.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImagePartOutput {
    pub part_hash: String,
    pub bytes: u64,
}

/// The parts that make one image, and the one part that is its thumbnail.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImagePutInput {
    pub parts: Vec<String>,
    pub thumb_part: String,
}

/// The image reference the owner puts in the offering. No alt text and no
/// language: those are the offering's own texts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImagePutOutput {
    pub hash: String,
    pub media_type: MediaType,
    pub width: u32,
    pub height: u32,
    pub bytes: u64,
    pub thumb_hash: String,
}

/// One read of an image by hash, from `offset` bytes in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageReadInput {
    pub hash: String,
    #[serde(default)]
    pub offset: u64,
}

/// One part of an image. `data` is unpadded base64url, at most
/// [`READ_PART_BYTES`](crate::image::READ_PART_BYTES) once decoded.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageReadOutput {
    pub hash: String,
    pub media_type: MediaType,
    pub bytes: u64,
    pub offset: u64,
    pub data: String,
    pub done: bool,
}

/// One call from the buyer's node to another person's `catalog`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShopCallInput {
    pub shop_address: String,
    pub method: String,
    pub input: Value,
}

/// Another node's answer, passed on unchanged. A wrapper rather than a bare
/// `Value`, so the method table names a type a contract check can see.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ShopAnswer(pub Value);

/// One read of a linked record from its owner's node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolveInput {
    pub link: String,
}

/// The current version of the linked record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolveOutput {
    pub envelope: String,
}

/// The `shop.*` methods a buyer's node may call, each with the cap on its
/// answer in bytes. A method absent here is refused before any call is made.
pub const SHOP_CALL_METHODS: &[(&str, usize)] = &[
    ("shop.image", 768 * 1024),
    ("shop.resolve", 256 * 1024),
    // The page is 768 KiB; the frame sits between it and this cap.
    ("shop.browse", BROWSE_CALL_CAP_BYTES),
];
