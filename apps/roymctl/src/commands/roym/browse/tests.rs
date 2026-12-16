use std::path::Path;

use serde_json::{Value, json};
use syneroym_roym_core::{
    browse::{ItemPrice, ResultCheck},
    directory::AreaMatch,
};

use super::{
    BrowseArgs, BrowseSortArg, Rpc, build_query, handle_browse_reply, handle_directory_reply,
    print_browse_reply, print_checked_reply,
};
use crate::DEFAULT_GATEWAY_URL;

fn args() -> BrowseArgs {
    BrowseArgs {
        shop: Some("did:key:zShop".to_string()),
        directory: None,
        category: None,
        attr: Vec::new(),
        attr_in: Vec::new(),
        attr_range: Vec::new(),
        currency: None,
        min: None,
        max: None,
        near: None,
        text: None,
        sort: BrowseSortArg::Newest,
        size: None,
        cursor: None,
        thumbnails: false,
        json: false,
        gateway_url: DEFAULT_GATEWAY_URL.to_string(),
        host: None,
    }
}

#[test]
fn build_query_fills_each_flag() {
    let mut args = args();
    args.category = Some("clothing".to_string());
    args.text = Some("kurta".to_string());
    args.near = Some("13.0,77.5,5000".to_string());
    args.sort = BrowseSortArg::PriceAsc;
    args.size = Some(20);
    args.cursor = Some("price-asc.1000.int_x".to_string());
    args.thumbnails = true;
    args.currency = Some("INR".to_string());
    args.min = Some("10.50".to_string());
    args.max = Some("20".to_string());
    let query = build_query(&args).unwrap();
    assert_eq!(query["category"], "clothing");
    assert_eq!(query["text"], "kurta");
    assert_eq!(query["area"]["kind"], "circle");
    assert_eq!(query["sort"], "price-asc");
    assert_eq!(query["page"]["size"], 20);
    assert_eq!(query["page"]["cursor"], "price-asc.1000.int_x");
    assert_eq!(query["thumbnails"], true);
    assert_eq!(query["price"]["currency"], "INR");
    assert_eq!(query["price"]["min_minor"], 1_050);
    assert_eq!(query["price"]["max_minor"], 2_000);
}

#[test]
fn typed_attribute_values() {
    let mut args = args();
    args.attr = vec!["seats=4".to_string()];
    let query = build_query(&args).unwrap();
    assert_eq!(query["attributes"][0]["value"], json!(4));

    args.attr = vec!["home-visit=true".to_string()];
    let query = build_query(&args).unwrap();
    assert_eq!(query["attributes"][0]["value"], json!(true));

    args.attr = vec!["fabric=cotton".to_string()];
    let query = build_query(&args).unwrap();
    assert_eq!(query["attributes"][0]["value"], json!("cotton"));

    args.attr = vec!["not-in-the-taxonomy=anything".to_string()];
    let query = build_query(&args).unwrap();
    assert_eq!(query["attributes"][0]["value"], json!("anything"));
}

#[test]
fn in_and_range_filters_keep_their_shape() {
    let mut args = args();
    args.attr_in = vec!["size=s,m".to_string()];
    args.attr_range = vec!["seats=2..6".to_string()];
    let query = build_query(&args).unwrap();
    assert_eq!(query["attributes"][0]["op"], "in");
    assert_eq!(query["attributes"][0]["values"], json!(["s", "m"]));
    assert_eq!(query["attributes"][1]["op"], "range");
    assert_eq!(query["attributes"][1]["min"], 2);
    assert_eq!(query["attributes"][1]["max"], 6);
}

#[test]
fn a_value_that_does_not_parse_is_refused() {
    let mut args = args();
    args.attr = vec!["seats=four".to_string()];
    assert!(build_query(&args).is_err());
    args.attr = vec!["home-visit=maybe".to_string()];
    assert!(build_query(&args).is_err());
    args.attr = Vec::new();
    args.attr_range = vec!["seats=2-6".to_string()];
    assert!(build_query(&args).is_err());
}

#[test]
fn a_price_bound_needs_a_currency() {
    let mut args = args();
    args.min = Some("10".to_string());
    assert!(build_query(&args).is_err());
}

fn check(title: &str) -> ResultCheck {
    ResultCheck {
        verified: true,
        intent_id: "int_x".to_string(),
        issuer: Some("did:key:zIssuer".to_string()),
        title: title.to_string(),
        price: Some(ItemPrice { currency: "INR".to_string(), amount_minor: Some(120_000) }),
        area_match: AreaMatch::NotQueried,
        shop_address: Some("did:key:zShop".to_string()),
        can_agree_as_listed: true,
        matches_query: true,
        variant_ids: vec!["m".to_string()],
        thumb_ok: true,
        membership: None,
    }
}

fn answer() -> Value {
    json!({
        "results": [{
            "intent_id": "int_x",
            "record_id": "rec_x",
            "envelope": "{}",
            "issued_at_secs": 1,
            "variant_ids": ["m"],
            "area_match": { "kind": "not-queried" },
            "thumb": { "hash": "a".repeat(64), "source": "shop" }
        }],
        "facets": {
            "categories": [{ "code": "clothing", "count": 1 }],
            "attributes": [{ "code": "fabric", "values": [{ "code": "cotton", "count": 1 }] }]
        },
        "truncated": { "results": true, "facets": false },
        "skipped_currency": { "count": 3, "at_least": false },
        "next_cursor": "newest.1.int_x",
        "answered_at_secs": 1
    })
}

/// A signed payload with the fields the check and the printer read.
fn payload() -> Value {
    json!({
        "intent_id": "int_x",
        "kind": "offer",
        "slug": "cotton-kurta",
        "title": "Cotton kurta",
        "summary": "Handloom cotton.",
        "lang": "en",
        "categories": ["clothing"],
        "conversation_address": "did:key:zConversation",
        "shop_address": "did:key:zShop",
        "status": "active",
        "price": { "currency": "INR", "model": "fixed", "amount_minor": 120_000, "tax_included": true },
        "variants": [{
            "variant_id": "m",
            "label": { "lang": "en", "text": "Size M" },
            "attributes": [],
            "amount_minor": 120_000
        }]
    })
}

fn verdict(payload: Value) -> anyhow::Result<Value> {
    Ok(json!({ "verified": true, "payload": payload, "issued_at_secs": 1 }))
}

#[test]
fn prints_results_facets_and_the_next_page() {
    let mut out = Vec::new();
    print_browse_reply(&mut out, &answer(), &[check("Cotton kurta")], Some("did:key:zShop"))
        .unwrap();
    let text = String::from_utf8(out).unwrap();
    assert!(text.contains("1 result(s):"), "{text}");
    assert!(text.contains("Cotton kurta (int_x)"), "{text}");
    assert!(text.contains("1200.00 INR"), "{text}");
    assert!(text.contains("variants: m"), "{text}");
    assert!(text.contains("counts as the source says:"), "{text}");
    assert!(text.contains("fabric: cotton (1)"), "{text}");
    assert!(text.contains("the results stopped at the read limit"), "{text}");
    assert!(text.contains("3 more offering(s) in another currency"), "{text}");
    assert!(text.contains("next page: newest.1.int_x"), "{text}");
}

#[test]
fn an_at_least_count_says_so() {
    let mut answer = answer();
    answer["skipped_currency"] = json!({ "count": 50, "at_least": true });
    let mut out = Vec::new();
    print_browse_reply(&mut out, &answer, &[check("Cotton kurta")], Some("did:key:zShop")).unwrap();
    let text = String::from_utf8(out).unwrap();
    assert!(text.contains("at least 50 more offering(s) in another currency"), "{text}");
}

fn printed(answer: &Value, query: &Value, verdicts: &[anyhow::Result<Value>]) -> String {
    let mut out = Vec::new();
    print_checked_reply(&mut out, answer, query, verdicts, &args()).unwrap();
    String::from_utf8(out).unwrap()
}

#[test]
fn a_failed_verify_is_flagged() {
    let text = printed(&answer(), &json!({}), &[Err(anyhow::anyhow!("no signature"))]);
    assert!(text.contains("not verified"), "{text}");
}

#[test]
fn a_result_that_does_not_match_the_query_is_flagged() {
    let text = printed(&answer(), &json!({ "category": "footwear" }), &[verdict(payload())]);
    assert!(text.contains("does not match the query"), "{text}");
}

#[test]
fn a_wrong_variant_id_is_not_printed() {
    let mut answer = answer();
    answer["results"][0]["variant_ids"] = json!(["ghost"]);
    let text = printed(&answer, &json!({}), &[verdict(payload())]);
    assert!(!text.contains("variants: ghost"), "{text}");
}

#[test]
fn a_thumbnail_that_does_not_hash_is_refused() {
    let mut answer = answer();
    answer["results"][0]["thumb"]["data"] = json!("AAAA");
    let mut payload = payload();
    payload["images"] = json!([{
        "hash": "b".repeat(64),
        "media_type": "image/jpeg",
        "width": 2,
        "height": 2,
        "bytes": 3,
        "thumb_hash": "a".repeat(64),
        "alt": "A cotton kurta",
        "lang": "en"
    }]);
    let text = printed(&answer, &json!({}), &[verdict(payload)]);
    assert!(text.contains("picture does not match"), "{text}");
}

#[test]
fn a_result_from_another_shop_is_flagged() {
    let mut another = payload();
    another["shop_address"] = json!("did:key:zAnotherShop");
    let text = printed(&answer(), &json!({}), &[verdict(another)]);
    assert!(text.contains("not from this shop"), "{text}");

    let mut no_address = payload();
    no_address.as_object_mut().unwrap().remove("shop_address");
    let text = printed(&answer(), &json!({}), &[verdict(no_address)]);
    assert!(text.contains("shop not stated in the offering"), "{text}");
}

#[tokio::test]
async fn an_error_answer_exits_non_zero() {
    let err: anyhow::Result<serde_json::Value> = Err(anyhow::anyhow!("connection refused"));
    let handled = handle_browse_reply(
        &mut Vec::new(),
        err,
        &json!({}),
        &args(),
        Rpc { dir: Path::new("."), run_as: None, ucan_path: None },
    )
    .await;
    assert!(handled.is_err());
    assert_eq!(handled.unwrap_err().to_string(), "connection refused");
}

#[test]
fn a_text_value_keeps_its_bytes() {
    let mut args = args();
    args.attr = vec!["fabric=कॉटन".to_string()];
    let query = build_query(&args).unwrap();
    assert_eq!(query["attributes"][0]["value"], json!("कॉटन"));
}

#[test]
fn directory_reply_prints_membership_and_json() {
    let mut args = args();
    args.shop = None;
    args.directory = Some("did:key:zDir".to_string());
    let reply = json!({
        "answer": answer(),
        "checks": [{
            "verified": true,
            "intent_id": "int_x",
            "title": "Cotton kurta",
            "price": { "currency": "INR", "amount_minor": 120_000 },
            "area_match": { "kind": "not-queried" },
            "shop_address": "did:key:zShop",
            "matches_query": true,
            "variant_ids": ["m"],
            "thumb_ok": true,
            "membership": {
                "kind": "verdict",
                "issuer_did": "did:key:zIss",
                "state": "valid",
                "credential_record_id": "rec_c",
                "issuer": "did:key:zIss",
                "synorg_name": "Guild",
                "scope": { "categories": ["clothing"], "area": [] },
                "expires_at_secs": 100,
                "revocations_checked_as_of_secs": 10
            }
        }]
    });
    let mut out = Vec::new();
    handle_directory_reply(&mut out, Ok(reply.clone()), &args).unwrap();
    let text = String::from_utf8(out).unwrap();
    assert!(text.contains("membership: valid"), "{text}");

    args.json = true;
    let mut json_out = Vec::new();
    handle_directory_reply(&mut json_out, Ok(reply), &args).unwrap();
    let parsed: Value = serde_json::from_slice(&json_out).unwrap();
    assert!(parsed["answer"].is_object());
    assert!(parsed["checks"].is_array());
}
