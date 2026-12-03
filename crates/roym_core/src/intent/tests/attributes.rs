//! The shape of an attribute value, and the type check the owner's node runs
//! when it saves.

use super::*;
use crate::{
    deal::LocalText,
    intent::{
        Variant,
        attributes::{
            self, MAX_ATTRIBUTE_NUMBER, MAX_ATTRIBUTE_VALUE_LEN, MAX_ATTRIBUTES, check_shape,
        },
    },
    lang::LangTag,
    taxonomy::{self},
};

fn value(code: &str, value: AttributeScalar) -> AttributeValue {
    AttributeValue { code: code.to_string(), value }
}

fn text(code: &str, text: &str) -> AttributeValue {
    value(code, AttributeScalar::Text(text.to_string()))
}

#[test]
fn each_scalar_type_round_trips() {
    for scalar in [
        AttributeScalar::Text("cotton".to_string()),
        AttributeScalar::Number(4),
        AttributeScalar::YesNo(true),
    ] {
        let attribute = value("fabric", scalar);
        let json = serde_json::to_value(&attribute).unwrap();
        let back: AttributeValue = serde_json::from_value(json).unwrap();
        assert_eq!(back, attribute);
    }

    // A want's old string value is a text value and stays valid.
    let old: AttributeValue =
        serde_json::from_value(serde_json::json!({ "code": "fabric", "value": "cotton" })).unwrap();
    assert_eq!(old.value, AttributeScalar::Text("cotton".to_string()));
}

#[test]
fn an_attribute_code_appears_once() {
    let err = check_shape(&[text("fabric", "cotton"), text("fabric", "silk")], MAX_ATTRIBUTES)
        .expect_err("refused");
    assert_eq!(err.code(), Some("attribute-duplicate"));
    assert_eq!(err.data_attribute(), Some("fabric"));
}

#[test]
fn a_want_may_not_repeat_a_code() {
    let mut want = want_payload();
    want.want.as_mut().expect("want").required_attributes =
        vec![text("size", "m"), text("size", "l")];
    let err = want.validate().expect_err("refused");
    assert_eq!(err.code(), Some("attribute-duplicate"));
    assert_eq!(err.data_attribute(), Some("size"));
}

#[test]
fn sixteen_attributes_are_accepted_and_seventeen_are_not() {
    let sixteen: Vec<_> = (0..MAX_ATTRIBUTES).map(|i| text(&format!("a{i}"), "v")).collect();
    assert!(check_shape(&sixteen, MAX_ATTRIBUTES).is_ok());

    let seventeen: Vec<_> = (0..=MAX_ATTRIBUTES).map(|i| text(&format!("a{i}"), "v")).collect();
    assert_eq!(
        check_shape(&seventeen, MAX_ATTRIBUTES),
        Err(IntentError::TooManyAttributes { max: MAX_ATTRIBUTES })
    );
}

#[test]
fn an_attribute_code_has_a_shape() {
    for code in ["", "Bad Code", "a_b", &"a".repeat(65)] {
        let err = check_shape(&[text(code, "v")], MAX_ATTRIBUTES).expect_err("refused");
        assert!(matches!(err, IntentError::AttributeCodeShape(_)), "code {code:?}");
        assert_eq!(err.code(), None);
    }
}

#[test]
fn a_text_value_is_one_to_128_bytes() {
    for text_len in [0, MAX_ATTRIBUTE_VALUE_LEN + 1] {
        let err = check_shape(&[text("fabric", &"v".repeat(text_len))], MAX_ATTRIBUTES)
            .expect_err("refused");
        assert!(matches!(err, IntentError::AttributeValueShape(_)));
        assert_eq!(err.code(), None);
    }
    for text_len in [1, MAX_ATTRIBUTE_VALUE_LEN] {
        assert!(check_shape(&[text("fabric", &"v".repeat(text_len))], MAX_ATTRIBUTES).is_ok());
    }
}

#[test]
fn a_number_value_fits_a_double() {
    for accepted in [MAX_ATTRIBUTE_NUMBER, -MAX_ATTRIBUTE_NUMBER] {
        assert!(
            check_shape(&[value("seats", AttributeScalar::Number(accepted))], MAX_ATTRIBUTES)
                .is_ok()
        );
    }
    for refused in [MAX_ATTRIBUTE_NUMBER + 1, -MAX_ATTRIBUTE_NUMBER - 1] {
        let err = check_shape(&[value("seats", AttributeScalar::Number(refused))], MAX_ATTRIBUTES)
            .expect_err("refused");
        assert!(matches!(err, IntentError::AttributeValueShape(_)));
    }
}

#[test]
fn an_unknown_attribute_takes_any_type() {
    let taxonomy = taxonomy::base().expect("base taxonomy");
    let mut want = want_payload();
    want.want.as_mut().expect("want").required_attributes =
        vec![text("handloom", "silk"), value("handloom", AttributeScalar::Number(3))];
    assert!(attributes::check_types(&want, taxonomy).is_ok());
}

#[test]
fn check_types_reads_a_wants_required_values() {
    let taxonomy = taxonomy::base().expect("base taxonomy");
    let rows = [
        ("fabric", AttributeScalar::Text("cotton".to_string()), true),
        ("fabric", AttributeScalar::Text("khadi".to_string()), false),
        ("fabric", AttributeScalar::Number(4), false),
        ("seats", AttributeScalar::Text("4".to_string()), false),
        ("seats", AttributeScalar::Number(4), true),
        ("home-visit", AttributeScalar::Text("yes".to_string()), false),
        ("home-visit", AttributeScalar::YesNo(true), true),
        ("brand", AttributeScalar::YesNo(true), false),
    ];
    for (code, scalar, accepted) in rows {
        let mut want = want_payload();
        want.want.as_mut().expect("want").required_attributes = vec![value(code, scalar)];
        let result = attributes::check_types(&want, taxonomy);
        if accepted {
            assert!(result.is_ok(), "{code} should pass");
        } else {
            let err = result.expect_err("refused");
            assert_eq!(err.code(), Some("attribute-value"), "{code}");
            assert_eq!(err.data_attribute(), Some(code));
        }
    }
}

#[test]
fn check_types_rows() {
    let taxonomy = taxonomy::base().expect("base taxonomy");
    let rows = [
        ("fabric", AttributeScalar::Text("cotton".to_string()), true),
        ("fabric", AttributeScalar::Text("khadi".to_string()), false),
        ("fabric", AttributeScalar::Number(4), false),
        ("seats", AttributeScalar::Text("4".to_string()), false),
        ("seats", AttributeScalar::Number(4), true),
        ("home-visit", AttributeScalar::Text("yes".to_string()), false),
        ("home-visit", AttributeScalar::YesNo(true), true),
        ("brand", AttributeScalar::YesNo(true), false),
    ];
    for (code, scalar, accepted) in rows {
        let mut offering = core();
        offering.attributes = vec![value(code, scalar)];
        let result = attributes::check_types(&offering, taxonomy);
        if accepted {
            assert!(result.is_ok(), "{code} should pass");
        } else {
            let err = result.expect_err("refused");
            assert_eq!(err.code(), Some("attribute-value"), "{code}");
            assert_eq!(err.data_attribute(), Some(code));
        }
    }
}

#[test]
fn a_known_attribute_outside_the_categories_is_checked_by_type() {
    let taxonomy = taxonomy::base().expect("base taxonomy");
    let mut offering = core();
    offering.categories = vec!["plumbing".to_string()];
    offering.attributes = vec![text("fabric", "silk")];
    assert!(attributes::check_types(&offering, taxonomy).is_ok());

    offering.attributes = vec![value("fabric", AttributeScalar::Number(4))];
    let err = attributes::check_types(&offering, taxonomy).expect_err("refused");
    assert_eq!(err.code(), Some("attribute-value"));
    assert_eq!(err.data_attribute(), Some("fabric"));
}

#[test]
fn check_types_reads_variants_and_wants() {
    let taxonomy = taxonomy::base().expect("base taxonomy");
    let mut offering = core();
    offering.variants = vec![Variant {
        variant_id: "m".to_string(),
        label: LocalText::plain(LangTag::parse("en").unwrap(), "Size M".to_string()),
        attributes: vec![value("seats", AttributeScalar::Text("4".to_string()))],
        amount_minor: 1_200,
        sku: None,
    }];
    let err = attributes::check_types(&offering, taxonomy).expect_err("a variant value");
    assert_eq!(err.code(), Some("attribute-value"));
    assert_eq!(err.data_attribute(), Some("seats"));

    let mut want = want_payload();
    want.want.as_mut().expect("want").required_attributes =
        vec![value("fabric", AttributeScalar::Number(4))];
    let err = attributes::check_types(&want, taxonomy).expect_err("a want value");
    assert_eq!(err.data_attribute(), Some("fabric"));
}
