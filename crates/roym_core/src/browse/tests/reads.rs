use serde_json::to_string;

use super::{attribute, base_taxonomy, payload, variant};
use crate::{
    browse::{AttributeFilter, BrowseColumns, BrowseQuery, PriceFilter, reads},
    intent::attributes::AttributeScalar,
};

fn text(value: &serde_json::Value) -> String {
    to_string(value).expect("a filter serializes")
}

fn fabric_filter() -> AttributeFilter {
    AttributeFilter::Eq {
        code: "fabric".to_string(),
        value: AttributeScalar::Text("cotton".to_string()),
    }
}

fn price() -> PriceFilter {
    PriceFilter { currency: "INR".to_string(), min_minor: Some(100), max_minor: Some(5_000) }
}

#[test]
fn attribute_tokens_cover_every_variant() {
    let mut payload = payload(&["clothing"]);
    payload.attributes = vec![attribute("fabric", AttributeScalar::Text("cotton".to_string()))];
    let mut large = variant("l", 1_200);
    large.attributes = vec![attribute("size", AttributeScalar::Text("l".to_string()))];
    let mut medium = variant("m", 1_000);
    medium.attributes = vec![attribute("size", AttributeScalar::Text("m".to_string()))];
    payload.variants = vec![large, medium];

    let columns = BrowseColumns::from_payload(&payload);
    assert_eq!(columns.attr_tokens, "|fabric=cotton|size=l|size=m|");
}

#[test]
fn a_free_text_value_gets_no_token() {
    let mut payload = payload(&["electronics"]);
    payload.attributes = vec![attribute("brand", AttributeScalar::Text("Acme Home".to_string()))];
    let columns = BrowseColumns::from_payload(&payload);
    assert!(columns.attr_tokens.is_empty(), "{}", columns.attr_tokens);
}

#[test]
fn a_number_and_a_yes_no_get_their_word() {
    let mut payload = payload(&["taxi"]);
    payload.attributes = vec![
        attribute("seats", AttributeScalar::Number(4)),
        attribute("home-visit", AttributeScalar::YesNo(true)),
    ];
    let columns = BrowseColumns::from_payload(&payload);
    assert!(columns.attr_tokens.contains("|seats=4|"), "{}", columns.attr_tokens);
    assert!(columns.attr_tokens.contains("|home-visit=true|"), "{}", columns.attr_tokens);
}

#[test]
fn price_columns_are_the_lowest_and_highest_amount() {
    let mut payload = payload(&["clothing"]);
    payload.price.as_mut().expect("a price").amount_minor = Some(1_200);
    payload.variants = vec![variant("s", 900), variant("xl", 1_500)];
    let columns = BrowseColumns::from_payload(&payload);
    assert_eq!(columns.price_currency.as_deref(), Some("INR"));
    assert_eq!(columns.price_min_minor, Some(900));
    assert_eq!(columns.price_max_minor, Some(1_500));
}

#[test]
fn a_group_category_reads_its_children() {
    let query = BrowseQuery { category: Some("goods".to_string()), ..BrowseQuery::default() };
    let read = reads(&query, base_taxonomy());
    let results = text(&read.results);
    assert!(results.contains("|goods|"), "{results}");
    assert!(results.contains("|clothing|"), "{results}");
}

#[test]
fn the_facet_read_leaves_out_attribute_filters_and_widens_a_child() {
    let query = BrowseQuery {
        category: Some("clothing".to_string()),
        attributes: vec![fabric_filter()],
        ..BrowseQuery::default()
    };
    let read = reads(&query, base_taxonomy());
    let facets = read.facets.expect("a facet read is needed");
    let facets = text(&facets);
    assert!(!facets.contains("attr_tokens"), "{facets}");
    assert!(facets.contains("|goods|"), "{facets}");
    assert!(facets.contains("|clothing|"), "{facets}");
    assert!(text(&read.results).contains("attr_tokens"));
}

#[test]
fn no_facet_read_without_attribute_filters_or_a_child() {
    let group = BrowseQuery { category: Some("goods".to_string()), ..BrowseQuery::default() };
    assert!(reads(&group, base_taxonomy()).facets.is_none());
    let none = BrowseQuery::default();
    assert!(reads(&none, base_taxonomy()).facets.is_none());
    let child = BrowseQuery { category: Some("clothing".to_string()), ..BrowseQuery::default() };
    assert!(reads(&child, base_taxonomy()).facets.is_some());
}

#[test]
fn the_currency_read_asks_only_other_currencies() {
    let query = BrowseQuery { price: Some(price()), ..BrowseQuery::default() };
    let read = reads(&query, base_taxonomy());
    let other = text(&read.other_currency.expect("a price filter needs the count"));
    assert!(other.contains("\"$ne\""), "{other}");
    assert!(other.contains("INR"), "{other}");
    assert!(!other.contains("\"$lte\""), "{other}");
    assert!(!other.contains("\"$gte\":5000"), "{other}");
}

#[test]
fn no_currency_read_without_a_price_filter() {
    assert!(reads(&BrowseQuery::default(), base_taxonomy()).other_currency.is_none());
}

#[test]
fn an_in_filter_with_a_free_text_value_stays_in_the_guest() {
    let query = BrowseQuery {
        attributes: vec![AttributeFilter::In {
            code: "brand".to_string(),
            values: vec![
                AttributeScalar::Text("Acme Home".to_string()),
                AttributeScalar::Text("acme".to_string()),
            ],
        }],
        ..BrowseQuery::default()
    };
    let read = reads(&query, base_taxonomy());
    assert!(!text(&read.results).contains("attr_tokens"));
}

#[test]
fn new_fields_appear_in_each_read() {
    use crate::intent::GiveEntry;
    let query = BrowseQuery {
        categories: Some(vec!["clothing".to_string()]),
        in_return: vec![GiveEntry::GoodsOrService { categories: vec!["clothing".to_string()] }],
        include_unpriced: true,
        price: Some(price()),
        attributes: vec![fabric_filter()],
        ..BrowseQuery::default()
    };
    let read = reads(&query, base_taxonomy());
    let results = text(&read.results);
    let facets = text(&read.facets.expect("facet read"));
    let other = text(&read.other_currency.expect("other currency read"));
    for body in [&results, &facets, &other] {
        assert!(body.contains("categories"), "{body}");
        assert!(body.contains("return_tokens"), "{body}");
        assert!(body.contains("g:goods"), "offer goods expansion misses group: {body}");
    }
    assert!(results.contains("price_min_minor\":null") || results.contains("\"$or\""));
    assert!(facets.contains("\"$or\""));
    assert!(!other.contains("null"), "other-currency must not include unpriced: {other}");
}

#[test]
fn want_in_return_expands_a_group_to_its_children() {
    use crate::intent::{GiveEntry, IntentKind};
    let query = BrowseQuery {
        kind: Some(IntentKind::Want),
        in_return: vec![GiveEntry::GoodsOrService { categories: vec!["goods".to_string()] }],
        ..BrowseQuery::default()
    };
    let results = text(&reads(&query, base_taxonomy()).results);
    assert!(results.contains("g:goods"), "{results}");
    assert!(results.contains("g:clothing"), "{results}");
    assert!(results.contains("g:footwear"), "{results}");
}
