use serde_json::json;

use crate::{
    area::Area,
    browse::{
        AttributeFilter, BrowseQuery, BrowseSort, MAX_ATTRIBUTE_FILTERS, MAX_IN_VALUES,
        MAX_PAGE_SIZE, PageRequest, PriceFilter,
    },
    intent::attributes::AttributeScalar,
};

fn priced_query() -> BrowseQuery {
    BrowseQuery { price: Some(price()), ..BrowseQuery::default() }
}

fn price() -> PriceFilter {
    PriceFilter { currency: "INR".to_string(), min_minor: Some(100), max_minor: Some(5_000) }
}

fn fields(query: &BrowseQuery) -> &'static str {
    query.check().expect_err("the query is refused").field
}

#[test]
fn a_valid_query_passes_with_every_field() {
    let query = BrowseQuery {
        kind: Some(crate::intent::IntentKind::Offer),
        category: None,
        categories: Some(vec!["clothing".to_string()]),
        attributes: vec![
            AttributeFilter::Eq {
                code: "fabric".to_string(),
                value: AttributeScalar::Text("cotton".to_string()),
            },
            AttributeFilter::In {
                code: "size".to_string(),
                values: vec![
                    AttributeScalar::Text("s".to_string()),
                    AttributeScalar::Text("m".to_string()),
                ],
            },
            AttributeFilter::Range { code: "seats".to_string(), min: Some(2), max: Some(6) },
        ],
        price: Some(price()),
        area: Some(Area::Circle { lat_e6: 13_000_000, lon_e6: 77_500_000, radius_m: 5_000 }),
        text: Some("kurta".to_string()),
        sort: BrowseSort::PriceAsc,
        page: PageRequest { size: Some(20), cursor: Some("price-asc.1000.int_x".to_string()) },
        thumbnails: true,
        intent_ids: vec!["int_1".to_string()],
        include_unpriced: true,
        include_remote: true,
        in_return: vec![crate::intent::GiveEntry::Eep],
    };
    query.check().expect("every bound holds");
}

#[test]
fn a_bad_intent_id_is_named_before_a_bad_category() {
    let query = BrowseQuery {
        intent_ids: vec!["not-an-id".to_string()],
        category: Some("Clothing".to_string()),
        ..BrowseQuery::default()
    };
    assert_eq!(fields(&query), "intent_ids");
}

#[test]
fn categories_refuses_both_category_empty_over_eight_and_bad_codes() {
    let both = BrowseQuery {
        category: Some("clothing".to_string()),
        categories: Some(vec!["clothing".to_string()]),
        ..BrowseQuery::default()
    };
    assert_eq!(fields(&both), "categories");
    let empty = BrowseQuery { categories: Some(Vec::new()), ..BrowseQuery::default() };
    assert_eq!(fields(&empty), "categories");
    let too_many = BrowseQuery {
        categories: Some((0..=crate::intent::MAX_CATEGORIES).map(|i| format!("c{i}")).collect()),
        ..BrowseQuery::default()
    };
    assert_eq!(fields(&too_many), "categories");
    let bad =
        BrowseQuery { categories: Some(vec!["Clothing".to_string()]), ..BrowseQuery::default() };
    assert_eq!(fields(&bad), "categories");
}

#[test]
fn in_return_refuses_over_three_entries_and_over_eight_categories() {
    use crate::intent::GiveEntry;
    let too_many = BrowseQuery {
        in_return: vec![GiveEntry::Eep, GiveEntry::Eep, GiveEntry::Eep, GiveEntry::Eep],
        ..BrowseQuery::default()
    };
    assert_eq!(fields(&too_many), "in-return");
    let many_categories = BrowseQuery {
        in_return: vec![GiveEntry::GoodsOrService {
            categories: (0..9).map(|i| format!("c{i}")).collect(),
        }],
        ..BrowseQuery::default()
    };
    assert_eq!(fields(&many_categories), "in-return");
    let bad_code = BrowseQuery {
        in_return: vec![GiveEntry::GoodsOrService { categories: vec!["Bad".to_string()] }],
        ..BrowseQuery::default()
    };
    assert_eq!(fields(&bad_code), "in-return");
}

#[test]
fn a_category_that_is_not_a_code_is_refused() {
    let query = BrowseQuery { category: Some("Clothing".to_string()), ..BrowseQuery::default() };
    assert_eq!(fields(&query), "category");
}

#[test]
fn a_bad_field_earlier_in_the_order_is_named_first() {
    let query = BrowseQuery {
        category: Some("Clothing".to_string()),
        attributes: vec![AttributeFilter::Eq {
            code: "Fabric".to_string(),
            value: AttributeScalar::Number(1),
        }],
        ..BrowseQuery::default()
    };
    assert_eq!(fields(&query), "category");
}

#[test]
fn too_many_attribute_filters_are_refused() {
    let query = BrowseQuery {
        attributes: (0..=MAX_ATTRIBUTE_FILTERS)
            .map(|i| AttributeFilter::Eq {
                code: format!("a{i}"),
                value: AttributeScalar::Number(1),
            })
            .collect(),
        ..BrowseQuery::default()
    };
    assert_eq!(fields(&query), "attributes");
}

#[test]
fn an_attribute_code_that_is_not_a_token_is_refused() {
    let query = BrowseQuery {
        attributes: vec![AttributeFilter::Eq {
            code: "not a code".to_string(),
            value: AttributeScalar::Number(1),
        }],
        ..BrowseQuery::default()
    };
    assert_eq!(fields(&query), "attributes");
}

#[test]
fn an_in_filter_needs_a_bound_number_of_values() {
    let empty = BrowseQuery {
        attributes: vec![AttributeFilter::In { code: "size".to_string(), values: Vec::new() }],
        ..BrowseQuery::default()
    };
    assert_eq!(fields(&empty), "attributes");
    let too_many = BrowseQuery {
        attributes: vec![AttributeFilter::In {
            code: "size".to_string(),
            values: (0..=MAX_IN_VALUES).map(|i| AttributeScalar::Number(i as i64)).collect(),
        }],
        ..BrowseQuery::default()
    };
    assert_eq!(fields(&too_many), "attributes");
}

#[test]
fn a_range_filter_needs_one_bound_and_an_ordered_pair() {
    let neither = BrowseQuery {
        attributes: vec![AttributeFilter::Range {
            code: "seats".to_string(),
            min: None,
            max: None,
        }],
        ..BrowseQuery::default()
    };
    assert_eq!(fields(&neither), "attributes");
    let reversed = BrowseQuery {
        attributes: vec![AttributeFilter::Range {
            code: "seats".to_string(),
            min: Some(6),
            max: Some(2),
        }],
        ..BrowseQuery::default()
    };
    assert_eq!(fields(&reversed), "attributes");
}

#[test]
fn an_unknown_currency_is_refused() {
    let query = BrowseQuery {
        price: Some(PriceFilter { currency: "ZZZ".to_string(), min_minor: None, max_minor: None }),
        ..BrowseQuery::default()
    };
    assert_eq!(fields(&query), "price");
}

#[test]
fn a_price_bound_outside_the_limit_is_refused() {
    for bound in [-1, super::max_amount() + 1] {
        let query = BrowseQuery {
            price: Some(PriceFilter {
                currency: "INR".to_string(),
                min_minor: Some(bound),
                max_minor: None,
            }),
            ..BrowseQuery::default()
        };
        assert_eq!(fields(&query), "price");
    }
}

#[test]
fn a_price_minimum_above_its_maximum_is_refused() {
    let query = BrowseQuery {
        price: Some(PriceFilter {
            currency: "INR".to_string(),
            min_minor: Some(500),
            max_minor: Some(100),
        }),
        ..BrowseQuery::default()
    };
    assert_eq!(fields(&query), "price");
}

#[test]
fn an_area_out_of_range_is_refused() {
    let query = BrowseQuery {
        area: Some(Area::Circle { lat_e6: 90_000_001, lon_e6: 0, radius_m: 5_000 }),
        ..BrowseQuery::default()
    };
    assert_eq!(fields(&query), "area");
}

#[test]
fn text_longer_than_the_limit_is_refused() {
    let query = BrowseQuery {
        text: Some("x".repeat(crate::browse::MAX_QUERY_TEXT_LEN + 1)),
        ..BrowseQuery::default()
    };
    assert_eq!(fields(&query), "text");
}

#[test]
fn a_price_sort_needs_a_price_filter() {
    let query = BrowseQuery { sort: BrowseSort::PriceAsc, ..BrowseQuery::default() };
    assert_eq!(fields(&query), "sort");
    priced_query().check().expect("a price filter makes the sort valid");
}

#[test]
fn a_page_size_outside_the_bounds_is_refused() {
    for size in [0, MAX_PAGE_SIZE + 1] {
        let query = BrowseQuery {
            page: PageRequest { size: Some(size), cursor: None },
            ..BrowseQuery::default()
        };
        assert_eq!(fields(&query), "page.size");
    }
}

#[test]
fn a_cursor_that_does_not_parse_is_refused() {
    let query = BrowseQuery {
        page: PageRequest { size: None, cursor: Some("not a cursor".to_string()) },
        ..BrowseQuery::default()
    };
    assert_eq!(fields(&query), "page.cursor");
}

#[test]
fn a_cursor_from_another_sort_is_refused() {
    let query = BrowseQuery {
        sort: BrowseSort::PriceAsc,
        price: Some(price()),
        page: PageRequest { size: None, cursor: Some("newest.1000.int_x".to_string()) },
        ..BrowseQuery::default()
    };
    assert_eq!(fields(&query), "page.cursor");
}

#[test]
fn a_cursor_longer_than_the_limit_is_refused() {
    let cursor = format!("newest.1000.{}", "x".repeat(crate::browse::MAX_CURSOR_LEN));
    let query = BrowseQuery {
        page: PageRequest { size: None, cursor: Some(cursor) },
        ..BrowseQuery::default()
    };
    assert_eq!(fields(&query), "page.cursor");
}

#[test]
fn an_unknown_input_field_is_ignored() {
    let value = json!({ "category": "clothing", "from_a_newer_node": true });
    let query: BrowseQuery = serde_json::from_value(value).expect("unknown fields are ignored");
    assert_eq!(query.category.as_deref(), Some("clothing"));
}

#[test]
fn the_default_kind_is_an_offering() {
    assert_eq!(BrowseQuery::default().kind(), crate::intent::IntentKind::Offer);
    assert_eq!(BrowseQuery::default().page_size(), crate::browse::DEFAULT_PAGE_SIZE);
}
