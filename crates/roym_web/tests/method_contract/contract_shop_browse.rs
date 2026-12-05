//! Contract rows for `directory.shop-browse`: one shop page checked on the
//! buyer's node, with no membership step.

use serde_json::json;

use super::{
    fixtures::{both_rpc, enrol_signing, full_offering_params, set_and_get},
    helpers::{harness, owner_did},
    trust_harness::offering_owner_did,
};

#[tokio::test]
async fn checks_each_result_of_a_shop_page() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let (id, _, _) = set_and_get(&h, full_offering_params("shop-browse-check", "Hedge one")).await;

    let (wasm, native) = both_rpc(
        &h,
        "directory.shop-browse",
        json!({ "shop_address": "did:key:hForeignShop", "query": {} }),
    )
    .await;
    assert_eq!(wasm, native, "directory.shop-browse parity");
    let checks = wasm["result"]["checks"].as_array().expect("checks");
    assert_eq!(checks.len(), 1, "{wasm}");
    assert_eq!(checks[0]["verified"], true, "{wasm}");
    assert_eq!(checks[0]["intent_id"], id, "{wasm}");
    assert_eq!(checks[0]["issuer"], owner_did(), "{wasm}");
    assert_eq!(checks[0]["can_agree_as_listed"], false, "{wasm}");
    assert!(checks[0].get("membership").is_none(), "{wasm}");
}

#[tokio::test]
async fn a_result_from_another_owner_is_named_by_its_issuer() {
    let h = harness().await;
    let (wasm, native) = both_rpc(
        &h,
        "directory.shop-browse",
        json!({
            "shop_address": "did:key:hAnotherOwnerShop",
            "query": { "page": { "size": 5 } },
        }),
    )
    .await;
    assert_eq!(wasm, native, "directory.shop-browse parity");
    let checks = wasm["result"]["checks"].as_array().expect("checks");
    assert_eq!(checks.len(), 1, "{wasm}");
    assert_eq!(checks[0]["verified"], true, "{wasm}");
    assert_eq!(checks[0]["issuer"], offering_owner_did(), "{wasm}");
}

#[tokio::test]
async fn more_results_than_asked_are_refused() {
    let h = harness().await;
    let (wasm, native) = both_rpc(
        &h,
        "directory.shop-browse",
        json!({
            "shop_address": "did:key:hGreedyShop",
            "query": { "page": { "size": 1 } },
        }),
    )
    .await;
    assert_eq!(wasm, native, "directory.shop-browse parity");
    assert_eq!(wasm["error"]["data"]["code"], "shop-answer-too-large", "{wasm}");
    assert_eq!(wasm["error"]["data"]["reason"], "results", "{wasm}");
}

#[tokio::test]
async fn an_unreachable_shop_answers_shop_unreachable() {
    let h = harness().await;
    let (wasm, native) = both_rpc(
        &h,
        "directory.shop-browse",
        json!({
            "shop_address": "did:key:hunboundShop",
            "query": {},
        }),
    )
    .await;
    assert_eq!(wasm, native, "directory.shop-browse parity");
    assert_eq!(wasm["error"]["data"]["code"], "shop-unreachable", "{wasm}");
    assert_eq!(wasm["error"]["data"]["reason"], "not-found", "{wasm}");
}
