use serde_json::to_string;

use super::{attribute, base_taxonomy, item, payload};
use crate::{
    browse::{
        BrowseQuery, FacetRow, MAX_IN_VALUES, PriceFilter, Skip, Verdict, evaluate, facets, reads,
    },
    intent::{IntentPayload, attributes::AttributeScalar},
};

fn id(number: usize) -> String {
    format!("int_{number}")
}

fn with_fabric(fabric: &str, intent_id: &str) -> IntentPayload {
    let mut payload = payload(&["clothing"]);
    payload.intent_id = intent_id.to_string();
    payload.attributes = vec![attribute("fabric", AttributeScalar::Text(fabric.to_string()))];
    payload
}

fn query(intent_ids: Vec<String>) -> BrowseQuery {
    BrowseQuery { intent_ids, ..BrowseQuery::default() }
}

#[test]
fn only_the_listed_ids_are_read() {
    let listed = with_fabric("cotton", &id(1));
    let other = with_fabric("silk", &id(2));
    let query = query(vec![listed.intent_id.clone()]);
    let taxonomy = base_taxonomy();
    assert!(matches!(
        evaluate(&query, taxonomy, &item(&listed), &[], Skip::Nothing, 1_000),
        Verdict::Match { .. }
    ));
    assert_eq!(
        evaluate(&query, taxonomy, &item(&other), &[], Skip::Nothing, 1_000),
        Verdict::NoMatch
    );
}

#[test]
fn an_id_outside_the_list_does_not_match() {
    let other = with_fabric("cotton", &id(2));
    let query = query(vec![id(1)]);
    assert_eq!(
        evaluate(&query, base_taxonomy(), &item(&other), &[], Skip::Nothing, 1_000),
        Verdict::NoMatch
    );
}

#[test]
fn facets_count_only_the_listed_ids() {
    let listed = with_fabric("cotton", &id(1));
    let other = with_fabric("silk", &id(2));
    let query = query(vec![listed.intent_id.clone()]);
    let taxonomy = base_taxonomy();
    let listed_item = item(&listed);
    let other_item = item(&other);
    let rows =
        [FacetRow { item: &listed_item, areas: &[] }, FacetRow { item: &other_item, areas: &[] }];
    let facets = facets(&query, taxonomy, &rows, 1_000);
    let fabric =
        facets.attributes.iter().find(|facet| facet.code == "fabric").expect("a fabric facet");
    let count = |code: &str| {
        fabric.values.iter().find(|value| value.code == code).map(|value| value.count).unwrap_or(0)
    };
    assert_eq!(count("cotton"), 1);
    assert_eq!(count("silk"), 0);
}

/// An exchange browse uses the same read builder as a shop browse, so the id
/// clause must reach every read the exchange makes: the results, the facets
/// and the other-currency count.
#[test]
fn an_exchange_browse_reads_only_the_listed_ids() {
    let query = BrowseQuery {
        category: Some("clothing".to_string()),
        price: Some(PriceFilter { currency: "INR".to_string(), min_minor: None, max_minor: None }),
        intent_ids: vec![id(1), id(2)],
        ..BrowseQuery::default()
    };
    let read = reads(&query, base_taxonomy());
    for filter in [Some(&read.results), read.facets.as_ref(), read.other_currency.as_ref()] {
        let text = to_string(filter.expect("the query forces this read")).expect("a filter");
        assert!(text.contains("\"$in\":[\"int_1\",\"int_2\"]"), "{text}");
    }
}

#[test]
fn too_many_ids_are_refused() {
    let ids = (0..=MAX_IN_VALUES).map(id).collect();
    let error = query(ids).check().expect_err("more ids than the limit");
    assert_eq!(error.field, "intent_ids");
}

#[test]
fn a_bad_id_is_refused() {
    for bad in ["int_Bad", "other_1", "int_a b"] {
        let error = query(vec![bad.to_string()]).check().expect_err(bad);
        assert_eq!(error.field, "intent_ids");
    }
}

#[test]
fn a_repeated_id_is_refused() {
    let error = query(vec![id(1), id(1)]).check().expect_err("a repeated id");
    assert_eq!(error.field, "intent_ids");
}
