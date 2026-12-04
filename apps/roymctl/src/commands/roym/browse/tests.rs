use serde_json::json;
use syneroym_roym_core::browse::{ItemPrice, ResultCheck};

use super::{BrowseArgs, BrowseSortArg, Rpc, build_query, handle_browse_reply, print_browse_reply};
use crate::DEFAULT_GATEWAY_URL;

fn args() -> BrowseArgs {
    BrowseArgs {
        shop: Some("did:key:zShop".to_string()),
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
        title: title.to_string(),
        price: Some(ItemPrice { currency: "INR".to_string(), amount_minor: Some(120_000) }),
        matches_query: true,
        variant_ids: vec!["m".to_string()],
        thumb_ok: true,
    }
}

fn answer() -> serde_json::Value {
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

#[test]
fn prints_results_facets_and_the_next_page() {
    let mut out = Vec::new();
    print_browse_reply(&mut out, &answer(), &[check("Cotton kurta")]).unwrap();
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
fn a_lying_answer_shows_each_failure() {
    let mut unverified = check("Lying");
    unverified.verified = false;
    let mut mismatched = check("Mismatched");
    mismatched.matches_query = false;
    let mut wrong_picture = check("Wrong picture");
    wrong_picture.thumb_ok = false;
    for (check, warning) in [
        (unverified, "not verified"),
        (mismatched, "does not match the query"),
        (wrong_picture, "picture does not match"),
    ] {
        let mut out = Vec::new();
        print_browse_reply(&mut out, &answer(), &[check]).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains(warning), "{text}");
    }
}

#[test]
fn an_at_least_count_says_so() {
    let mut answer = answer();
    answer["skipped_currency"] = json!({ "count": 50, "at_least": true });
    let mut out = Vec::new();
    print_browse_reply(&mut out, &answer, &[check("Cotton kurta")]).unwrap();
    let text = String::from_utf8(out).unwrap();
    assert!(text.contains("at least 50 more offering(s) in another currency"), "{text}");
}

#[tokio::test]
async fn an_error_answer_exits_non_zero() {
    let err: anyhow::Result<serde_json::Value> = Err(anyhow::anyhow!("connection refused"));
    let handled = handle_browse_reply(
        &mut Vec::new(),
        err,
        &json!({}),
        &args(),
        Rpc { dir: std::path::Path::new("."), run_as: None, ucan_path: None },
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
