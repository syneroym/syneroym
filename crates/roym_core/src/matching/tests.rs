use crate::{
    area::Area,
    browse::{AttributeFilter, BrowseSort, returns_fit},
    deal::LocalText,
    intent::{
        AcceptEntry, AddressDisclosure, AttributeScalar, AttributeValue, Budget,
        DEFAULT_INSTANT_CAP, GiveEntry, IntentKind, IntentPayload, IntentStatus, LocationTerms,
        PaymentModel, Price, ServiceLocation, WantTerms,
    },
    lang::LangTag,
    matching::{pair, query_for_want},
    taxonomy::{self, Taxonomy},
    transaction::TimeWindow,
};

fn base_payload() -> IntentPayload {
    let lang = LangTag::parse("en").expect("en");
    IntentPayload {
        intent_id: "int_x".to_string(),
        kind: IntentKind::Offer,
        slug: "x".to_string(),
        title: "X".to_string(),
        summary: "X summary".to_string(),
        lang,
        translations: Vec::new(),
        categories: vec!["clothing".to_string()],
        conversation_address: "did:key:zConv".to_string(),
        shop_address: None,
        inbox_address: None,
        status: IntentStatus::Active,
        extension: None,
        booking: None,
        price: Some(Price {
            currency: "INR".to_string(),
            model: PaymentModel::Fixed,
            amount_minor: Some(1_000),
            tax_included: true,
            fees_minor: None,
        }),
        accepts: Vec::new(),
        product: None,
        service: None,
        location: None,
        relationship: None,
        service_record: None,
        acceptance: Default::default(),
        not_limited: false,
        instant_cap: DEFAULT_INSTANT_CAP,
        deal_terms: None,
        images: Vec::new(),
        attributes: Vec::new(),
        variants: Vec::new(),
        links: Vec::new(),
        want: None,
    }
}

fn want() -> IntentPayload {
    let mut p = base_payload();
    p.kind = IntentKind::Want;
    p.slug = "want".to_string();
    p.intent_id = "int_want".to_string();
    p.price = None;
    p.accepts = Vec::new();
    p.categories = vec!["clothing".to_string()];
    p.attributes = vec![AttributeValue {
        code: "size".to_string(),
        value: AttributeScalar::Text("m".to_string()),
    }];
    p.want = Some(WantTerms {
        description: LocalText::plain(LangTag::parse("en").expect("en"), "Need a kurta"),
        required_attributes: vec![AttributeValue {
            code: "size".to_string(),
            value: AttributeScalar::Text("m".to_string()),
        }],
        area: Area::Circle { lat_e6: 13_000_000, lon_e6: 77_500_000, radius_m: 5_000 },
        window: TimeWindow { earliest_secs: 0, latest_secs: 10_000 },
        closes_at_secs: 5_000,
        gives: vec![GiveEntry::Currency { methods: vec![] }],
        budget: Some(Budget { currency: "INR".to_string(), max_minor: 2_000 }),
    });
    p
}

fn fitting_offering() -> IntentPayload {
    let mut p = base_payload();
    p.intent_id = "int_offer".to_string();
    p.slug = "offer".to_string();
    p.categories = vec!["clothing".to_string()];
    p.attributes = vec![AttributeValue {
        code: "size".to_string(),
        value: AttributeScalar::Text("m".to_string()),
    }];
    p.location = Some(LocationTerms {
        where_: ServiceLocation::AtGiver,
        service_area: vec![Area::Circle {
            lat_e6: 13_000_000,
            lon_e6: 77_500_000,
            radius_m: 2_000,
        }],
        address_disclosure: AddressDisclosure::OnAgreement,
    });
    p.price.as_mut().expect("price").amount_minor = Some(1_500);
    p
}

fn check(taxonomy: &Taxonomy, want: &IntentPayload, offering: &IntentPayload) -> bool {
    pair(taxonomy, want, offering, 1_000, 2_000)
}

#[test]
fn query_for_want_carries_every_hard_filter() {
    let want = want();
    let query = query_for_want(&want);
    assert_eq!(query.kind, Some(IntentKind::Offer));
    assert_eq!(query.categories, Some(vec!["clothing".to_string()]));
    assert!(matches!(query.attributes[0], AttributeFilter::Eq { .. }));
    assert!(query.area.is_some());
    assert_eq!(query.price.as_ref().map(|p| p.currency.as_str()), Some("INR"));
    assert_eq!(query.price.as_ref().and_then(|p| p.max_minor), Some(2_000));
    assert_eq!(query.in_return, want.want.as_ref().unwrap().gives);
    assert!(query.include_unpriced);
    assert!(query.include_remote);
    assert_eq!(query.sort, BrowseSort::Relevance);
    assert!(query.text.is_none());
}

#[test]
fn a_full_fit_matches_each_condition_failing_alone_fails() {
    let tax = taxonomy::base().expect("taxonomy");
    let want = want();
    let offering = fitting_offering();
    assert!(check(tax, &want, &offering));

    let mut wrong_category = offering.clone();
    wrong_category.categories = vec!["footwear".to_string()];
    assert!(!check(tax, &want, &wrong_category));

    let mut missing_attr = offering.clone();
    missing_attr.attributes.clear();
    assert!(!check(tax, &want, &missing_attr));

    let mut far = offering.clone();
    far.location.as_mut().unwrap().service_area =
        vec![Area::Circle { lat_e6: 20_000_000, lon_e6: 77_500_000, radius_m: 2_000 }];
    assert!(!check(tax, &want, &far));

    let mut remote = offering.clone();
    remote.location.as_mut().unwrap().where_ = ServiceLocation::Remote;
    remote.location.as_mut().unwrap().service_area.clear();
    assert!(check(tax, &want, &remote));

    let mut inactive = offering.clone();
    inactive.status = IntentStatus::Withdrawn;
    assert!(!check(tax, &want, &inactive));

    let mut expensive = offering.clone();
    expensive.price.as_mut().unwrap().amount_minor = Some(5_000);
    assert!(!check(tax, &want, &expensive));

    let mut other_currency = offering.clone();
    other_currency.price.as_mut().unwrap().currency = "USD".to_string();
    assert!(!check(tax, &want, &other_currency));

    let mut no_gives = want.clone();
    no_gives.want.as_mut().unwrap().gives = vec![GiveEntry::Eep];
    assert!(!check(tax, &no_gives, &offering));
}

#[test]
fn want_itself_must_be_an_active_unexpired_want() {
    let tax = taxonomy::base().expect("taxonomy");
    let offering = fitting_offering();

    let mut withdrawn = want();
    withdrawn.status = IntentStatus::Withdrawn;
    assert!(!check(tax, &withdrawn, &offering));

    let mut past_close = want();
    past_close.want.as_mut().unwrap().closes_at_secs = 1_500;
    assert!(!pair(tax, &past_close, &offering, 1_000, 2_000));

    let offering_as_want = offering.clone();
    assert!(!check(tax, &offering_as_want, &offering));
}

#[test]
fn priced_no_accepts_takes_currency_and_neither_fails() {
    let tax = taxonomy::base().expect("taxonomy");
    let want = want();
    let mut offering = fitting_offering();
    offering.accepts.clear();
    assert!(check(tax, &want, &offering));

    offering.price = None;
    assert!(!check(tax, &want, &offering));

    let mut with_accepts = fitting_offering();
    with_accepts.accepts =
        vec![AcceptEntry::Currency { methods: vec![], payee: "Seller".to_string() }];
    assert!(check(tax, &want, &with_accepts));
}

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

#[test]
fn goods_match_by_subtree_in_both_directions() {
    let tax = grain_taxonomy();
    let mut want = want();
    want.categories = vec!["grain".to_string()];
    want.want.as_mut().unwrap().gives =
        vec![GiveEntry::GoodsOrService { categories: vec!["wheat".to_string()] }];
    let mut offering = fitting_offering();
    offering.categories = vec!["grain".to_string()];
    offering.accepts = vec![AcceptEntry::GoodsOrService { categories: vec!["grain".to_string()] }];
    assert!(check(&tax, &want, &offering));

    let mut reversed = want.clone();
    reversed.want.as_mut().unwrap().gives =
        vec![GiveEntry::GoodsOrService { categories: vec!["grain".to_string()] }];
    assert!(!returns_fit(
        &tax,
        IntentKind::Offer,
        &[GiveEntry::GoodsOrService { categories: vec!["grain".to_string()] }],
        &[GiveEntry::GoodsOrService { categories: vec!["wheat".to_string()] }],
    ));
}
