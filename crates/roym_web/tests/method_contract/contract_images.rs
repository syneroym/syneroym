//! The image methods and the one shop read, in both builds: the upload, the
//! refusal codes, who owns an image, and who is served it.

use serde_json::{Value, json};
pub(crate) use syneroym_roym_core::image::{IMAGE_PART_BYTES, READ_PART_BYTES};
use syneroym_roym_core::{
    backup::{Bundle, SectionDigest},
    disclosure::{decode_base64url, encode_base64url},
    services,
};

pub(crate) use super::fixtures::{jpeg, jpeg_of_size, named, part, put, segment, upload, uploaded};
use super::{
    fixtures::{
        both_rpc, enrol_signing, env, full_offering_params, is_err, resign_bundle, set_and_get,
        wall_now, want_params,
    },
    helpers::{Harness, anon_wire_caller, harness},
};

pub(crate) fn code(value: &Value) -> &str {
    value["error"]["data"]["code"].as_str().unwrap_or("")
}

/// Recomputes each section's digest after a test edited its rows, so the
/// manifest's own signature covers what the bundle now holds.
pub(crate) fn png(width: u32, height: u32) -> Vec<u8> {
    let mut out = vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
    let mut chunk = |name: &[u8; 4], data: &[u8]| {
        out.extend_from_slice(&u32::try_from(data.len()).unwrap().to_be_bytes());
        out.extend_from_slice(name);
        out.extend_from_slice(data);
        out.extend_from_slice(&[0, 0, 0, 0]);
    };
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(b"IHDR", &ihdr);
    chunk(b"IDAT", &[0x78, 0x9C]);
    chunk(b"IEND", &[]);
    out
}

/// The same picture with an `APP1` EXIF block, so the walk refuses it.
pub(crate) fn jpeg_with_exif(width: u16, height: u16) -> Vec<u8> {
    let mut out = vec![0xFF, 0xD8];
    out.extend(segment(0xE1, b"Exif\0\0\x01\x02"));
    out.extend(segment(0xE0, b"JFIF\0\x01\x01\x00\x00\x01\x00\x01\x00\x00"));
    let mut sof = vec![8];
    sof.extend_from_slice(&height.to_be_bytes());
    sof.extend_from_slice(&width.to_be_bytes());
    sof.push(3);
    out.extend(segment(0xC0, &sof));
    out.extend(segment(0xDA, &[1, 1, 0, 0, 63, 0]));
    out.extend([0x55; 8]);
    out.extend([0xFF, 0xD9]);
    out
}

fn reseal(bundle: &mut Bundle) {
    let digests: Vec<(String, SectionDigest)> = bundle
        .sections
        .iter()
        .filter_map(|(name, records)| {
            let declared = bundle.manifest.sections.get(name)?;
            Bundle::digest(declared.schema_version, records).ok().map(|d| (name.clone(), d))
        })
        .collect();
    for (name, digest) in digests {
        bundle.manifest.sections.insert(name, digest);
    }
}

fn offering_params(slug: &str, images: Vec<Value>) -> Value {
    super::fixtures::offering_with_images(slug, images)
}

/// Saves an offering with one image, and answers its id and two hashes.
pub(crate) async fn save_offering_with(h: &Harness, image: &[u8]) -> (String, String, String) {
    let reference = uploaded(h, image).await;
    let params = offering_params("cotton-kurta", vec![named(&reference)]);
    let (id, _, _) = set_and_get(h, params).await;
    let hash = reference["hash"].as_str().unwrap().to_string();
    let thumb = reference["thumb_hash"].as_str().unwrap().to_string();
    (id, hash, thumb)
}

pub(crate) async fn save_offering(h: &Harness, slug: &str) -> String {
    let (_id, gw, _gn) = set_and_get(h, offering_params(slug, Vec::new())).await;
    gw["result"]["intent_id"].as_str().unwrap().to_string()
}

async fn save_with(h: &Harness, slug: &str, images: Vec<Value>) -> String {
    let (_id, gw, _gn) = set_and_get(h, offering_params(slug, images)).await;
    gw["result"]["intent_id"].as_str().unwrap().to_string()
}

// ------------------------------------------------------------- shop reads

pub(crate) async fn shop(h: &Harness, params: Value) -> (Value, Value) {
    h.wire_invoke_as(services::CATALOG, &env("shop.image", params), anon_wire_caller()).await
}

async fn shop_bytes(h: &Harness, hash: &str) -> Result<Vec<u8>, Value> {
    let mut out = Vec::new();
    let mut offset = 0u64;
    loop {
        let (w, n) = shop(h, json!({ "hash": hash, "offset": offset })).await;
        assert_eq!(w, n, "shop.image parity");
        if let Some(error) = w.get("error") {
            return Err(error.clone());
        }
        let data: String = serde_json::from_value(w["result"]["data"].clone()).unwrap();
        let bytes = decode_base64url(&data).unwrap();
        offset += bytes.len() as u64;
        out.extend(bytes);
        if w["result"]["done"].as_bool() == Some(true) {
            return Ok(out);
        }
    }
}

// ----------------------------------------------------------------- tests

#[tokio::test]
async fn an_image_round_trips_in_parts() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let image = jpeg_of_size(4, 3, 1_100_000);
    let reference = uploaded(&h, &image).await;
    let hash = reference["hash"].as_str().unwrap().to_string();
    assert_eq!(reference["bytes"], json!(image.len()));

    let mut joined = Vec::new();
    let mut offset = 0u64;
    let mut calls = 0;
    loop {
        let (w, n) =
            both_rpc(&h, "intent.image-get", json!({ "hash": hash, "offset": offset })).await;
        assert_eq!(w, n);
        let data: String = serde_json::from_value(w["result"]["data"].clone()).unwrap();
        let bytes = decode_base64url(&data).unwrap();
        assert!(bytes.len() <= READ_PART_BYTES);
        offset += bytes.len() as u64;
        joined.extend(bytes);
        calls += 1;
        if w["result"]["done"].as_bool() == Some(true) {
            break;
        }
    }
    assert_eq!(calls, 5, "1.1 MB is read in five parts");
    assert_eq!(joined, image);
}

#[tokio::test]
async fn image_put_answers_each_refusal_code() {
    let h = harness().await;
    let thumb = part(&h, &jpeg(2, 2)).await;

    let (w, n) = put(&h, vec![part(&h, b"GIF89a").await], thumb.clone()).await;
    assert_eq!(code(&w), "image-type");
    assert_eq!(w["error"]["data"]["image"], "full");
    assert_eq!(w, n);

    let (w, n) = put(&h, vec![part(&h, &jpeg_with_exif(2, 2)).await], thumb.clone()).await;
    assert_eq!(code(&w), "image-metadata");
    assert_eq!(w["error"]["data"]["segment"], "APP1");
    assert_eq!(w, n);

    let (w, n) = put(&h, vec![part(&h, &jpeg(5_000, 2)).await], thumb.clone()).await;
    assert_eq!(code(&w), "image-too-large");
    assert_eq!(w["error"]["data"]["image"], "full");
    assert_eq!(w, n);

    let (w, n) = put(&h, vec![part(&h, &jpeg(2, 2)).await], thumb).await;
    assert!(w["result"]["hash"].is_string(), "{w}");
    assert_eq!(w, n);

    let (w, n) = put(&h, vec![part(&h, &jpeg(2, 2)).await], part(&h, &png(2, 2)).await).await;
    assert_eq!(code(&w), "image-type");
    assert_eq!(w["error"]["data"]["image"], "thumb");
    assert_eq!(w, n);
}

#[tokio::test]
async fn a_one_part_image_survives_the_part_delete() {
    let h = harness().await;
    let image = jpeg(3, 2);
    let (w, n) = upload(&h, &image, &image).await;
    assert!(w["result"]["hash"].is_string(), "{w}");
    assert_eq!(w, n);
    let hash = w["result"]["hash"].as_str().unwrap();
    assert_eq!(hash, w["result"]["thumb_hash"].as_str().unwrap());

    let (w, _) = both_rpc(&h, "intent.image-get", json!({ "hash": hash, "offset": 0 })).await;
    assert!(w["result"]["hash"].is_string(), "the image survived its part's delete: {w}");
}

#[tokio::test]
async fn the_same_image_uploaded_twice_keeps_its_owners() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let image = jpeg(3, 2);
    let (_, hash, _) = save_offering_with(&h, &image).await;

    let again = uploaded(&h, &image).await;
    assert_eq!(again["hash"].as_str(), Some(hash.as_str()));
    assert!(shop_bytes(&h, &hash).await.is_ok(), "the owner entry survived the second upload");
}

#[tokio::test]
async fn intent_set_refuses_an_image_it_did_not_store() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let missing = json!({
        "hash": "a".repeat(64),
        "media_type": "image/jpeg",
        "width": 2,
        "height": 2,
        "bytes": 60,
        "thumb_hash": "b".repeat(64),
    });
    let (w, n) =
        both_rpc(&h, "intent.set", offering_params("unstored-image", vec![named(&missing)])).await;
    assert_eq!(code(&w), "image-unknown");
    assert_eq!(w["error"]["data"]["hash"], "a".repeat(64));
    assert_eq!(w, n);
}

#[tokio::test]
async fn intent_set_refuses_a_reference_that_differs_from_the_stored_image() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let mut reference = uploaded(&h, &jpeg(3, 2)).await;
    reference["bytes"] = json!(reference["bytes"].as_u64().unwrap() + 1);
    let (w, n) =
        both_rpc(&h, "intent.set", offering_params("changed-reference", vec![named(&reference)]))
            .await;
    assert_eq!(code(&w), "image-unknown");
    assert_eq!(w, n);
}

#[tokio::test]
async fn a_want_with_an_image_is_refused_by_name_before_the_image_check() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    // The image is not stored on this node, so a check that runs before the
    // record's own refusals would answer `image-unknown` first.
    let missing = json!({
        "hash": "a".repeat(64),
        "media_type": "image/jpeg",
        "width": 2,
        "height": 2,
        "bytes": 60,
        "thumb_hash": "b".repeat(64),
    });
    let mut want = want_params("want-with-image", "Rice", wall_now());
    want["images"] = json!([named(&missing)]);

    let (w, n) = both_rpc(&h, "intent.set", want).await;
    assert_eq!(code(&w), "field-not-for-kind");
    assert_eq!(w["error"]["data"]["field"], "images");
    assert_eq!(w, n);
}

#[tokio::test]
async fn a_want_with_a_blank_shop_address_is_refused_by_name() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let mut want = want_params("want-blank-shop", "Rice", wall_now());
    want["shop_address"] = json!("");

    let (w, n) = both_rpc(&h, "intent.set", want).await;
    assert_eq!(code(&w), "field-not-for-kind");
    assert_eq!(w["error"]["data"]["field"], "shop_address");
    assert_eq!(w, n);
}

#[tokio::test]
async fn a_draft_image_is_read_by_the_owner() {
    let h = harness().await;
    let image = jpeg(3, 2);
    let reference = uploaded(&h, &image).await;
    let hash = reference["hash"].as_str().unwrap();
    let (w, _) = both_rpc(&h, "intent.image-get", json!({ "hash": hash, "offset": 0 })).await;
    let data: String = serde_json::from_value(w["result"]["data"].clone()).unwrap();
    assert_eq!(decode_base64url(&data).unwrap(), image);
}

#[tokio::test]
async fn an_image_that_is_its_own_thumbnail_is_stored_once() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let image = jpeg(3, 2);
    let thumb = part(&h, &image).await;
    let (w, n) = put(&h, vec![part(&h, &image).await], thumb).await;
    assert_eq!(w["result"]["hash"], w["result"]["thumb_hash"]);
    assert_eq!(w, n);
    let _ = save_with(&h, "own-thumbnail", vec![named(&w["result"])]).await;
    assert!(shop_bytes(&h, w["result"]["hash"].as_str().unwrap()).await.is_ok());
}

#[tokio::test]
async fn a_thumbnail_uploaded_later_as_an_image_keeps_both_roles() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let image = jpeg(3, 2);
    let thumb = jpeg(4, 4);
    let (w, n) = upload(&h, &image, &thumb).await;
    assert!(w["result"]["hash"].is_string(), "{w}");
    assert_eq!(w, n);
    let thumb_hash = w["result"]["thumb_hash"].as_str().unwrap().to_string();

    // The thumbnail's own bytes, uploaded as a full image with a new
    // thumbnail.
    let (again, _) = upload(&h, &thumb, &jpeg(5, 5)).await;
    assert_eq!(again["result"]["hash"].as_str(), Some(thumb_hash.as_str()));

    // The first image's reference still matches: its thumbnail role was not
    // replaced by the row's new `thumb_hash` role.
    let (w, n) =
        both_rpc(&h, "intent.set", offering_params("both-roles", vec![named(&w["result"])])).await;
    assert!(w["result"]["intent_id"].is_string(), "{w}");
    assert_eq!(w, n);
}

#[tokio::test]
async fn a_second_thumbnail_for_a_stored_image_keeps_the_first() {
    let h = harness().await;
    let image = jpeg(3, 2);
    let (first, n) = upload(&h, &image, &jpeg(4, 4)).await;
    assert!(first["result"]["hash"].is_string(), "{first}");
    assert_eq!(first, n);
    let stored_thumb = first["result"]["thumb_hash"].clone();

    let (second, _) = upload(&h, &image, &jpeg(5, 5)).await;
    assert_eq!(second["result"]["thumb_hash"], stored_thumb);
}

#[tokio::test]
async fn a_part_hash_with_no_row_answers_image_part_unknown() {
    let h = harness().await;
    let thumb = part(&h, &jpeg(2, 2)).await;
    let (w, n) = put(&h, vec![json!("f".repeat(64))], thumb).await;
    assert_eq!(code(&w), "image-part-unknown");
    assert_eq!(w, n);
}

#[tokio::test]
async fn a_png_thumbnail_is_refused() {
    let h = harness().await;
    let thumb = part(&h, &png(2, 2)).await;
    let (w, n) = put(&h, vec![part(&h, &jpeg(2, 2)).await], thumb).await;
    assert_eq!(code(&w), "image-type");
    assert_eq!(w["error"]["data"]["image"], "thumb");
    assert_eq!(w, n);
}

#[tokio::test]
async fn an_offering_with_no_shop_address_is_refused() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let mut params = full_offering_params("no-shop", "No shop");
    params.as_object_mut().unwrap().remove("shop_address");
    let (w, n) = both_rpc(&h, "intent.set", params).await;
    assert_eq!(code(&w), "shop-address-required");
    assert_eq!(w, n);
}

#[tokio::test]
async fn the_profile_shop_address_is_copied() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    enrol_signing(&h, "profile").await;
    let (set, _) = both_rpc(
        &h,
        "profile.set",
        json!({
            "display_name": "Alice",
            "conversation_address": "did:key:zAliceConv",
            "shop_address": "did:key:zAliceShop",
            "lang": "en",
        }),
    )
    .await;
    assert!(set["result"]["record_id"].is_string(), "profile.set: {set}");

    let mut params = full_offering_params("profile-shop", "Profile shop");
    params.as_object_mut().unwrap().remove("shop_address");
    params.as_object_mut().unwrap().remove("conversation_address");
    let (id, gw, _) = set_and_get(&h, params).await;
    let (get, _) = both_rpc(&h, "intent.get", json!({ "intent_id": id })).await;
    let envelope: Value =
        serde_json::from_str(get["result"]["envelope"].as_str().unwrap()).unwrap();
    assert_eq!(envelope["payload"]["shop_address"], "did:key:zAliceShop", "{gw}");
}

#[tokio::test]
async fn an_active_offering_image_is_served() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let image = jpeg(3, 2);
    let (_, hash, _) = save_offering_with(&h, &image).await;
    let served = shop_bytes(&h, &hash).await;
    assert_eq!(served.expect("an active offering's image is served"), image);
}

#[tokio::test]
async fn a_draft_image_is_not_served() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let reference = uploaded(&h, &jpeg(3, 2)).await;
    let mut params = offering_params("draft-image", vec![named(&reference)]);
    params["status"] = json!("draft");
    let _ = save_with(&h, "draft-image", vec![named(&reference)]).await;
    let (w, _) = both_rpc(&h, "intent.set", params).await;
    assert!(w["result"]["intent_id"].is_string());
    let refused = shop_bytes(&h, reference["hash"].as_str().unwrap()).await;
    assert!(refused.is_err(), "a draft's image is never served");
}

#[tokio::test]
async fn a_withdrawn_offering_image_is_not_served() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let (id, hash, _) = save_offering_with(&h, &jpeg(3, 2)).await;
    let (w, n) = both_rpc(&h, "intent.withdraw", json!({ "intent_id": id })).await;
    assert!(w["result"]["record_id"].is_string(), "withdraw: {w}");
    assert_eq!(w, n);
    assert!(shop_bytes(&h, &hash).await.is_err(), "a withdrawn offering's image is not served");
}

#[tokio::test]
async fn a_thumbnail_is_served_with_its_image() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let (_, _, thumb) = save_offering_with(&h, &jpeg(3, 2)).await;
    assert!(shop_bytes(&h, &thumb).await.is_ok(), "a thumbnail is served to another node");
}

#[tokio::test]
async fn an_image_removed_from_the_last_offering_is_deleted() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let (_, hash, _) = save_offering_with(&h, &jpeg(3, 2)).await;
    let _ = save_with(&h, "cotton-kurta", Vec::new()).await;
    let (w, _) = both_rpc(&h, "intent.image-get", json!({ "hash": hash, "offset": 0 })).await;
    assert_eq!(code(&w), "image-not-found");
}

#[tokio::test]
async fn an_image_two_offerings_share_stays_until_both_drop_it() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let reference = uploaded(&h, &jpeg(3, 2)).await;
    let hash = reference["hash"].as_str().unwrap().to_string();
    let _ = save_with(&h, "shared-one", vec![named(&reference)]).await;
    let _ = save_with(&h, "shared-two", vec![named(&reference)]).await;

    let _ = save_with(&h, "shared-one", Vec::new()).await;
    assert!(shop_bytes(&h, &hash).await.is_ok(), "the second offering still names it");

    let _ = save_with(&h, "shared-two", Vec::new()).await;
    let (w, _) = both_rpc(&h, "intent.image-get", json!({ "hash": hash, "offset": 0 })).await;
    assert_eq!(code(&w), "image-not-found");
}

#[tokio::test]
async fn a_removed_image_is_not_served_while_another_offering_keeps_it() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let reference = uploaded(&h, &jpeg(3, 2)).await;
    let hash = reference["hash"].as_str().unwrap().to_string();

    // The second record is a draft, so it never serves the image, but it
    // keeps the row alive after the active offering drops it.
    let mut draft = offering_params("draft-keeps", vec![named(&reference)]);
    draft["status"] = json!("draft");
    let (_id, w, _n) = set_and_get(&h, draft).await;
    assert!(w["result"]["intent_id"].is_string(), "{w}");
    let _ = save_with(&h, "active-drops", vec![named(&reference)]).await;
    let _ = save_with(&h, "active-drops", Vec::new()).await;

    assert!(shop_bytes(&h, &hash).await.is_err(), "no active offering names it now");
}

#[tokio::test]
async fn a_restore_over_an_active_offering_stops_serving_its_image() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let reference = uploaded(&h, &jpeg(3, 2)).await;
    let hash = reference["hash"].as_str().unwrap().to_string();

    // A bundle of the offering while it is withdrawn.
    let params = offering_params("restored", vec![named(&reference)]);
    let (w, _) = both_rpc(&h, "intent.set", params).await;
    assert!(w["result"]["intent_id"].is_string());
    let (withdrawn, _) =
        both_rpc(&h, "intent.withdraw", json!({ "intent_id": w["result"]["intent_id"] })).await;
    assert!(withdrawn["result"]["record_id"].is_string());
    let (export, _) = both_rpc(&h, "catalog.export", json!({})).await;
    let bundle = export["result"].clone();

    // Active again, so the image is served. A `set` with no status keeps the
    // stored one, which is withdrawn, so the status is named here.
    let mut active = offering_params("restored", vec![named(&reference)]);
    active["status"] = json!("active");
    let (w, _) = both_rpc(&h, "intent.set", active).await;
    assert!(w["result"]["intent_id"].is_string(), "{w}");
    assert!(shop_bytes(&h, &hash).await.is_ok());

    let (w, n) = both_rpc(&h, "catalog.import", json!({ "bundle": bundle })).await;
    assert!(!is_err(&w, -32602), "import: {w}");
    assert_eq!(w, n);
    assert!(
        shop_bytes(&h, &hash).await.is_err(),
        "a restore that withdraws the offering stops serving its image"
    );
}

#[tokio::test]
async fn a_restore_that_drops_an_image_stops_serving_it() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let reference = uploaded(&h, &jpeg(3, 2)).await;
    let hash = reference["hash"].as_str().unwrap().to_string();

    // The bundle holds the offering without its image.
    let _ = save_with(&h, "dropped", Vec::new()).await;
    let (export, _) = both_rpc(&h, "catalog.export", json!({})).await;
    let bundle = export["result"].clone();

    let _ = save_with(&h, "dropped", vec![named(&reference)]).await;
    assert!(shop_bytes(&h, &hash).await.is_ok());

    let (w, _) = both_rpc(&h, "catalog.import", json!({ "bundle": bundle })).await;
    assert!(!is_err(&w, -32602), "import: {w}");
    assert!(shop_bytes(&h, &hash).await.is_err(), "the restored version names no image");
}

#[tokio::test]
async fn shop_image_ignores_unknown_input_fields() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let (_, hash, _) = save_offering_with(&h, &jpeg(3, 2)).await;
    let (w, n) = shop(&h, json!({ "hash": hash, "offset": 0, "something_new": { "a": 1 } })).await;
    assert!(w["result"]["hash"].is_string(), "unknown fields are ignored: {w}");
    assert_eq!(w, n);
}

#[tokio::test]
async fn shop_image_never_reads_past_the_stored_size() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let image = jpeg_of_size(3, 2, 300_000);
    let (_, hash, _) = save_offering_with(&h, &image).await;

    let (w, n) = shop(&h, json!({ "hash": hash, "offset": 0 })).await;
    assert_eq!(w["result"]["bytes"], json!(image.len()));
    let data: String = serde_json::from_value(w["result"]["data"].clone()).unwrap();
    let bytes = decode_base64url(&data).unwrap();
    assert_eq!(bytes.len(), READ_PART_BYTES);
    assert_eq!(w["result"]["done"], false);
    assert_eq!(w, n);
}

#[tokio::test]
async fn shop_image_on_a_node_with_no_images_answers_not_found() {
    let h = harness().await;
    let (w, n) = shop(&h, json!({ "hash": "a".repeat(64), "offset": 0 })).await;
    assert_eq!(code(&w), "image-not-found");
    assert_eq!(w, n);
}

#[tokio::test]
async fn a_restore_whose_row_status_differs_from_its_record_is_refused() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let _ = save_offering_with(&h, &jpeg(3, 2)).await;
    let (export, _) = both_rpc(&h, "catalog.export", json!({})).await;
    let mut value = export["result"].clone();
    let rows = value["sections"]["intents"].as_array_mut().unwrap();
    rows[0]["payload"]["status"] = json!("withdrawn");
    let mut bundle: Bundle = serde_json::from_value(value).unwrap();
    reseal(&mut bundle);
    resign_bundle(&mut bundle, &h.owner, wall_now());

    let (w, n) = both_rpc(&h, "catalog.import", json!({ "bundle": bundle })).await;
    assert_eq!(w["error"]["code"], -32602, "a mismatched status is refused: {w}");
    assert!(w["error"]["message"].as_str().unwrap().contains("status"));
    assert_eq!(w, n);
}
