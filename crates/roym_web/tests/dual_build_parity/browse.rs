//! Dual-build parity for the shop browse query: the same answer from the
//! WASM and native builds, through the wire and through the buyer's node.

use serde_json::{Value, json};
use syneroym_roym_core::{disclosure::encode_base64url, services};

use super::{
    fixtures::{
        both_rpc, enrol_signing, ensure_synorg, env, publish_offering_to_primary, set_and_get,
    },
    fixtures_variants::variant_offering_params,
    helpers::{Harness, anon_wire_caller, harness},
    image_fixtures::{jpeg, named, offering_with_images, uploaded},
};

async fn browse(h: &Harness, query: Value) -> (Value, Value) {
    h.wire_invoke_as(services::CATALOG, &env("shop.browse", query), anon_wire_caller()).await
}

async fn save_kurta(h: &Harness) {
    enrol_signing(h, "catalog").await;
    let params =
        variant_offering_params("browse-kurta", "confirm-first", "did:key:zPeerConversation");
    let (id, wasm, native) = set_and_get(h, params).await;
    assert!(wasm["result"]["intent_id"].is_string(), "{wasm}");
    assert!(native["result"]["intent_id"].is_string(), "{native}");
    assert!(id.starts_with("int_"));
}

#[tokio::test]
async fn scenario_319_shop_browse_by_group_attribute_and_price_parity() {
    let h = harness().await;
    save_kurta(&h).await;
    let query = json!({
        "category": "goods",
        "attributes": [{ "op": "eq", "code": "fabric", "value": "cotton" }],
        "price": { "currency": "EUR", "max_minor": 3_550 }
    });
    let (wasm, native) = browse(&h, query).await;
    assert_eq!(wasm, native, "shop.browse parity");
    let results = wasm["result"]["results"].as_array().unwrap();
    assert_eq!(results.len(), 1, "{wasm}");
    assert_eq!(results[0]["variant_ids"], json!(["m"]), "{wasm}");
}

#[tokio::test]
async fn scenario_320_a_refused_shop_query_parity() {
    let h = harness().await;
    let (wasm, native) = browse(&h, json!({ "page": { "size": 0 } })).await;
    assert_eq!(wasm, native);
    assert_eq!(wasm["error"]["data"]["code"], "browse-query");
    assert_eq!(wasm["error"]["data"]["field"], "page.size");
}

#[tokio::test]
async fn scenario_321_a_shop_browse_for_a_want_is_empty_parity() {
    let h = harness().await;
    let (wasm, native) = browse(&h, json!({ "kind": "want" })).await;
    assert_eq!(wasm, native);
    assert_eq!(wasm["result"]["results"], json!([]));
}

#[tokio::test]
async fn scenario_322_shop_browse_through_the_buyers_node_parity() {
    let h = harness().await;
    save_kurta(&h).await;
    let (wasm, native) = both_rpc(
        &h,
        "directory.shop-call",
        json!({
            "shop_address": "did:key:hForeignShop",
            "method": "shop.browse",
            "input": { "category": "clothing" }
        }),
    )
    .await;
    assert_eq!(wasm, native, "directory.shop-call parity");
    let results = wasm["result"]["results"].as_array().unwrap();
    assert_eq!(results.len(), 1, "{wasm}");
}

#[tokio::test]
async fn scenario_323_shop_facets_ignore_their_own_filter_parity() {
    let h = harness().await;
    save_kurta(&h).await;
    // A second offering with another fabric. The filter leaves it out of the
    // results, but its value must still appear in the facet count.
    let mut silk =
        variant_offering_params("browse-silk", "confirm-first", "did:key:zPeerConversation");
    silk["attributes"] = json!([{ "code": "fabric", "value": "silk" }]);
    let (_, wasm, native) = set_and_get(&h, silk).await;
    assert!(wasm["result"]["intent_id"].is_string(), "{wasm}");
    assert!(native["result"]["intent_id"].is_string(), "{native}");

    let query = json!({
        "category": "clothing",
        "attributes": [{ "op": "eq", "code": "fabric", "value": "cotton" }]
    });
    let (wasm, native) = browse(&h, query).await;
    assert_eq!(wasm, native, "shop.browse parity");
    assert_eq!(wasm["result"]["results"].as_array().unwrap().len(), 1, "{wasm}");
    let facets = wasm["result"]["facets"]["attributes"].as_array().unwrap();
    let fabric = facets.iter().find(|facet| facet["code"] == "fabric").unwrap();
    let count = |code: &str| {
        fabric["values"]
            .as_array()
            .unwrap()
            .iter()
            .find(|value| value["code"] == code)
            .map(|value| value["count"].as_u64().unwrap())
            .unwrap_or(0)
    };
    assert_eq!(count("cotton"), 1, "{fabric}");
    assert_eq!(count("silk"), 1, "{fabric}");
    let size = facets.iter().find(|facet| facet["code"] == "size").unwrap();
    let size_count = |code: &str| {
        size["values"]
            .as_array()
            .unwrap()
            .iter()
            .find(|value| value["code"] == code)
            .map(|value| value["count"].as_u64().unwrap())
            .unwrap_or(0)
    };
    assert_eq!(size_count("m"), 1, "{size}");
    assert_eq!(size_count("l"), 1, "{size}");
}

#[tokio::test]
async fn scenario_324_directory_search_finds_children_of_a_group_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    publish_offering_to_primary(&h, "group-search", "Hedge trimming").await;

    let (wasm, native) =
        both_rpc(&h, "directory.search", json!({ "categories": ["agriculture"] })).await;
    assert_eq!(wasm, native, "directory.search group parity");
    assert_eq!(wasm["result"]["hits"].as_array().unwrap().len(), 1, "{wasm}");
}

#[tokio::test]
async fn scenario_326_a_wrong_thumbnail_is_refused_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    let reference = uploaded(&h, &jpeg(3, 2)).await;
    let params = offering_with_images("parity-bad-thumb", vec![named(&reference)]);
    let (_, gw, _) = set_and_get(&h, params).await;
    let envelope = gw["result"]["envelope"].as_str().unwrap().to_string();

    let (wasm, native) = both_rpc(
        &h,
        "directory.publish",
        json!({ "envelope": envelope, "thumbnail": encode_base64url(&jpeg(4, 4)) }),
    )
    .await;
    assert_eq!(wasm, native);
    assert_eq!(wasm["error"]["code"], -32602);
    assert_eq!(wasm["error"]["data"]["code"], "thumbnail-mismatch");
    assert_eq!(wasm["error"]["data"]["reason"], "hash");
}
