//! Dual-build parity: the shop reads a buyer's node makes. `directory` makes
//! one bounded outbound call and passes the answer back unchanged; the client
//! checks the hash and the signature.

use serde_json::json;
use syneroym_roym_core::disclosure::decode_base64url;

use super::{
    fixtures::{
        both_rpc, enrol_signing, full_offering_params, jpeg, named, offering_with_images,
        set_and_get, uploaded,
    },
    helpers::{harness, owner_did},
};

fn shop_call(shop_address: &str, method: &str, input: serde_json::Value) -> serde_json::Value {
    json!({ "shop_address": shop_address, "method": method, "input": input })
}

/// Saves an active offering with one image, and answers the image's hash and
/// bytes.
async fn offered_image(h: &super::helpers::Harness, slug: &str) -> (String, Vec<u8>) {
    let image = jpeg(3, 2);
    let reference = uploaded(h, &image).await;
    let mut params = offering_with_images(slug, vec![named(&reference)]);
    params["status"] = json!("active");
    let (_, gw, _) = set_and_get(h, params).await;
    assert!(gw["result"]["intent_id"].is_string(), "{gw}");
    (reference["hash"].as_str().unwrap().to_string(), image)
}

#[tokio::test]
async fn scenario_298_an_image_read_through_the_shop_call_parity() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let (hash, image) = offered_image(&h, "shop-read").await;

    let (w, n) = both_rpc(
        &h,
        "directory.shop-call",
        shop_call("did:key:hForeignShop", "shop.image", json!({ "hash": hash, "offset": 0 })),
    )
    .await;
    assert_eq!(w, n, "directory.shop-call parity");
    let data = w["result"]["data"].as_str().unwrap_or_else(|| panic!("shop answer: {w}"));
    assert_eq!(decode_base64url(data).unwrap(), image);
    assert_eq!(w["result"]["done"], true);
}

#[tokio::test]
async fn scenario_299_a_shop_read_admits_an_anonymous_wire_caller_parity() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let (hash, image) = offered_image(&h, "shop-read-anon").await;

    let (w, n) = both_rpc(
        &h,
        "directory.shop-call",
        shop_call("did:key:hForeignShopAnon", "shop.image", json!({ "hash": hash, "offset": 0 })),
    )
    .await;
    assert_eq!(w, n, "directory.shop-call parity");
    let data = w["result"]["data"].as_str().unwrap_or_else(|| panic!("shop answer: {w}"));
    assert_eq!(decode_base64url(data).unwrap(), image);
}

#[tokio::test]
async fn scenario_300_an_unknown_shop_method_makes_no_call_parity() {
    let h = harness().await;
    // The address reaches no node: a call made at all would answer
    // `shop-unreachable` instead of the method refusal.
    let (w, n) = both_rpc(
        &h,
        "directory.shop-call",
        shop_call("did:key:shop-unbound", "shop.not-a-read", json!({})),
    )
    .await;
    assert_eq!(w, n);
    assert_eq!(w["error"]["data"]["code"], "shop-method-not-allowed");
}

#[tokio::test]
async fn scenario_301_an_answer_over_the_cap_is_refused_parity() {
    let h = harness().await;
    let (w, n) = both_rpc(
        &h,
        "directory.shop-call",
        shop_call("did:key:hOversizedShop", "shop.image", json!({ "hash": "a".repeat(64) })),
    )
    .await;
    assert_eq!(w, n);
    assert_eq!(w["error"]["data"]["code"], "shop-answer-too-large");
}

#[tokio::test]
async fn scenario_302_a_shop_that_does_not_answer_is_unreachable_parity() {
    let h = harness().await;
    for (target, reason) in
        [("did:key:shop-timeout", "timed-out"), ("did:key:shop-unbound", "not-found")]
    {
        let (w, n) = both_rpc(
            &h,
            "directory.shop-call",
            shop_call(target, "shop.image", json!({ "hash": "a".repeat(64) })),
        )
        .await;
        assert_eq!(w, n, "{target} parity");
        assert_eq!(w["error"]["data"]["code"], "shop-unreachable", "{target}: {w}");
        assert_eq!(w["error"]["data"]["reason"], reason, "{target}: {w}");
    }
}

#[tokio::test]
async fn scenario_303_a_remote_refusal_comes_back_unchanged_parity() {
    let h = harness().await;
    let (w, n) = both_rpc(
        &h,
        "directory.shop-call",
        shop_call(
            "did:key:hForeignShop",
            "shop.image",
            json!({ "hash": "a".repeat(64), "offset": 0 }),
        ),
    )
    .await;
    assert_eq!(w, n);
    assert_eq!(w["error"]["data"]["code"], "image-not-found");
    assert_eq!(w["error"]["code"], -32602);
}

#[tokio::test]
async fn scenario_304_the_profile_shop_address_is_copied_parity() {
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

    let mut params = super::fixtures::full_offering_params("profile-shop", "Profile shop");
    params.as_object_mut().unwrap().remove("shop_address");
    params.as_object_mut().unwrap().remove("conversation_address");
    let (id, gw, gn) = set_and_get(&h, params).await;
    assert_eq!(gw, gn);
    let (get, _) = both_rpc(&h, "intent.get", json!({ "intent_id": id })).await;
    let envelope: serde_json::Value =
        serde_json::from_str(get["result"]["envelope"].as_str().unwrap()).unwrap();
    assert_eq!(envelope["payload"]["shop_address"], "did:key:zAliceShop");
}

#[tokio::test]
async fn scenario_305_a_profile_set_with_no_shop_address_keeps_the_stored_one_parity() {
    let h = harness().await;
    enrol_signing(&h, "profile").await;
    let (first, _) = both_rpc(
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
    assert!(first["result"]["record_id"].is_string(), "{first}");

    let (second, _) =
        both_rpc(&h, "profile.set", json!({ "display_name": "Alice", "lang": "en" })).await;
    assert!(second["result"]["record_id"].is_string(), "{second}");
    let envelope: serde_json::Value =
        serde_json::from_str(second["result"]["envelope"].as_str().unwrap()).unwrap();
    assert_eq!(envelope["payload"]["shop_address"], "did:key:zAliceShop");
    assert_eq!(envelope["payload"]["conversation_address"], "did:key:zAliceConv");
}

#[tokio::test]
async fn scenario_315_a_hidden_record_answers_not_found_through_the_shop_call_parity() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let mut draft = full_offering_params("hidden-shop-record", "Draft offering");
    draft["status"] = json!("draft");
    let (id, _, _) = set_and_get(&h, draft).await;
    let link = format!("roym:{}/intent/{id}", owner_did());

    let (w, n) = both_rpc(
        &h,
        "directory.shop-call",
        shop_call("did:key:hForeignShop", "shop.resolve", json!({ "link": link })),
    )
    .await;
    assert_eq!(w, n);
    assert_eq!(w["error"]["data"]["code"], "record-not-found");
}
