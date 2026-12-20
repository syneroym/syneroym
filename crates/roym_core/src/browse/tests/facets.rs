use super::{attribute, base_taxonomy, item, payload};
use crate::{
    browse::{AttributeFilter, BrowseItem, BrowseQuery, FacetRow, facets},
    intent::attributes::AttributeScalar,
    taxonomy::Taxonomy,
};

fn rows<'a>(items: &'a [BrowseItem]) -> Vec<FacetRow<'a>> {
    items.iter().map(|item| FacetRow { item, areas: &[] }).collect()
}

fn sized(code: &str, value: &str) -> AttributeFilter {
    AttributeFilter::Eq { code: code.to_string(), value: AttributeScalar::Text(value.to_string()) }
}

#[test]
fn a_facet_ignores_its_own_filter() {
    let mut large = payload(&["clothing"]);
    large.intent_id = "int_large".to_string();
    large.attributes = vec![attribute("size", AttributeScalar::Text("l".to_string()))];
    let mut medium = payload(&["clothing"]);
    medium.intent_id = "int_medium".to_string();
    medium.attributes = vec![attribute("size", AttributeScalar::Text("m".to_string()))];
    let items = [item(&large), item(&medium)];
    let rows = rows(&items);
    let query = BrowseQuery { attributes: vec![sized("size", "m")], ..BrowseQuery::default() };
    let facets = facets(&query, base_taxonomy(), &rows, 1_000);
    let size = facets.attributes.iter().find(|facet| facet.code == "size").unwrap();
    let count = |value: &str| {
        size.values.iter().find(|value_count| value_count.code == value).unwrap().count
    };
    assert_eq!(count("l"), 1);
    assert_eq!(count("m"), 1);
}

#[test]
fn the_category_facet_counts_children_of_the_group() {
    let mut clothing = payload(&["clothing"]);
    clothing.intent_id = "int_clothing".to_string();
    let mut footwear = payload(&["footwear"]);
    footwear.intent_id = "int_footwear".to_string();
    let items = [item(&clothing), item(&footwear)];
    let rows = rows(&items);
    let query = BrowseQuery { category: Some("goods".to_string()), ..BrowseQuery::default() };
    let facets = facets(&query, base_taxonomy(), &rows, 1_000);
    let count = |code: &str| {
        facets
            .categories
            .iter()
            .find(|facet| facet.code == code)
            .map(|facet| facet.count)
            .unwrap_or(0)
    };
    assert_eq!(count("clothing"), 1);
    assert_eq!(count("footwear"), 1);
}

#[test]
fn facets_follow_the_taxonomy_order_with_the_parent_rule() {
    let item = item(&payload(&["clothing"]));
    let rows = [FacetRow { item: &item, areas: &[] }];
    let query = BrowseQuery { category: Some("clothing".to_string()), ..BrowseQuery::default() };
    let facets = facets(&query, base_taxonomy(), &rows, 1_000);
    let codes: Vec<&str> = facets.attributes.iter().map(|facet| facet.code.as_str()).collect();
    assert_eq!(codes, ["fabric", "size"]);
}

#[test]
fn number_and_text_attributes_have_no_facet() {
    let mut taxi = payload(&["taxi"]);
    taxi.attributes = vec![attribute("seats", AttributeScalar::Number(4))];
    let taxi_item = item(&taxi);
    let rows = [FacetRow { item: &taxi_item, areas: &[] }];
    let query = BrowseQuery { category: Some("taxi".to_string()), ..BrowseQuery::default() };
    let found = facets(&query, base_taxonomy(), &rows, 1_000);
    assert!(!found.attributes.iter().any(|facet| facet.code == "seats"));

    let mut shop = payload(&["electronics"]);
    shop.attributes = vec![attribute("brand", AttributeScalar::Text("acme".to_string()))];
    let shop_item = item(&shop);
    let rows = [FacetRow { item: &shop_item, areas: &[] }];
    let query = BrowseQuery { category: Some("electronics".to_string()), ..BrowseQuery::default() };
    let found = facets(&query, base_taxonomy(), &rows, 1_000);
    assert!(!found.attributes.iter().any(|facet| facet.code == "brand"));
}

#[test]
fn facets_stop_at_their_value_cap() {
    let choices: Vec<String> = (0..40).map(|i| format!("c{i}")).collect();
    let json = serde_json::json!({
        "categories": [{ "code": "cat" }, { "code": "sub", "parent": "cat" }],
        "units": [],
        "payment_methods": ["cash"],
        "attributes": [{
            "code": "many",
            "categories": ["cat"],
            "value": { "type": "choice", "choices": choices }
        }]
    });
    let taxonomy = Taxonomy::parse(&json.to_string()).expect("the taxonomy parses");
    let mut payload = payload(&["cat"]);
    payload.attributes = vec![attribute("many", AttributeScalar::Text("c0".to_string()))];
    let browse_item = item(&payload);
    let rows = [FacetRow { item: &browse_item, areas: &[] }];
    let query = BrowseQuery::default();
    let found = facets(&query, &taxonomy, &rows, 1_000);
    let many = found.attributes.iter().find(|facet| facet.code == "many").unwrap();
    assert_eq!(many.values.len(), 32);
}

#[test]
fn no_category_facet_when_categories_is_set() {
    let item = item(&payload(&["clothing"]));
    let rows = [FacetRow { item: &item, areas: &[] }];
    let query =
        BrowseQuery { categories: Some(vec!["clothing".to_string()]), ..BrowseQuery::default() };
    let found = facets(&query, base_taxonomy(), &rows, 1_000);
    assert!(found.categories.is_empty());
}
