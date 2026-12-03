//! The shape of an offering's variants and the lowest-amount rule.

use super::core;
use crate::{
    deal::{LocalText, TextTranslation},
    intent::{
        AttributeScalar, AttributeValue, ExtensionRef, IntentError, IntentPayload, IntentStatus,
        IntentTranslation, PaymentModel, Variant,
        attributes::MAX_VARIANT_ATTRIBUTES,
        variants::{MAX_VARIANT_LABEL_LEN, MAX_VARIANTS},
    },
    lang::LangTag,
};

fn lang(code: &str) -> LangTag {
    LangTag::parse(code).expect("valid tag")
}

fn label(text: &str) -> LocalText {
    LocalText::plain(lang("en"), text)
}

fn variant(id: &str, amount_minor: i64) -> Variant {
    Variant {
        variant_id: id.to_string(),
        label: label("Size"),
        attributes: Vec::new(),
        amount_minor,
        sku: None,
    }
}

/// A valid offering with the given variants and a price at their lowest
/// amount.
fn with_variants(variants: Vec<Variant>) -> IntentPayload {
    let mut payload = core();
    payload.status = IntentStatus::Active;
    let price = payload.price.as_mut().expect("a price");
    price.model = PaymentModel::Fixed;
    price.amount_minor = variants.iter().map(|v| v.amount_minor).min();
    payload.variants = variants;
    payload
}

fn two_variants() -> IntentPayload {
    with_variants(vec![variant("m", 1_200), variant("l", 1_300)])
}

#[test]
fn an_offering_with_variants_round_trips() {
    let payload = two_variants();
    payload.validate().expect("valid");
    let json = serde_json::to_value(&payload).unwrap();
    let back: IntentPayload = serde_json::from_value(json).unwrap();
    assert_eq!(back.variants, payload.variants);
    assert_eq!(back.price, payload.price);
}

#[test]
fn thirty_two_variants_are_accepted_and_thirty_three_are_not() {
    let make =
        |count: usize| (0..count).map(|i| variant(&format!("v{i}"), 1_200)).collect::<Vec<_>>();
    assert!(with_variants(make(MAX_VARIANTS)).validate().is_ok());

    let err = with_variants(make(MAX_VARIANTS + 1)).validate().expect_err("refused");
    assert_eq!(err.code(), Some("variants-too-many"));
}

#[test]
fn a_variant_id_has_a_shape() {
    for id in ["", "M", "has space", "a_b", &"a".repeat(33)] {
        let err = with_variants(vec![variant(id, 1_200)]).validate().expect_err("refused");
        assert_eq!(err.code(), Some("variant-id"), "id {id:?}");
        assert_eq!(err.data_variant(), Some(id));
    }
}

#[test]
fn a_variant_id_appears_once() {
    let err = with_variants(vec![variant("m", 1_200), variant("m", 1_300)])
        .validate()
        .expect_err("refused");
    assert_eq!(err.code(), Some("variant-id"));
    assert_eq!(err.data_variant(), Some("m"));
}

#[test]
fn a_variant_label_is_not_empty_or_too_long() {
    for text in [String::new(), "x".repeat(MAX_VARIANT_LABEL_LEN + 1)] {
        let mut payload = with_variants(vec![variant("m", 1_200)]);
        payload.variants[0].label = label(&text);
        let err = payload.validate().expect_err("refused");
        assert_eq!(err.code(), Some("variant-label"));
        assert_eq!(err.data_variant(), Some("m"));
    }
    let mut longest = with_variants(vec![variant("m", 1_200)]);
    longest.variants[0].label = label(&"x".repeat(MAX_VARIANT_LABEL_LEN));
    assert!(longest.validate().is_ok());
}

#[test]
fn a_variant_label_has_the_offerings_languages() {
    let mut translated = with_variants(vec![variant("m", 1_200)]);
    translated.translations = vec![IntentTranslation {
        lang: lang("hi"),
        title: "सूती कुर्ता".to_string(),
        summary: String::new(),
        includes: None,
        excludes: None,
        prerequisites: None,
    }];
    let err = translated.clone().validate().expect_err("a missing translation");
    assert_eq!(err.code(), Some("variant-label-languages"));

    let mut with_hi = translated.clone();
    with_hi.variants[0].label.translations =
        vec![TextTranslation { lang: lang("hi"), text: "आकार".to_string() }];
    assert!(with_hi.validate().is_ok());

    let mut extra = with_hi.clone();
    extra.variants[0]
        .label
        .translations
        .push(TextTranslation { lang: lang("ta"), text: "அளவு".to_string() });
    let err = extra.validate().expect_err("an extra translation");
    assert_eq!(err.code(), Some("variant-label-languages"));

    let mut other_main = with_variants(vec![variant("m", 1_200)]);
    other_main.variants[0].label.lang = lang("hi");
    let err = other_main.validate().expect_err("another main language");
    assert_eq!(err.code(), Some("variant-label-languages"));
}

#[test]
fn eight_variant_attributes_are_accepted_and_nine_are_not() {
    let make = |count: usize| {
        (0..count)
            .map(|i| AttributeValue {
                code: format!("a{i}"),
                value: AttributeScalar::Text("v".to_string()),
            })
            .collect::<Vec<_>>()
    };
    let mut eight = with_variants(vec![variant("m", 1_200)]);
    eight.variants[0].attributes = make(MAX_VARIANT_ATTRIBUTES);
    assert!(eight.validate().is_ok());

    let mut nine = with_variants(vec![variant("m", 1_200)]);
    nine.variants[0].attributes = make(MAX_VARIANT_ATTRIBUTES + 1);
    assert_eq!(
        nine.validate(),
        Err(IntentError::TooManyAttributes { max: MAX_VARIANT_ATTRIBUTES })
    );
}

#[test]
fn a_variant_may_not_repeat_an_offering_attribute() {
    let mut payload = with_variants(vec![variant("m", 1_200)]);
    payload.attributes = vec![AttributeValue {
        code: "fabric".to_string(),
        value: AttributeScalar::Text("cotton".to_string()),
    }];
    payload.variants[0].attributes = vec![AttributeValue {
        code: "fabric".to_string(),
        value: AttributeScalar::Text("silk".to_string()),
    }];
    let err = payload.validate().expect_err("refused");
    assert_eq!(err.code(), Some("attribute-duplicate"));
    assert_eq!(err.data_attribute(), Some("fabric"));
}

#[test]
fn variant_price_rows() {
    // No price at all.
    let mut no_price = two_variants();
    no_price.price = None;
    no_price.accepts.clear();
    assert_eq!(no_price.validate(), Err(IntentError::VariantPrice));

    // A quote-only price.
    let mut quote_only = two_variants();
    let price = quote_only.price.as_mut().unwrap();
    price.model = PaymentModel::QuoteOnly;
    price.amount_minor = None;
    assert_eq!(quote_only.validate(), Err(IntentError::VariantPrice));

    // The price is not the lowest variant amount.
    let mut not_lowest = two_variants();
    not_lowest.price.as_mut().unwrap().amount_minor = Some(1_300);
    assert_eq!(not_lowest.validate(), Err(IntentError::VariantPrice));

    // A variant amount below zero, and above 10^15.
    for amount in [-1, 1_000_000_000_000_001] {
        let mut variant = variant("m", amount);
        variant.label = label("Size");
        let mut payload = with_variants(vec![variant]);
        payload.price.as_mut().unwrap().amount_minor = Some(amount);
        let err = payload.validate().expect_err("refused");
        assert_eq!(err.code(), Some("variant-price"));
        assert_eq!(err.data_variant(), Some("m"));
    }

    // The limit itself passes.
    let mut limit = with_variants(vec![variant("m", 1_000_000_000_000_000)]);
    assert!(limit.validate().is_ok());
    limit.price.as_mut().unwrap().amount_minor = Some(1_000_000_000_000_000);
    assert!(limit.validate().is_ok());
}

#[test]
fn a_variant_sku_is_bounded() {
    let mut longest = with_variants(vec![variant("m", 1_200)]);
    longest.variants[0].sku = Some("s".repeat(64));
    assert!(longest.validate().is_ok());

    let mut too_long = with_variants(vec![variant("m", 1_200)]);
    too_long.variants[0].sku = Some("s".repeat(65));
    assert_eq!(too_long.validate(), Err(IntentError::SkuTooLong));
}

#[test]
fn the_existing_refusals_come_first() {
    let mut payload = with_variants(vec![variant("Bad Id", 1_200)]);
    payload.extension = Some(ExtensionRef { id: "Bad".to_string(), version: 1 });
    let err = payload.validate().expect_err("refused");
    assert_eq!(err.code(), Some("extension-shape"));
}
