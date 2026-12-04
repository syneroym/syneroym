//! Contract rows for directory thumbnails and `directory.browse`.

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use syneroym_data_db::host_store::RecordWriteValue;
use syneroym_roym_core::{
    backup::Bundle,
    disclosure::encode_base64url,
    image,
    intent::{INTENT_VERSION, IntentKind, derive_intent_id},
    record::RECORD_INTENT,
};

use super::{
    contract_images::png,
    fixtures::{
        both_rpc, enrol_signing, ensure_synorg, full_offering_params, peer_did, resign_bundle,
        set_and_get, sign_as_peer,
    },
    helpers::{Harness, did_for_service, harness},
    image_fixtures::{jpeg, jpeg_of_size, named, offering_with_images, part, put, uploaded},
    trust_fixtures::{issue_credential, service_rows},
};

async fn publish(h: &Harness, params: Value) -> (Value, Value) {
    both_rpc(h, "directory.publish", params).await
}

async fn save_with_thumb(
    h: &Harness,
    slug: &str,
    full: &[u8],
    thumb: &[u8],
) -> (String, String, String) {
    let img_part = part(h, full).await;
    let thumb_part = part(h, thumb).await;
    let (put_w, _) = put(h, vec![img_part], thumb_part).await;
    let reference = put_w["result"].clone();
    let params = offering_with_images(slug, vec![named(&reference)]);
    let (id, gw, _) = set_and_get(h, params).await;
    let env = gw["result"]["envelope"].as_str().unwrap().to_string();
    (id, env, encode_base64url(thumb))
}

async fn thumb_rows(h: &Harness) -> (Vec<Value>, Vec<Value>) {
    let w = service_rows(h, true, "directory", "thumbnails").await;
    let n = service_rows(h, false, "directory", "thumbnails").await;
    (w, n)
}

#[tokio::test]
async fn a_wrong_thumbnail_is_refused_before_any_write() {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    issue_credential(&h, &peer_did()).await;

    // 1. Offering with no image (`no-image`).
    let (_, gw, _) = set_and_get(&h, full_offering_params("no-img", "No image")).await;
    let no_img_env = gw["result"]["envelope"].as_str().unwrap().to_string();
    let (pw, pn) =
        publish(&h, json!({ "envelope": no_img_env, "thumbnail": encode_base64url(&jpeg(2, 2)) }))
            .await;
    assert_eq!(pw, pn);
    assert_eq!(pw["error"]["code"], -32602);
    assert_eq!(pw["error"]["data"]["code"], "thumbnail-mismatch");
    assert_eq!(pw["error"]["data"]["reason"], "no-image");

    // 2. Offering with an image, but bytes exceed 32,768 (`too-large`).
    let reference = uploaded(&h, &jpeg(3, 2)).await;
    let (_, gw, _) = set_and_get(&h, offering_with_images("img-ok", vec![named(&reference)])).await;
    let img_env = gw["result"]["envelope"].as_str().unwrap().to_string();
    let oversized = jpeg_of_size(2, 2, 32_769);
    let (pw, pn) =
        publish(&h, json!({ "envelope": img_env, "thumbnail": encode_base64url(&oversized) }))
            .await;
    assert_eq!(pw, pn);
    assert_eq!(pw["error"]["data"]["code"], "thumbnail-mismatch");
    assert_eq!(pw["error"]["data"]["reason"], "too-large");

    // 3. Valid JPEG whose SHA-256 differs from `images[0].thumb_hash` (`hash`).
    let wrong_jpeg = jpeg(4, 4);
    let (pw, pn) =
        publish(&h, json!({ "envelope": img_env, "thumbnail": encode_base64url(&wrong_jpeg) }))
            .await;
    assert_eq!(pw, pn);
    assert_eq!(pw["error"]["data"]["code"], "thumbnail-mismatch");
    assert_eq!(pw["error"]["data"]["reason"], "hash");

    // 4. A PNG thumbnail whose SHA-256 matches the signed `thumb_hash` (`type`).
    let png_bytes = png(2, 2);
    let png_hash = image::sha256_hex(&png_bytes);
    let png_id = derive_intent_id(&peer_did(), IntentKind::Offer, "png-thumb").unwrap();
    let mut png_payload = full_offering_params("png-thumb", "PNG thumb");
    png_payload["intent_id"] = json!(png_id);
    png_payload["kind"] = json!("offer");
    png_payload["status"] = json!("active");
    png_payload["images"] = json!([{
        "hash": png_hash,
        "media_type": "image/jpeg",
        "width": 2,
        "height": 2,
        "bytes": png_bytes.len(),
        "thumb_hash": png_hash,
    }]);
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    let png_env = sign_as_peer(RECORD_INTENT, INTENT_VERSION, &png_id, png_payload, None, now);
    let (pw, pn) =
        publish(&h, json!({ "envelope": png_env, "thumbnail": encode_base64url(&png_bytes) }))
            .await;
    assert_eq!(pw, pn);
    assert_eq!(pw["error"]["data"]["code"], "thumbnail-mismatch", "{pw}");
    assert_eq!(pw["error"]["data"]["reason"], "type", "{pw}");

    // Nothing was written to publications, publication_log, or thumbnails.
    let (pubs_w, pubs_n) = both_rpc(&h, "directory.publications", json!({})).await;
    assert_eq!(pubs_w, pubs_n);
    assert_eq!(pubs_w["result"]["publications"], json!([]));
    let (tw, tn) = thumb_rows(&h).await;
    assert!(tw.is_empty() && tn.is_empty());
    let log_w = service_rows(&h, true, "directory", "publication_log").await;
    assert!(log_w.is_empty(), "{log_w:?}");
}

#[tokio::test]
async fn a_withdraw_with_a_wrong_thumbnail_still_withdraws() {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    let (id, env, thumb_b64) = save_with_thumb(&h, "wd-thumb", &jpeg(3, 2), &jpeg(2, 2)).await;
    let (pw, pn) = publish(&h, json!({ "envelope": env, "thumbnail": thumb_b64 })).await;
    assert!(pw["result"]["record_id"].is_string() && pn["result"]["record_id"].is_string());

    both_rpc(&h, "intent.withdraw", json!({ "intent_id": id })).await;
    let (gw, _) = both_rpc(&h, "intent.get", json!({ "intent_id": id })).await;
    let wd_env = gw["result"]["envelope"].as_str().unwrap().to_string();
    let (ww, wn) =
        publish(&h, json!({ "envelope": wd_env, "thumbnail": encode_base64url(b"not-an-image") }))
            .await;
    assert_eq!(ww, wn);
    assert_eq!(ww["result"]["withdrawn"], true, "{ww}");
    let (tw, tn) = thumb_rows(&h).await;
    assert!(tw.is_empty() && tn.is_empty());
}

#[tokio::test]
async fn a_replay_with_no_thumbnail_keeps_the_stored_one() {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    let (_id, env, thumb_b64) = save_with_thumb(&h, "replay-keep", &jpeg(3, 2), &jpeg(2, 2)).await;
    let (pw, pn) = publish(&h, json!({ "envelope": env, "thumbnail": thumb_b64 })).await;
    assert!(pw["result"]["record_id"].is_string() && pn["result"]["record_id"].is_string());

    // Replay the exact same envelope with no thumbnail field.
    let (rw, rn) = publish(&h, json!({ "envelope": env })).await;
    assert_eq!(rw, rn);
    assert!(rw["result"]["record_id"].is_string(), "{rw}");

    let (tw, tn) = thumb_rows(&h).await;
    assert_eq!(tw.len(), 1);
    assert_eq!(tn.len(), 1);
    assert_eq!(tw[0]["data"], thumb_b64);
    assert_eq!(tn[0]["data"], thumb_b64);
}

#[tokio::test]
async fn a_new_version_with_another_image_deletes_the_stored_thumbnail() {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    let (_id, env, thumb_b64) = save_with_thumb(&h, "new-img-del", &jpeg(3, 2), &jpeg(2, 2)).await;
    let (pw, pn) = publish(&h, json!({ "envelope": env, "thumbnail": thumb_b64 })).await;
    assert!(pw["result"]["record_id"].is_string() && pn["result"]["record_id"].is_string());
    let (tw, _) = thumb_rows(&h).await;
    assert_eq!(tw.len(), 1);

    // Save a newer version with a different image and publish with no thumbnail.
    let (_id2, env2, _) = save_with_thumb(&h, "new-img-del", &jpeg(5, 5), &jpeg(4, 4)).await;
    let (pw, pn) = publish(&h, json!({ "envelope": env2 })).await;
    assert_eq!(pw, pn);
    assert!(pw["result"]["record_id"].is_string(), "{pw}");

    let (tw, tn) = thumb_rows(&h).await;
    assert!(tw.is_empty() && tn.is_empty(), "stale thumbnail must be deleted");
}

#[tokio::test]
async fn a_refresh_from_a_newer_node_adds_the_thumbnail() {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    let (_id, env, thumb_b64) =
        save_with_thumb(&h, "older-then-newer", &jpeg(3, 2), &jpeg(2, 2)).await;

    // First publish from an older node (no thumbnail).
    let (pw, pn) = publish(&h, json!({ "envelope": env })).await;
    assert!(pw["result"]["record_id"].is_string() && pn["result"]["record_id"].is_string());
    let (tw, _) = thumb_rows(&h).await;
    assert!(tw.is_empty());

    // Save a storefront so the same-version refresh brings a newer storefront
    // alongside the thumbnail.
    both_rpc(
        &h,
        "storefront.set",
        json!({ "name": "Bob Shop", "lang": "en", "shop_address": did_for_service("catalog") }),
    )
    .await;
    let (_, sfn) = both_rpc(&h, "storefront.get", json!({})).await;
    let sf_env = sfn["result"]["envelope"].as_str().unwrap().to_string();

    let (rw, rn) =
        publish(&h, json!({ "envelope": env, "storefront": sf_env, "thumbnail": thumb_b64 })).await;
    assert_eq!(rw, rn);
    let (tw, tn) = thumb_rows(&h).await;
    assert_eq!(tw.len(), 1);
    assert_eq!(tn.len(), 1);
    assert_eq!(tw[0]["data"], thumb_b64);
}

#[tokio::test]
async fn a_stored_thumbnail_is_deleted_by_unpublish_prune_and_import() {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    let (id1, env1, thumb1) = save_with_thumb(&h, "del-unpub", &jpeg(3, 2), &jpeg(2, 2)).await;
    let (pw, pn) = publish(&h, json!({ "envelope": env1, "thumbnail": thumb1 })).await;
    assert!(pw["result"]["record_id"].is_string() && pn["result"]["record_id"].is_string());
    assert_eq!(thumb_rows(&h).await.0.len(), 1);

    // 1. Unpublish deletes it.
    let (uw, un) = both_rpc(&h, "directory.unpublish", json!({ "intent_id": id1 })).await;
    assert_eq!(uw, un);
    assert_eq!(uw["result"]["unpublished"], true);
    let (tw, tn) = thumb_rows(&h).await;
    assert!(tw.is_empty() && tn.is_empty());

    // 2. Prune by time deletes an expired thumbnail row.
    let (id2, env2, thumb2) = save_with_thumb(&h, "del-prune", &jpeg(4, 2), &jpeg(2, 3)).await;
    let (pw, pn) = publish(&h, json!({ "envelope": env2, "thumbnail": thumb2 })).await;
    assert!(pw["result"]["record_id"].is_string() && pn["result"]["record_id"].is_string());
    for (storage, ks) in [(&h.wasm_storage, &h.wasm_ks), (&h.native_storage, &h.native_ks)] {
        let db = storage.open_service_db(&did_for_service("directory"), ks).await.unwrap();
        let row = db.get("thumbnails", &id2, None).await.unwrap().value.unwrap();
        let mut val: Value = serde_json::from_slice(&row.payload).unwrap();
        val["received_at_secs"] = json!(1);
        let write =
            RecordWriteValue { id: id2.clone(), payload: serde_json::to_vec(&val).unwrap() };
        db.put("thumbnails", &write, "test", None).await.unwrap();
    }
    // A fresh publish runs retention prune immediately.
    let (_, gw3, _) = set_and_get(&h, full_offering_params("trigger-prune", "Trigger prune")).await;
    let env3 = gw3["result"]["envelope"].as_str().unwrap().to_string();
    let (pw, pn) = publish(&h, json!({ "envelope": env3 })).await;
    assert!(pw["result"]["record_id"].is_string() && pn["result"]["record_id"].is_string());
    let (tw, tn) = thumb_rows(&h).await;
    assert!(tw.is_empty() && tn.is_empty(), "expired thumbnail must be pruned");

    // 3. Import clears all stored thumbnails before rebuilding.
    let (_id4, env4, thumb4) = save_with_thumb(&h, "del-import", &jpeg(5, 2), &jpeg(3, 3)).await;
    let (pw, pn) = publish(&h, json!({ "envelope": env4, "thumbnail": thumb4 })).await;
    assert!(pw["result"]["record_id"].is_string() && pn["result"]["record_id"].is_string(), "{pw}");
    assert_eq!(thumb_rows(&h).await.0.len(), 1);
    let (_, exp) = both_rpc(&h, "directory.export", json!({})).await;
    let mut bundle: Bundle = serde_json::from_value(exp["result"].clone()).unwrap();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    resign_bundle(&mut bundle, &h.owner, now);
    let (iw, inn) = both_rpc(&h, "directory.import", json!({ "bundle": bundle })).await;
    assert!(iw["result"].is_object() && inn["result"].is_object(), "{iw} {inn}");
    let (tw, tn) = thumb_rows(&h).await;
    assert!(tw.is_empty() && tn.is_empty(), "import must clear thumbnails");
}
