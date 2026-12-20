//! A want's own rules: description, area, time, gives and budget.

use super::*;
use crate::{
    area::{Area, AreaError},
    deal::{LocalText, TextTranslation},
    intent::{
        AttributeScalar, AttributeValue, Budget, GiveEntry, IntentError, IntentStatus,
        want::MAX_REQUIRED_ATTRIBUTES,
    },
    lang::LangTag,
    transaction::TimeWindow,
};

fn lang(code: &str) -> LangTag {
    LangTag::parse(code).expect("valid tag")
}

fn error(payload: &IntentPayload) -> IntentError {
    payload.validate().expect_err("refused")
}

#[test]
fn a_want_without_its_block_is_refused() {
    let mut want = want_payload();
    want.want = None;
    assert_eq!(want.validate(), Err(IntentError::WantRequired));
}

#[test]
fn a_want_needs_one_to_eight_categories() {
    let mut empty = want_payload();
    empty.categories.clear();
    assert_eq!(error(&empty).code(), Some("want-categories"));

    let mut too_many = want_payload();
    too_many.categories = (0..MAX_CATEGORIES + 1).map(|i| format!("c{i}")).collect();
    assert_eq!(error(&too_many).code(), Some("want-categories"));
}

#[test]
fn an_empty_or_long_description_is_refused() {
    let mut empty = want_payload();
    empty.want.as_mut().expect("want").description = LocalText::plain(lang("en"), "   ");
    assert_eq!(error(&empty).code(), Some("want-description"));

    let mut long = want_payload();
    long.want.as_mut().expect("want").description = LocalText::plain(lang("en"), "x".repeat(4_097));
    assert_eq!(error(&long).code(), Some("want-description"));
}

#[test]
fn gives_needs_one_to_three_entries_of_distinct_kinds() {
    let mut empty = want_payload();
    empty.want.as_mut().expect("want").gives.clear();
    assert_eq!(error(&empty).code(), Some("want-gives"));

    let mut too_many = want_payload();
    too_many.want.as_mut().expect("want").gives = vec![
        GiveEntry::Currency { methods: Vec::new() },
        GiveEntry::Eep,
        GiveEntry::GoodsOrService { categories: vec!["grain".to_string()] },
        GiveEntry::Eep,
    ];
    assert_eq!(error(&too_many).code(), Some("want-gives"));

    let mut duplicate = want_payload();
    duplicate.want.as_mut().expect("want").gives = vec![GiveEntry::Eep, GiveEntry::Eep];
    assert_eq!(error(&duplicate).code(), Some("want-gives"));
}

#[test]
fn a_goods_give_needs_one_to_eight_categories() {
    for categories in [Vec::new(), vec!["grain".to_string(); MAX_CATEGORIES + 1]] {
        let mut want = want_payload();
        want.want.as_mut().expect("want").gives = vec![GiveEntry::GoodsOrService { categories }];
        assert_eq!(error(&want).code(), Some("accepts-categories"));
    }
}

#[test]
fn a_box_is_refused() {
    let mut want = want_payload();
    want.want.as_mut().expect("want").area =
        Area::Bbox { min_lat_e6: 0, min_lon_e6: 0, max_lat_e6: 10_000, max_lon_e6: 10_000 };
    assert_eq!(error(&want).code(), Some("want-area"));
}

#[test]
fn a_small_circle_is_refused() {
    let mut want = want_payload();
    want.want.as_mut().expect("want").area =
        Area::Circle { lat_e6: 10_000, lon_e6: 10_000, radius_m: 999 };
    assert_eq!(error(&want).code(), Some("want-area"));
}

#[test]
fn an_unrounded_centre_is_refused() {
    let mut want = want_payload();
    want.want.as_mut().expect("want").area =
        Area::Circle { lat_e6: 10_001, lon_e6: 10_000, radius_m: 1_000 };
    assert_eq!(error(&want).code(), Some("want-area"));
}

#[test]
fn a_named_area_and_a_rounded_circle_pass() {
    let mut named = want_payload();
    named.want.as_mut().expect("want").area =
        Area::Named { label: "Market".to_string(), code: None };
    assert!(named.validate().is_ok());

    let mut circle = want_payload();
    circle.want.as_mut().expect("want").area =
        Area::Circle { lat_e6: 10_000, lon_e6: 20_000, radius_m: 1_000 };
    assert!(circle.validate().is_ok());
}

#[test]
fn a_want_area_runs_the_area_checks() {
    let mut out_of_range = want_payload();
    out_of_range.want.as_mut().expect("want").area =
        Area::Circle { lat_e6: 100_000_000, lon_e6: 10_000, radius_m: 1_000 };
    assert!(matches!(error(&out_of_range), IntentError::Area(AreaError::LatOutOfRange(_))));

    let mut empty_label = want_payload();
    empty_label.want.as_mut().expect("want").area =
        Area::Named { label: "  ".to_string(), code: None };
    assert!(matches!(error(&empty_label), IntentError::Area(AreaError::EmptyLabel)));
}

#[test]
fn a_budget_needs_a_known_currency_and_a_positive_amount() {
    let mut unknown = want_payload();
    unknown.want.as_mut().expect("want").budget =
        Some(Budget { currency: "XYZ".to_string(), max_minor: 1 });
    assert_eq!(error(&unknown).code(), Some("want-budget"));

    for amount in [0, -1] {
        let mut zero = want_payload();
        zero.want.as_mut().expect("want").budget =
            Some(Budget { currency: "INR".to_string(), max_minor: amount });
        assert_eq!(error(&zero).code(), Some("want-budget"));
    }
}

#[test]
fn seventeen_attributes_are_too_many() {
    let mut want = want_payload();
    want.want.as_mut().expect("want").required_attributes = (0..MAX_REQUIRED_ATTRIBUTES + 1)
        .map(|i| AttributeValue {
            code: format!("a{i}"),
            value: AttributeScalar::Text("v".to_string()),
        })
        .collect();
    assert_eq!(error(&want), IntentError::TooManyAttributes { max: MAX_REQUIRED_ATTRIBUTES });
    assert_eq!(IntentError::TooManyAttributes { max: MAX_REQUIRED_ATTRIBUTES }.code(), None);
}

#[test]
fn an_attribute_code_needs_the_token_shape() {
    for code in ["", "Bad Code", "a_b"] {
        let mut want = want_payload();
        want.want.as_mut().expect("want").required_attributes = vec![AttributeValue {
            code: code.to_string(),
            value: AttributeScalar::Text("v".to_string()),
        }];
        assert!(matches!(error(&want), IntentError::AttributeCodeShape(_)), "code {code:?}");
        assert_eq!(error(&want).code(), None);
    }
}

#[test]
fn an_attribute_value_needs_one_to_128_bytes() {
    for value in [String::new(), "v".repeat(129)] {
        let mut want = want_payload();
        want.want.as_mut().expect("want").required_attributes = vec![AttributeValue {
            code: "fabric".to_string(),
            value: AttributeScalar::Text(value),
        }];
        assert!(matches!(error(&want), IntentError::AttributeValueShape(_)));
        assert_eq!(error(&want).code(), None);
    }
}

#[test]
fn a_currency_give_checks_its_methods() {
    let mut too_many = want_payload();
    too_many.want.as_mut().expect("want").gives =
        vec![GiveEntry::Currency { methods: vec!["cash".to_string(); MAX_PAYMENT_METHODS + 1] }];
    assert_eq!(error(&too_many), IntentError::TooManyPaymentMethods);
    assert_eq!(error(&too_many).code(), None);

    let mut bad_shape = want_payload();
    bad_shape.want.as_mut().expect("want").gives =
        vec![GiveEntry::Currency { methods: vec!["Cash".to_string()] }];
    assert!(matches!(error(&bad_shape), IntentError::PaymentMethodShape(_)));
    assert_eq!(error(&bad_shape).code(), None);
}

#[test]
fn a_description_translation_error_has_no_code() {
    let mut want = want_payload();
    want.want.as_mut().expect("want").description.translations =
        vec![TextTranslation { lang: lang("en"), text: "Same as the record".to_string() }];
    let refused = error(&want);
    assert!(matches!(refused, IntentError::Translation(_)));
    assert_eq!(refused.code(), None);
}

#[test]
fn close_time_before_issue_or_after_ninety_days_is_refused() {
    let mut before = want_payload();
    before.want.as_mut().expect("want").closes_at_secs = 999;
    assert_eq!(before.validate_times(1_000), Err(IntentError::WantCloseTime));

    let mut far = want_payload();
    far.want.as_mut().expect("want").closes_at_secs = 1_000 + 90 * 86_400 + 1;
    assert_eq!(far.validate_times(1_000), Err(IntentError::WantCloseTime));

    let mut edge = want_payload();
    edge.want.as_mut().expect("want").closes_at_secs = 1_000 + 90 * 86_400;
    assert!(edge.validate_times(1_000).is_ok());
}

#[test]
fn a_window_backwards_or_too_late_is_refused() {
    let mut backwards = want_payload();
    backwards.want.as_mut().expect("want").window =
        TimeWindow { earliest_secs: 2_000, latest_secs: 1_000 };
    assert_eq!(backwards.validate_times(1_000), Err(IntentError::WantWindow));

    let mut far = want_payload();
    far.want.as_mut().expect("want").closes_at_secs = 10_000;
    far.want.as_mut().expect("want").window =
        TimeWindow { earliest_secs: 1_000, latest_secs: 10_000 + 90 * 86_400 + 1 };
    assert_eq!(far.validate_times(1_000), Err(IntentError::WantWindow));
}

#[test]
fn a_draft_want_has_no_time_check() {
    let mut draft = want_payload();
    draft.status = IntentStatus::Draft;
    draft.want.as_mut().expect("want").closes_at_secs = 0;
    assert!(draft.validate_times(1_000).is_ok());
}

#[test]
fn a_withdrawn_want_verifies_after_its_close_time() {
    let mut withdrawn = want_payload();
    withdrawn.status = IntentStatus::Withdrawn;
    withdrawn.want.as_mut().expect("want").closes_at_secs = 1_000;
    let envelope = sign_offering_with_own_issuer(&withdrawn, 2_000);
    let verdict = verify_envelope(&envelope, 2_000);
    assert!(verdict.verified, "{:?}", verdict.reason);
}

#[test]
fn a_huge_issue_time_does_not_overflow() {
    let envelope = sign_offering_with_own_issuer(&want_payload(), u64::MAX);
    let verdict = verify_envelope(&envelope, 0);
    assert!(!verdict.verified);
}

#[test]
fn areas_and_close_time_follow_the_kind() {
    let want = want_payload();
    let area = want.want.as_ref().expect("want").area.clone();
    assert_eq!(want.areas(), vec![area.clone()]);
    assert_eq!(want.closes_at_secs(), Some(want.want.as_ref().expect("want").closes_at_secs));

    let mut offering = core();
    offering.location = Some(LocationTerms {
        where_: crate::intent::ServiceLocation::Remote,
        service_area: vec![area.clone()],
        address_disclosure: crate::intent::AddressDisclosure::Public,
    });
    assert_eq!(offering.areas(), vec![area]);
    assert_eq!(offering.closes_at_secs(), None);
}

#[test]
fn a_verify_failure_carries_the_record_code() {
    let mut want = want_payload();
    want.want.as_mut().expect("want").area =
        Area::Bbox { min_lat_e6: 0, min_lon_e6: 0, max_lat_e6: 10_000, max_lon_e6: 10_000 };
    let envelope = sign_offering_with_own_issuer(&want, 1_000);
    let verdict = verify_envelope(&envelope, 1_000);
    assert!(!verdict.verified);
    assert_eq!(verdict.code.as_deref(), Some("want-area"));
}
