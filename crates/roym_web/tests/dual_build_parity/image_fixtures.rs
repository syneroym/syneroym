//! Pictures and uploads shared by both test binaries: a JPEG the node's
//! walk accepts, and the calls that store one.

use serde_json::{Value, json};
use syneroym_roym_core::{disclosure::encode_base64url, image::IMAGE_PART_BYTES};

use super::{
    fixtures::{both_rpc, full_offering_params},
    helpers::Harness,
};

// ------------------------------------------------------------- pictures

pub(crate) fn segment(marker: u8, data: &[u8]) -> Vec<u8> {
    let len = u16::try_from(data.len() + 2).expect("a test segment fits");
    let mut out = vec![0xFF, marker];
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(data);
    out
}

/// A JPEG the walk accepts, padded to an exact size with scan data.
pub(crate) fn jpeg_of_size(width: u16, height: u16, size: usize) -> Vec<u8> {
    const FIXED: usize = 2 + 18 + 10 + 10 + 2;
    assert!(size >= FIXED, "a test JPEG needs at least {FIXED} bytes");
    let mut out = vec![0xFF, 0xD8];
    out.extend(segment(0xE0, b"JFIF\0\x01\x01\x00\x00\x01\x00\x01\x00\x00"));
    let mut sof = vec![8];
    sof.extend_from_slice(&height.to_be_bytes());
    sof.extend_from_slice(&width.to_be_bytes());
    sof.push(3);
    out.extend(segment(0xC0, &sof));
    out.extend(segment(0xDA, &[1, 1, 0, 0, 63, 0]));
    out.extend(std::iter::repeat_n(0x55, size - FIXED));
    out.extend([0xFF, 0xD9]);
    assert_eq!(out.len(), size);
    out
}

pub(crate) fn jpeg(width: u16, height: u16) -> Vec<u8> {
    jpeg_of_size(width, height, 2 + 18 + 10 + 10 + 8 + 2)
}

// --------------------------------------------------------------- uploads

/// Stores one upload part and answers its hash.
pub(crate) async fn part(h: &Harness, bytes: &[u8]) -> Value {
    let (w, n) = both_rpc(h, "intent.image-part", json!({ "data": encode_base64url(bytes) })).await;
    assert!(w["result"]["part_hash"].is_string(), "intent.image-part: {w}");
    assert_eq!(w, n, "intent.image-part parity");
    w["result"]["part_hash"].clone()
}

pub(crate) async fn put(h: &Harness, parts: Vec<Value>, thumb_part: Value) -> (Value, Value) {
    both_rpc(h, "intent.image-put", json!({ "parts": parts, "thumb_part": thumb_part })).await
}

pub(crate) async fn upload(h: &Harness, image: &[u8], thumb: &[u8]) -> (Value, Value) {
    let mut parts = Vec::new();
    for chunk in image.chunks(IMAGE_PART_BYTES) {
        parts.push(part(h, chunk).await);
    }
    let thumb_part = part(h, thumb).await;
    put(h, parts, thumb_part).await
}

/// An uploaded picture, ready to name in an offering.
pub(crate) async fn uploaded(h: &Harness, image: &[u8]) -> Value {
    let (w, n) = upload(h, image, &jpeg(2, 2)).await;
    assert!(w["result"]["hash"].is_string(), "intent.image-put: {w}");
    assert_eq!(w, n, "intent.image-put parity");
    w["result"].clone()
}

/// An image reference with the alt text and language an offering signs.
pub(crate) fn named(reference: &Value) -> Value {
    let mut image = reference.clone();
    image["alt"] = json!("A cotton kurta");
    image["lang"] = json!("en");
    image
}

/// Offering params that name `images`.
pub(crate) fn offering_with_images(slug: &str, images: Vec<Value>) -> Value {
    let mut params = full_offering_params(slug, "Cotton kurta");
    params["images"] = Value::Array(images);
    params
}
