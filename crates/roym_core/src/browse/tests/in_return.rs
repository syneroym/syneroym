use std::slice;

use super::{base_taxonomy, item, payload};
use crate::{
    browse::{BrowseQuery, Skip, Verdict, evaluate, returns_fit},
    intent::{AcceptEntry, GiveEntry, IntentKind, IntentPayload},
    taxonomy::Taxonomy,
};

fn grain_taxonomy() -> Taxonomy {
    Taxonomy::parse(
        r#"{
            "categories": [
                {"code": "grain"},
                {"code": "wheat", "parent": "grain"},
                {"code": "goods"},
                {"code": "clothing", "parent": "goods"}
            ],
            "units": [],
            "payment_methods": ["cash"],
            "attributes": []
        }"#,
    )
    .expect("taxonomy parses")
}

fn with_accepts(payload: &mut IntentPayload, accepts: Vec<AcceptEntry>) {
    payload.accepts = accepts;
}

#[test]
fn currency_and_eep_fit_both_kinds_and_missing_terms_fail() {
    let taxonomy = base_taxonomy();
    let mut offering = payload(&["clothing"]);
    offering.price = None;
    with_accepts(&mut offering, vec![AcceptEntry::Eep]);
    let query = BrowseQuery { in_return: vec![GiveEntry::Eep], ..BrowseQuery::default() };
    assert!(evaluate(&query, taxonomy, &item(&offering), &[], Skip::Nothing, 1_000).is_match());
    let currency_query = BrowseQuery {
        in_return: vec![GiveEntry::Currency { methods: vec![] }],
        ..BrowseQuery::default()
    };
    assert_eq!(
        evaluate(&currency_query, taxonomy, &item(&offering), &[], Skip::Nothing, 1_000),
        Verdict::NoMatch
    );

    let mut priced_no_accepts = payload(&["clothing"]);
    priced_no_accepts.accepts.clear();
    assert!(
        evaluate(&currency_query, taxonomy, &item(&priced_no_accepts), &[], Skip::Nothing, 1_000)
            .is_match()
    );

    let mut neither = payload(&["clothing"]);
    neither.price = None;
    neither.accepts.clear();
    assert_eq!(
        evaluate(&currency_query, taxonomy, &item(&neither), &[], Skip::Nothing, 1_000),
        Verdict::NoMatch
    );

    let mut want = payload(&["clothing"]);
    want.kind = IntentKind::Want;
    want.price = None;
    want.want = Some(crate::intent::WantTerms {
        description: crate::deal::LocalText::plain(
            crate::lang::LangTag::parse("en").unwrap(),
            "Need",
        ),
        required_attributes: vec![],
        area: crate::area::Area::Named { label: "Kothrud".to_string(), code: None },
        window: crate::transaction::TimeWindow { earliest_secs: 0, latest_secs: 10 },
        closes_at_secs: 5_000,
        gives: vec![GiveEntry::Eep],
        budget: None,
    });
    let want_query = BrowseQuery {
        kind: Some(IntentKind::Want),
        in_return: vec![GiveEntry::Eep],
        ..BrowseQuery::default()
    };
    assert!(
        evaluate(&want_query, taxonomy, &item(&want), &want.areas(), Skip::Nothing, 1_000)
            .is_match()
    );
}

#[test]
fn goods_fit_by_subtree_in_both_kinds() {
    let taxonomy = grain_taxonomy();
    let wheat = GiveEntry::GoodsOrService { categories: vec!["wheat".to_string()] };
    let grain = GiveEntry::GoodsOrService { categories: vec!["grain".to_string()] };

    assert!(returns_fit(
        &taxonomy,
        IntentKind::Offer,
        slice::from_ref(&wheat),
        slice::from_ref(&grain)
    ));
    assert!(!returns_fit(
        &taxonomy,
        IntentKind::Offer,
        slice::from_ref(&grain),
        slice::from_ref(&wheat)
    ));
    assert!(returns_fit(
        &taxonomy,
        IntentKind::Want,
        slice::from_ref(&grain),
        slice::from_ref(&wheat)
    ));
    assert!(!returns_fit(
        &taxonomy,
        IntentKind::Want,
        slice::from_ref(&wheat),
        slice::from_ref(&grain)
    ));
    assert!(!returns_fit(&taxonomy, IntentKind::Offer, slice::from_ref(&wheat), &[]));
}
