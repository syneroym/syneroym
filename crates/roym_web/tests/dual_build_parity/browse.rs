//! Dual-build parity for the shop browse query: the same answer from the
//! WASM and native builds, through the wire and through the buyer's node.

use serde_json::{Value, json};
use syneroym_roym_core::{disclosure::encode_base64url, services};

use super::{
    fixtures::{
        add_trust, both_rpc, enrol_signing, ensure_dir2_synorg, ensure_synorg, env,
        exchange_set_settings, full_offering_params, publish_offering_to_primary, set_and_get,
        set_membership_authority_with,
    },
    fixtures_variants::variant_offering_params,
    helpers::{Harness, anon_wire_caller, harness, owner_did},
    image_fixtures::{jpeg, named, offering_with_images, uploaded},
    trust_fixtures::fixture_credential_expires_at_secs,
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
        "exchange.shop-call",
        json!({
            "shop_address": "did:key:hForeignShop",
            "method": "shop.browse",
            "input": { "category": "clothing" }
        }),
    )
    .await;
    assert_eq!(wasm, native, "exchange.shop-call parity");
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
        both_rpc(&h, "exchange.search", json!({ "query": json!({ "category": "agriculture" }) }))
            .await;
    assert_eq!(wasm, native, "exchange.browse group parity");
    assert_eq!(wasm["result"]["results"].as_array().unwrap().len(), 1, "{wasm}");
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
        "exchange.publish",
        json!({ "envelope": envelope, "thumbnail": encode_base64url(&jpeg(4, 4)) }),
    )
    .await;
    assert_eq!(wasm, native);
    assert_eq!(wasm["error"]["code"], -32602);
    assert_eq!(wasm["error"]["data"]["code"], "thumbnail-mismatch");
    assert_eq!(wasm["error"]["data"]["reason"], "hash");
}

#[tokio::test]
async fn scenario_325_directory_browse_with_facets_and_issuers_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    let cats = json!(["clothing", "gardening"]);
    set_membership_authority_with(&h, "Guild", &["clothing", "gardening"]).await;
    exchange_set_settings(
        &h,
        json!({
            "name": "Guild",
            "rules": "r",
            "area": [],
            "categories": cats,
            "support_contact": "s@example.org",
            "dispute_path": "d",
            "retention_secs": 2_592_000,
            "publication_limits": { "window_secs": 86400, "max_per_window": 20 }
        }),
    )
    .await;
    both_rpc(
        &h,
        "credential.issue",
        json!({
            "member_did": owner_did(),
            "categories": cats,
            "expires_at_secs": fixture_credential_expires_at_secs(),
        }),
    )
    .await;
    enrol_signing(&h, "catalog").await;

    let cotton =
        variant_offering_params("dir-browse-cotton", "confirm-first", "did:key:zPeerConversation");
    let (_, cgw, _) = set_and_get(&h, cotton).await;
    both_rpc(&h, "exchange.publish", json!({ "envelope": cgw["result"]["envelope"] })).await;

    let mut silk =
        variant_offering_params("dir-browse-silk", "confirm-first", "did:key:zPeerConversation");
    silk["attributes"] = json!([{ "code": "fabric", "value": "silk" }]);
    let (_, sgw, _) = set_and_get(&h, silk).await;
    both_rpc(&h, "exchange.publish", json!({ "envelope": sgw["result"]["envelope"] })).await;

    let (wasm, native) = h
        .wire_invoke_as(
            services::EXCHANGE,
            &env(
                "exchange.search",
                json!({ "query": json!({
                    "category": "clothing",
                    "attributes": [{ "op": "eq", "code": "fabric", "value": "cotton" }]
                }) }),
            ),
            anon_wire_caller(),
        )
        .await;
    assert_eq!(wasm, native, "exchange.browse parity");
    assert_eq!(wasm["result"]["results"].as_array().unwrap().len(), 1, "{wasm}");
    assert_eq!(wasm["result"]["memberships"].as_array().unwrap().len(), 1, "{wasm}");
}

#[tokio::test]
async fn scenario_327_directory_browse_source_to_second_directory_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    ensure_dir2_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    both_rpc(&h, "exchange.add-source", json!({ "did": "did:key:hForeignWire2" })).await;
    add_trust(&h, "did:key:hForeignWire2").await;

    let params = full_offering_params("dir2-browse-src", "Second Dir Roses");
    let (_, gw, _) = set_and_get(&h, params).await;
    let env_str = gw["result"]["envelope"].as_str().unwrap().to_string();
    let (pw, pn) = h.dir2_local("exchange.publish", json!({ "envelope": env_str })).await;
    assert!(pw["result"]["record_id"].is_string() && pn["result"]["record_id"].is_string());

    let (wasm, native) = both_rpc(
        &h,
        "exchange.browse-source",
        json!({
            "source": "did:key:hForeignWire2",
            "query": { "category": "gardening" }
        }),
    )
    .await;
    assert_eq!(wasm, native, "exchange.browse-source parity");
    let checks = wasm["result"]["checks"].as_array().unwrap();
    assert_eq!(checks.len(), 1, "{wasm}");
    assert_eq!(checks[0]["verified"], true, "{wasm}");
    assert_eq!(checks[0]["membership"]["kind"], "verdict", "{wasm}");
    assert_eq!(checks[0]["membership"]["state"], "valid", "{wasm}");
}

#[tokio::test]
async fn scenario_329_intent_ids_at_a_shop_and_a_directory_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    let params = full_offering_params("intent-ids-hedge", "Intent ids hedge");
    let (id, gateway, _) = set_and_get(&h, params).await;
    let envelope = gateway["result"]["envelope"].as_str().unwrap().to_string();
    both_rpc(&h, "exchange.publish", json!({ "envelope": envelope })).await;

    let query = json!({ "intent_ids": [id, "int_other"] });
    let (shop_wasm, shop_native) = browse(&h, query.clone()).await;
    assert_eq!(shop_wasm, shop_native, "shop.browse intent_ids parity");
    assert_eq!(shop_wasm["result"]["results"].as_array().unwrap().len(), 1, "{shop_wasm}");

    let (dir_wasm, dir_native) = h
        .wire_invoke_as(
            services::EXCHANGE,
            &env("exchange.search", json!({ "query": query })),
            anon_wire_caller(),
        )
        .await;
    assert_eq!(dir_wasm, dir_native, "exchange.browse intent_ids parity");
    assert_eq!(dir_wasm["result"]["results"].as_array().unwrap().len(), 1, "{dir_wasm}");
}

#[tokio::test]
async fn scenario_330_directory_shop_browse_one_page_parity() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let params =
        variant_offering_params("shop-browse-page", "confirm-first", "did:key:zPeerConversation");
    let (id, _, _) = set_and_get(&h, params).await;

    let (wasm, native) = both_rpc(
        &h,
        "exchange.shop-browse",
        json!({
            "shop_address": "did:key:hForeignShop",
            "query": { "intent_ids": [id] },
        }),
    )
    .await;
    assert_eq!(wasm, native, "exchange.shop-browse parity");
    let checks = wasm["result"]["checks"].as_array().unwrap();
    assert_eq!(checks.len(), 1, "{wasm}");
    assert_eq!(checks[0]["verified"], true, "{wasm}");
    assert_eq!(checks[0]["can_agree_as_listed"], true, "{wasm}");
}

#[tokio::test]
async fn scenario_331_a_shop_that_answers_more_results_than_asked_parity() {
    let h = harness().await;
    let (wasm, native) = both_rpc(
        &h,
        "exchange.shop-browse",
        json!({
            "shop_address": "did:key:hGreedyShop",
            "query": { "page": { "size": 1 } },
        }),
    )
    .await;
    assert_eq!(wasm, native, "exchange.shop-browse parity");
    assert_eq!(wasm["error"]["data"]["code"], "shop-answer-too-large", "{wasm}");
    assert_eq!(wasm["error"]["data"]["reason"], "results", "{wasm}");
}

#[tokio::test]
async fn scenario_332_an_unreachable_shop_parity() {
    let h = harness().await;
    let (wasm, native) = both_rpc(
        &h,
        "exchange.shop-browse",
        json!({
            "shop_address": "did:key:hunboundShop",
            "query": {},
        }),
    )
    .await;
    assert_eq!(wasm, native, "exchange.shop-browse parity");
    assert_eq!(wasm["error"]["data"]["code"], "shop-unreachable", "{wasm}");
    assert_eq!(wasm["error"]["data"]["reason"], "not-found", "{wasm}");
}

#[tokio::test]
async fn scenario_328_directory_browse_source_unreachable_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    let (wasm, native) = both_rpc(
        &h,
        "exchange.browse-source",
        json!({
            "source": "did:key:hunboundDirectory",
            "query": {}
        }),
    )
    .await;
    assert_eq!(wasm, native, "unreachable browse-source parity");
    assert_eq!(wasm["error"]["data"]["code"], "source-unreachable", "{wasm}");
    assert_eq!(wasm["error"]["data"]["reason"], "not-found", "{wasm}");
}
