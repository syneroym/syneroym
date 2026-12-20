use super::{attribute, base_taxonomy, item, payload, variant};
use crate::{
    area::Area,
    browse::{
        AreaMatch, AttributeFilter, BrowseQuery, PriceFilter, Skip, Verdict, area_match, evaluate,
        item::text_contains,
    },
    intent::{IntentKind, IntentPayload, IntentTranslation, attributes::AttributeScalar},
    lang::LangTag,
};

fn circle(lat_e6: i64, lon_e6: i64, radius_m: u64) -> Area {
    Area::Circle { lat_e6, lon_e6, radius_m }
}

fn size_filter(value: &str) -> AttributeFilter {
    AttributeFilter::Eq {
        code: "size".to_string(),
        value: AttributeScalar::Text(value.to_string()),
    }
}

fn fabric(value: &str) -> AttributeFilter {
    AttributeFilter::Eq {
        code: "fabric".to_string(),
        value: AttributeScalar::Text(value.to_string()),
    }
}

fn price(min: Option<i64>, max: Option<i64>) -> PriceFilter {
    PriceFilter { currency: "INR".to_string(), min_minor: min, max_minor: max }
}

fn with_size(payload: &mut IntentPayload, sizes: &[(&str, i64)]) {
    payload.variants = sizes
        .iter()
        .map(|(id, amount)| {
            let mut variant = variant(id, *amount);
            variant.attributes = vec![attribute("size", AttributeScalar::Text(id.to_string()))];
            variant
        })
        .collect();
}

#[test]
fn no_query_area_reports_whether_the_offering_states_one() {
    assert_eq!(area_match(None, &[]), Some(AreaMatch::NoAreaStated));
    assert_eq!(area_match(None, &[circle(0, 0, 1_000)]), Some(AreaMatch::NotQueried));
}

#[test]
fn area_match_picks_the_best_of_several_areas() {
    let query = circle(13_000_000, 77_500_000, 10_000);
    let far = circle(20_000_000, 77_500_000, 5_000);
    let near = circle(13_001_000, 77_500_000, 5_000);
    assert_eq!(
        area_match(Some(&query), &[far.clone(), near]),
        Some(AreaMatch::Geometric { area_index: 1 })
    );
    assert_eq!(area_match(Some(&query), &[far]), None);
}

#[test]
fn a_named_query_matches_a_named_area() {
    let query = Area::Named { label: "Bengaluru".to_string(), code: None };
    let area = Area::Named { label: "  bengaluru ".to_string(), code: None };
    assert_eq!(
        area_match(Some(&query), &[area]),
        Some(AreaMatch::Named { label: "Bengaluru".to_string() })
    );
    assert_eq!(area_match(Some(&query), &[]), None);
}

#[test]
fn a_named_query_does_not_match_a_geometric_area() {
    let query = Area::Named { label: "Bengaluru".to_string(), code: None };
    assert_eq!(area_match(Some(&query), &[circle(0, 0, 1_000)]), None);
}

#[test]
fn a_group_finds_its_children() {
    let mut payload = payload(&["clothing"]);
    payload.intent_id = "int_child".to_string();
    let query = BrowseQuery { category: Some("goods".to_string()), ..BrowseQuery::default() };
    assert!(
        evaluate(&query, base_taxonomy(), &item(&payload), &[], Skip::Nothing, 1_000).is_match()
    );
}

#[test]
fn a_child_does_not_find_its_group() {
    let payload = payload(&["goods"]);
    let query = BrowseQuery { category: Some("clothing".to_string()), ..BrowseQuery::default() };
    assert_eq!(
        evaluate(&query, base_taxonomy(), &item(&payload), &[], Skip::Nothing, 1_000),
        Verdict::NoMatch
    );
}

#[test]
fn an_unknown_code_matches_exactly() {
    let mut item = item(&payload(&["kurta"]));
    let query = BrowseQuery { category: Some("kurta".to_string()), ..BrowseQuery::default() };
    assert!(evaluate(&query, base_taxonomy(), &item, &[], Skip::Nothing, 1_000).is_match());
    item.categories = vec!["other".to_string()];
    assert_eq!(
        evaluate(&query, base_taxonomy(), &item, &[], Skip::Nothing, 1_000),
        Verdict::NoMatch
    );
}

#[test]
fn a_variant_must_pass_every_test_at_once() {
    let mut payload = payload(&["clothing"]);
    with_size(&mut payload, &[("l", 900), ("s", 400)]);
    let query = BrowseQuery {
        attributes: vec![size_filter("l")],
        price: Some(price(None, Some(500))),
        ..BrowseQuery::default()
    };
    assert_eq!(
        evaluate(&query, base_taxonomy(), &item(&payload), &[], Skip::Nothing, 1_000),
        Verdict::NoMatch
    );
}

#[test]
fn offering_level_attributes_apply_to_every_variant() {
    let mut payload = payload(&["clothing"]);
    payload.attributes = vec![attribute("fabric", AttributeScalar::Text("cotton".to_string()))];
    with_size(&mut payload, &[("l", 900), ("m", 1_000)]);
    let query = BrowseQuery {
        attributes: vec![fabric("cotton"), size_filter("m")],
        ..BrowseQuery::default()
    };
    assert_eq!(
        evaluate(&query, base_taxonomy(), &item(&payload), &[], Skip::Nothing, 1_000),
        Verdict::Match { variant_ids: vec!["m".to_string()], sort_amount: Some(1_000) }
    );
}

#[test]
fn variant_ids_name_every_matching_variant() {
    let mut payload = payload(&["clothing"]);
    with_size(&mut payload, &[("l", 400), ("m", 450), ("xl", 900)]);
    let query = BrowseQuery { price: Some(price(None, Some(500))), ..BrowseQuery::default() };
    assert_eq!(
        evaluate(&query, base_taxonomy(), &item(&payload), &[], Skip::Nothing, 1_000),
        Verdict::Match {
            variant_ids: vec!["l".to_string(), "m".to_string()],
            sort_amount: Some(400)
        }
    );
}

#[test]
fn a_wrongly_typed_value_never_matches() {
    let mut payload = payload(&["taxi"]);
    payload.attributes = vec![attribute("seats", AttributeScalar::Number(4))];
    let query = BrowseQuery {
        attributes: vec![AttributeFilter::Eq {
            code: "seats".to_string(),
            value: AttributeScalar::Text("4".to_string()),
        }],
        ..BrowseQuery::default()
    };
    assert_eq!(
        evaluate(&query, base_taxonomy(), &item(&payload), &[], Skip::Nothing, 1_000),
        Verdict::NoMatch
    );
}

#[test]
fn another_currency_is_counted_not_matched() {
    let payload = payload(&["clothing"]);
    let query = BrowseQuery {
        price: Some(PriceFilter { currency: "USD".to_string(), min_minor: None, max_minor: None }),
        ..BrowseQuery::default()
    };
    assert_eq!(
        evaluate(&query, base_taxonomy(), &item(&payload), &[], Skip::Nothing, 1_000),
        Verdict::OtherCurrency
    );
}

#[test]
fn an_offering_with_no_amount_never_matches_a_price_filter() {
    let mut payload = payload(&["clothing"]);
    payload.price.as_mut().expect("a price").amount_minor = None;
    let query = BrowseQuery { price: Some(price(None, None)), ..BrowseQuery::default() };
    assert_eq!(
        evaluate(&query, base_taxonomy(), &item(&payload), &[], Skip::Nothing, 1_000),
        Verdict::NoMatch
    );
}

#[test]
fn skipping_one_attribute_leaves_the_others_in_force() {
    let mut payload = payload(&["clothing"]);
    payload.attributes = vec![
        attribute("fabric", AttributeScalar::Text("silk".to_string())),
        attribute("size", AttributeScalar::Text("l".to_string())),
    ];
    let query = BrowseQuery {
        attributes: vec![fabric("cotton"), size_filter("l")],
        ..BrowseQuery::default()
    };
    assert_eq!(
        evaluate(&query, base_taxonomy(), &item(&payload), &[], Skip::Nothing, 1_000),
        Verdict::NoMatch
    );
    assert!(
        evaluate(&query, base_taxonomy(), &item(&payload), &[], Skip::Attribute("fabric"), 1_000)
            .is_match()
    );
}

#[test]
fn skipping_the_category_leaves_it_out() {
    let payload = payload(&["footwear"]);
    let query = BrowseQuery { category: Some("clothing".to_string()), ..BrowseQuery::default() };
    assert_eq!(
        evaluate(&query, base_taxonomy(), &item(&payload), &[], Skip::Nothing, 1_000),
        Verdict::NoMatch
    );
    assert!(
        evaluate(&query, base_taxonomy(), &item(&payload), &[], Skip::Category, 1_000).is_match()
    );
}

#[test]
fn a_want_answers_no_match() {
    let payload = payload(&["clothing"]);
    let query = BrowseQuery { kind: Some(IntentKind::Want), ..BrowseQuery::default() };
    assert_eq!(
        evaluate(&query, base_taxonomy(), &item(&payload), &[], Skip::Nothing, 1_000),
        Verdict::NoMatch
    );
}

#[test]
fn an_area_query_drops_an_offering_with_no_area() {
    let payload = payload(&["clothing"]);
    let query =
        BrowseQuery { area: Some(circle(13_000_000, 77_500_000, 5_000)), ..BrowseQuery::default() };
    assert_eq!(
        evaluate(&query, base_taxonomy(), &item(&payload), &[], Skip::Nothing, 1_000),
        Verdict::NoMatch
    );
}

#[test]
fn text_contains_reads_translations_and_ignores_case() {
    let mut payload = payload(&["clothing"]);
    payload.title = "Cotton Kurta".to_string();
    payload.summary = "Handloom cotton.".to_string();
    payload.translations = vec![IntentTranslation {
        lang: LangTag::parse("hi").expect("hi"),
        title: "राम कुर्ता".to_string(),
        summary: String::new(),
        includes: None,
        excludes: None,
        prerequisites: None,
    }];
    assert!(text_contains(&payload, "COTTON"));
    assert!(text_contains(&payload, "kurta"));
    assert!(text_contains(&payload, "राम"));
    assert!(!text_contains(&payload, "silk"));
}

fn want_payload_for_eval(close: u64) -> IntentPayload {
    let mut payload = payload(&["carpentry"]);
    payload.kind = IntentKind::Want;
    payload.price = None;
    payload.want = Some(crate::intent::WantTerms {
        description: crate::deal::LocalText::plain(
            LangTag::parse("en").expect("en"),
            "Fix two doors",
        ),
        required_attributes: Vec::new(),
        area: Area::Named { label: "Kothrud".to_string(), code: None },
        window: crate::transaction::TimeWindow { earliest_secs: 0, latest_secs: 5_000 },
        closes_at_secs: close,
        gives: vec![crate::intent::GiveEntry::Currency { methods: Vec::new() }],
        budget: Some(crate::intent::Budget { currency: "INR".to_string(), max_minor: 5_000 }),
    });
    payload
}

#[test]
fn the_kind_filter_is_symmetric_and_a_want_closes_on_time() {
    let want = want_payload_for_eval(2_000);
    let offering = payload(&["carpentry"]);
    let want_query = BrowseQuery { kind: Some(IntentKind::Want), ..BrowseQuery::default() };
    let offer_query = BrowseQuery::default();

    assert!(
        evaluate(&want_query, base_taxonomy(), &item(&want), &want.areas(), Skip::Nothing, 1_000)
            .is_match()
    );
    assert_eq!(
        evaluate(&offer_query, base_taxonomy(), &item(&want), &want.areas(), Skip::Nothing, 1_000),
        Verdict::NoMatch
    );
    assert!(
        evaluate(&offer_query, base_taxonomy(), &item(&offering), &[], Skip::Nothing, 1_000)
            .is_match()
    );
    assert_eq!(
        evaluate(&want_query, base_taxonomy(), &item(&offering), &[], Skip::Nothing, 1_000),
        Verdict::NoMatch
    );
    assert_eq!(
        evaluate(&want_query, base_taxonomy(), &item(&want), &want.areas(), Skip::Nothing, 2_000),
        Verdict::NoMatch
    );
}

#[test]
fn a_wants_budget_answers_the_price_filter() {
    let want = want_payload_for_eval(2_000);
    let item = item(&want);
    assert_eq!(item.price.as_ref().map(|p| p.amount_minor), Some(Some(5_000)));
    let inside = BrowseQuery {
        kind: Some(IntentKind::Want),
        price: Some(price(Some(4_000), Some(6_000))),
        ..BrowseQuery::default()
    };
    assert!(
        evaluate(&inside, base_taxonomy(), &item, &want.areas(), Skip::Nothing, 1_000).is_match()
    );
    let outside = BrowseQuery {
        kind: Some(IntentKind::Want),
        price: Some(price(Some(6_000), None)),
        ..BrowseQuery::default()
    };
    assert_eq!(
        evaluate(&outside, base_taxonomy(), &item, &want.areas(), Skip::Nothing, 1_000),
        Verdict::NoMatch
    );
}

#[test]
fn include_unpriced_lets_an_unpriced_offering_pass_a_price_filter_only_when_on() {
    let mut payload = payload(&["clothing"]);
    payload.price = None;
    let query = BrowseQuery { price: Some(price(None, Some(5_000))), ..BrowseQuery::default() };
    assert_eq!(
        evaluate(&query, base_taxonomy(), &item(&payload), &[], Skip::Nothing, 1_000),
        Verdict::NoMatch
    );
    let query = BrowseQuery { include_unpriced: true, ..query };
    assert_eq!(
        evaluate(&query, base_taxonomy(), &item(&payload), &[], Skip::Nothing, 1_000),
        Verdict::Match { variant_ids: Vec::new(), sort_amount: None }
    );
    let mut quote_only = payload.clone();
    quote_only.price = Some(crate::intent::Price {
        currency: "INR".to_string(),
        model: crate::intent::PaymentModel::QuoteOnly,
        amount_minor: None,
        tax_included: true,
        fees_minor: None,
    });
    assert!(
        evaluate(&query, base_taxonomy(), &item(&quote_only), &[], Skip::Nothing, 1_000).is_match()
    );
}

#[test]
fn include_remote_lets_a_remote_offering_pass_an_area_query() {
    let mut payload = payload(&["clothing"]);
    payload.location = Some(crate::intent::LocationTerms {
        where_: crate::intent::ServiceLocation::Remote,
        service_area: Vec::new(),
        address_disclosure: crate::intent::AddressDisclosure::OnAgreement,
    });
    let area = circle(13_000_000, 77_500_000, 5_000);
    let query = BrowseQuery { area: Some(area.clone()), ..BrowseQuery::default() };
    assert_eq!(
        evaluate(&query, base_taxonomy(), &item(&payload), &[], Skip::Nothing, 1_000),
        Verdict::NoMatch
    );
    let query = BrowseQuery { include_remote: true, ..query };
    assert!(
        evaluate(&query, base_taxonomy(), &item(&payload), &[], Skip::Nothing, 1_000).is_match()
    );
    let remote_item = item(&payload);
    assert_eq!(crate::browse::item_area_match(&query, &remote_item, &[]), Some(AreaMatch::Remote));
    let mut area_payload = payload.clone();
    area_payload.location.as_mut().unwrap().service_area = vec![area.clone()];
    let area_item = item(&area_payload);
    assert_eq!(
        crate::browse::item_area_match(&query, &area_item, &[area]),
        Some(AreaMatch::Geometric { area_index: 0 })
    );
}

#[test]
fn categories_is_any_of_and_skip_category_skips_it() {
    let payload = payload(&["clothing"]);
    let multiple = BrowseQuery {
        categories: Some(vec!["footwear".to_string(), "clothing".to_string()]),
        ..BrowseQuery::default()
    };
    assert!(
        evaluate(&multiple, base_taxonomy(), &item(&payload), &[], Skip::Nothing, 1_000).is_match()
    );
    let group =
        BrowseQuery { categories: Some(vec!["goods".to_string()]), ..BrowseQuery::default() };
    assert!(
        evaluate(&group, base_taxonomy(), &item(&payload), &[], Skip::Nothing, 1_000).is_match()
    );
    let sin =
        BrowseQuery { categories: Some(vec!["footwear".to_string()]), ..BrowseQuery::default() };
    assert_eq!(
        evaluate(&sin, base_taxonomy(), &item(&payload), &[], Skip::Nothing, 1_000),
        Verdict::NoMatch
    );
    assert!(
        evaluate(&sin, base_taxonomy(), &item(&payload), &[], Skip::Category, 1_000).is_match()
    );
}

#[test]
fn im_21_status_and_close_time_only() {
    let mut paused = payload(&["clothing"]);
    paused.status = crate::intent::IntentStatus::Draft;
    let query =
        BrowseQuery { include_remote: true, include_unpriced: true, ..BrowseQuery::default() };
    assert_eq!(
        evaluate(&query, base_taxonomy(), &item(&paused), &[], Skip::Nothing, 1_000),
        Verdict::NoMatch
    );
    let want = want_payload_for_eval(2_000);
    let want_query = BrowseQuery {
        kind: Some(IntentKind::Want),
        include_remote: true,
        include_unpriced: true,
        ..BrowseQuery::default()
    };
    assert_eq!(
        evaluate(&want_query, base_taxonomy(), &item(&want), &want.areas(), Skip::Nothing, 2_000),
        Verdict::NoMatch
    );
}
