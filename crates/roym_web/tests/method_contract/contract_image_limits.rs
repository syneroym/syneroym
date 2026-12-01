//! Every image limit at its edge, in both builds: a part, an image, a
//! thumbnail, a read part, and a read at the end of an image.

use serde_json::{Value, json};
use syneroym_roym_core::disclosure::encode_base64url;

use super::{
    contract_images::{
        IMAGE_PART_BYTES, READ_PART_BYTES, code, jpeg, jpeg_of_size, part, put, save_offering,
        save_offering_with,
    },
    fixtures::both_rpc,
    helpers::{Harness, harness},
};

#[tokio::test]
async fn an_upload_part_of_exactly_the_limit_is_accepted_and_one_more_byte_is_not() {
    let h = harness().await;
    let part_bytes = jpeg_of_size(2, 2, IMAGE_PART_BYTES);
    let (w, n) =
        both_rpc(&h, "intent.image-part", json!({ "data": encode_base64url(&part_bytes) })).await;
    assert!(w["result"]["part_hash"].is_string(), "a full part is accepted: {w}");
    assert_eq!(w, n);

    let mut over = jpeg_of_size(2, 2, IMAGE_PART_BYTES);
    over.extend_from_slice(&[0x55]);
    let (w, n) =
        both_rpc(&h, "intent.image-part", json!({ "data": encode_base64url(&over) })).await;
    assert_eq!(code(&w), "image-too-large");
    assert_eq!(w["error"]["data"]["image"], "part");
    assert_eq!(w, n);
}

#[tokio::test]
async fn an_image_of_exactly_two_megabytes_is_accepted_and_one_more_byte_is_not() {
    let h = harness().await;
    for (size, accepted) in [(2_000_000usize, true), (2_000_001, false)] {
        let image = jpeg_of_size(2, 2, size);
        let parts = upload_parts(&h, &image).await;
        let thumb = part(&h, &jpeg(2, 2)).await;
        let (w, n) = put(&h, parts, thumb).await;
        if accepted {
            assert!(w["result"]["hash"].is_string(), "a 2 MB image is accepted: {w}");
        } else {
            assert_eq!(code(&w), "image-too-large");
            assert_eq!(w["error"]["data"]["image"], "full");
        }
        assert_eq!(w, n);
    }
}

#[tokio::test]
async fn a_thumbnail_of_exactly_the_limit_is_accepted_and_one_more_byte_is_not() {
    let h = harness().await;
    for (size, accepted) in [(32_768usize, true), (32_769, false)] {
        let image = part(&h, &jpeg(2, 2)).await;
        let thumb = part(&h, &jpeg_of_size(2, 2, size)).await;
        let (w, n) = put(&h, vec![image], thumb).await;
        if accepted {
            assert!(w["result"]["hash"].is_string(), "a full thumbnail is accepted: {w}");
        } else {
            assert_eq!(code(&w), "image-too-large");
            assert_eq!(w["error"]["data"]["image"], "thumb");
        }
        assert_eq!(w, n);
    }
}

#[tokio::test]
async fn a_read_at_the_end_is_empty_and_one_byte_past_it_is_refused() {
    let h = harness().await;
    super::fixtures::enrol_signing(&h, "catalog").await;
    let image = jpeg(2, 2);
    let (intent_id, hash, thumb_hash) = save_offering_with(&h, &image).await;
    let _ = intent_id;
    let bytes = image.len() as u64;

    let (w, n) = both_rpc(&h, "intent.image-get", json!({ "hash": hash, "offset": bytes })).await;
    assert_eq!(w["result"]["data"], "");
    assert_eq!(w["result"]["done"], true);
    assert_eq!(w, n);

    let (w, n) =
        both_rpc(&h, "intent.image-get", json!({ "hash": hash, "offset": bytes + 1 })).await;
    assert_eq!(w["error"]["code"], -32602);
    assert_eq!(w, n);

    let thumb_bytes = _read_all(&h, &thumb_hash).await.len() as u64;
    let (w, _) =
        super::contract_images::shop(&h, json!({ "hash": thumb_hash, "offset": thumb_bytes }))
            .await;
    assert_eq!(w["result"]["data"], "", "shop.image at the end: {w}");
    assert_eq!(w["result"]["done"], true);
}

#[tokio::test]
async fn a_full_read_part_and_a_one_byte_last_part_are_read_in_two_calls() {
    let h = harness().await;
    super::fixtures::enrol_signing(&h, "catalog").await;
    let image = jpeg_of_size(2, 2, READ_PART_BYTES + 1);
    let (_, hash, _) = save_offering_with(&h, &image).await;

    let (w, n) = both_rpc(&h, "intent.image-get", json!({ "hash": hash, "offset": 0 })).await;
    let first = serde_json::from_value::<String>(w["result"]["data"].clone()).unwrap();
    assert_eq!(first.len(), 349_526, "a 256 KiB part is 349,526 base64url characters");
    assert_eq!(w["result"]["done"], false);
    assert_eq!(w, n);

    let (w, n) =
        both_rpc(&h, "intent.image-get", json!({ "hash": hash, "offset": READ_PART_BYTES })).await;
    let rest = serde_json::from_value::<String>(w["result"]["data"].clone()).unwrap();
    assert_eq!(rest.len(), 2, "the last part is one byte");
    assert_eq!(w["result"]["done"], true);
    assert_eq!(w, n);
}

async fn upload_parts(h: &Harness, image: &[u8]) -> Vec<Value> {
    let mut parts = Vec::new();
    for chunk in image.chunks(IMAGE_PART_BYTES) {
        parts.push(part(h, chunk).await);
    }
    parts
}

async fn _read_all(h: &Harness, hash: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let mut offset = 0u64;
    loop {
        let (w, _) =
            both_rpc(h, "intent.image-get", json!({ "hash": hash, "offset": offset })).await;
        let data = serde_json::from_value::<String>(w["result"]["data"].clone()).unwrap();
        let bytes = syneroym_roym_core::disclosure::decode_base64url(&data).unwrap();
        offset += bytes.len() as u64;
        out.extend(bytes);
        if w["result"]["done"].as_bool() == Some(true) {
            return out;
        }
    }
}

// Kept so the behaviour file can name an offering it saved without images.
#[allow(dead_code)]
async fn a_plain_offering(h: &Harness) {
    let _ = save_offering(h, "plain-offering").await;
}
