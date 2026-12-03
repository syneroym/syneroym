//! Dual-build parity: the storefront record and the two shop reads of a
//! linked record.

use serde_json::{Value, json};
use syneroym_roym_core::disclosure::decode_base64url;

use super::{fixtures::*, helpers::*};

fn shop_call(shop_address: &str, method: &str, input: Value) -> Value {
    json!({ "shop_address": shop_address, "method": method, "input": input })
}

async fn storefront_params(name: &str) -> Value {
    json!({
        "name": name,
        "lang": "hi",
        "about": { "lang": "hi", "text": "ताज़ी सब्ज़ियाँ" },
        "shop_address": did_for_service("catalog"),
    })
}

#[tokio::test]
async fn scenario_309_a_storefront_set_and_get_parity() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let params = storefront_params("राम किराना").await;
    let (set_w, set_n) = both_rpc(&h, "storefront.set", params).await;
    assert_eq!(set_w, set_n, "storefront.set parity");
    assert!(set_w["result"]["record_id"].is_string(), "{set_w}");

    let (get_w, get_n) = both_rpc(&h, "storefront.get", json!({})).await;
    assert_eq!(get_w, get_n, "storefront.get parity");
    let envelope: Value =
        serde_json::from_str(get_w["result"]["envelope"].as_str().unwrap()).unwrap();
    assert_eq!(envelope["payload"]["name"], "राम किराना");
    assert_eq!(get_w["result"]["version_count"], 1);
}

#[tokio::test]
async fn scenario_310_the_profile_shop_address_is_copied_to_the_storefront_parity() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    enrol_signing(&h, "profile").await;
    let (profile, _) = both_rpc(
        &h,
        "profile.set",
        json!({
            "display_name": "Bob",
            "conversation_address": "did:key:zBobConv",
            "shop_address": "did:key:zBobShop",
            "lang": "en",
        }),
    )
    .await;
    assert!(profile["result"]["record_id"].is_string(), "{profile}");

    let mut params = storefront_params("Bob's shop").await;
    params.as_object_mut().unwrap().remove("shop_address");
    let (set_w, set_n) = both_rpc(&h, "storefront.set", params).await;
    assert_eq!(set_w, set_n);
    let (get_w, get_n) = both_rpc(&h, "storefront.get", json!({})).await;
    assert_eq!(get_w, get_n);
    let envelope: Value =
        serde_json::from_str(get_w["result"]["envelope"].as_str().unwrap()).unwrap();
    assert_eq!(envelope["payload"]["shop_address"], "did:key:zBobShop");
}

#[tokio::test]
async fn scenario_311_a_storefront_image_is_served_parity() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let image = jpeg(3, 2);
    let reference = uploaded(&h, &image).await;
    let mut params = storefront_params("Image shop").await;
    params["images"] = json!([named(&reference)]);
    let (set_w, set_n) = both_rpc(&h, "storefront.set", params).await;
    assert_eq!(set_w, set_n);

    let call = shop_call(
        "did:key:hForeignShop",
        "shop.image",
        json!({ "hash": reference["hash"], "offset": 0 }),
    );
    let (w, n) = both_rpc(&h, "directory.shop-call", call).await;
    assert_eq!(w, n, "the storefront image read through the shop call");
    let data = w["result"]["data"].as_str().unwrap_or_else(|| panic!("shop answer: {w}"));
    assert_eq!(decode_base64url(data).unwrap(), image);
}

#[tokio::test]
async fn scenario_312_an_offering_with_links_saves_parity() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let (target, _, _) = set_and_get(&h, full_offering_params("link-target", "Target")).await;

    let mut params = full_offering_params("link-source", "Source");
    params["links"] = json!([
        { "relation": "accessory", "link": format!("roym:{}/intent/{target}", owner_did()) },
        {
            "relation": "alternative",
            "link": "roym:did:key:zOther/intent/int_other",
            "shop_address": "did:key:zOtherShop",
        },
    ]);
    let (_, gw, gn) = set_and_get(&h, params).await;
    assert_eq!(gw, gn, "both builds save the same links");
    let envelope: Value = serde_json::from_str(gw["result"]["envelope"].as_str().unwrap()).unwrap();
    assert_eq!(envelope["payload"]["links"][0]["relation"], "accessory");
    assert_eq!(envelope["payload"]["links"][1]["shop_address"], "did:key:zOtherShop");
}

#[tokio::test]
async fn scenario_313_an_offering_resolved_through_the_shop_call_parity() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let (id, gw, _) = set_and_get(&h, full_offering_params("resolved-shop", "Resolved")).await;
    let link = format!("roym:{}/intent/{id}", owner_did());

    let (w, n) = both_rpc(
        &h,
        "directory.shop-call",
        shop_call("did:key:hForeignShop", "shop.resolve", json!({ "link": link })),
    )
    .await;
    assert_eq!(w, n, "directory.shop-call shop.resolve parity");
    let envelope = w["result"]["envelope"].as_str().unwrap_or_else(|| panic!("{w}"));
    assert_eq!(envelope, gw["result"]["envelope"]);

    let (vw, vn) = both_rpc(&h, "intent.verify", json!({ "envelope": envelope })).await;
    assert_eq!(vw["result"]["verified"], true, "{vw}");
    assert_eq!(vw, vn);
    assert_eq!(vw["result"]["intent_id"], json!(id));
}

#[tokio::test]
async fn scenario_314_the_storefront_resolved_through_the_shop_call_parity() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let params = storefront_params("राम किराना").await;
    both_rpc(&h, "storefront.set", params).await;
    let (get, _) = both_rpc(&h, "storefront.get", json!({})).await;
    let stored = get["result"]["envelope"].as_str().unwrap().to_string();

    let link = format!("roym:{}/storefront/main", owner_did());
    let (w, n) = both_rpc(
        &h,
        "directory.shop-call",
        shop_call("did:key:hForeignShop", "shop.resolve", json!({ "link": link })),
    )
    .await;
    assert_eq!(w, n);
    assert_eq!(w["result"]["envelope"], json!(stored));

    let (vw, vn) = both_rpc(&h, "storefront.verify", json!({ "envelope": stored })).await;
    assert_eq!(vw["result"]["verified"], true, "{vw}");
    assert_eq!(vw, vn);
}
