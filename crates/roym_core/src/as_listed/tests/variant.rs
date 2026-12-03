//! Agree as listed to one variant of an offering.

use super::*;
use crate::{
    deal::TextTranslation,
    intent::{
        AttributeScalar, AttributeValue, Variant, attributes::MAX_VARIANT_ATTRIBUTES,
        variants::MAX_VARIANT_LABEL_LEN,
    },
};

fn label(text: &str, hi: &str) -> LocalText {
    LocalText {
        lang: lang("en"),
        text: text.to_string(),
        translations: vec![TextTranslation { lang: lang("hi"), text: hi.to_string() }],
    }
}

fn variant(id: &str, amount_minor: i64, text: &str, hi: &str) -> Variant {
    Variant {
        variant_id: id.to_string(),
        label: label(text, hi),
        attributes: Vec::new(),
        amount_minor,
        sku: None,
    }
}

/// The base offering, with two variants whose price block names the lowest.
fn with_variants() -> IntentPayload {
    let mut offering = base();
    offering.price = Some(fixed_price("EUR", 1_200));
    offering.variants =
        vec![variant("m", 1_200, "Size M", "साइज़ M"), variant("l", 1_300, "Size L", "साइज़ L")];
    offering
}

fn choose(variant_id: &str) -> AsListed {
    AsListed { variant: Some(variant_id.to_string()), ..consent() }
}

fn build(offering: &IntentPayload, as_listed: &AsListed) -> Result<DealTerms, NotComplete> {
    terms_from_offering(offering, OWNER, as_listed, NOW)
}

#[test]
fn each_variant_refusal_has_its_reason() {
    let offering = with_variants();
    assert_eq!(build(&offering, &consent()).expect_err("missing").code(), "variant-required");
    assert_eq!(build(&offering, &choose("xl")).expect_err("unknown").code(), "variant-unknown");
    assert_eq!(
        build(&base(), &choose("m")).expect_err("not offered").code(),
        "variant-not-offered"
    );
}

#[test]
fn the_built_terms_take_the_variant_amount() {
    let terms = build(&with_variants(), &choose("l")).expect("terms");
    assert_eq!(terms.commitments[0].declared_value_minor, 1_300);
    assert_eq!(terms.commitments[1].declared_value_minor, 1_300);
    assert_eq!(terms.commitments[1].description.text, "EUR 13.00");
    assert_eq!(terms.commitments[1].description.lang, lang("en"));
}

#[test]
fn the_scope_joins_the_title_and_the_label_in_each_language() {
    let terms = build(&with_variants(), &choose("l")).expect("terms");
    assert_eq!(terms.scope.text, "Hedge trimming — Size L");
    assert_eq!(terms.scope.translations[0].text, "झाड़ी काटना — साइज़ L");
}

#[test]
fn an_offering_without_variants_builds_the_same_terms() {
    let offering = base();
    let terms = build(&offering, &consent()).expect("terms");
    assert_eq!(terms.commitments[0].declared_value_minor, 3_500);
    assert_eq!(terms.commitments[1].declared_value_minor, 3_500);
    assert_eq!(terms.scope.text, "Hedge trimming");
    assert_eq!(terms.scope.translations[0].text, "झाड़ी काटना");
}

#[test]
fn an_instant_offering_with_variants_is_allowed() {
    let offering = with_variants();
    assert_eq!(offering.acceptance, Acceptance::Instant);
    assert!(offering.not_limited);
    build(&offering, &choose("m")).expect("an instant offering with variants agrees as listed");
}

#[test]
fn the_largest_variant_terms_pass_the_size_check() {
    let codes = ["en", "hi", "ta", "bn", "gu"];
    let text = |body: &str| LocalText {
        lang: lang(codes[0]),
        text: body.to_string(),
        translations: codes[1..]
            .iter()
            .map(|code| TextTranslation { lang: lang(code), text: body.to_string() })
            .collect(),
    };

    let mut offering = base();
    offering.title = "t".repeat(160);
    offering.summary = "s".repeat(2_048);
    offering.translations = codes[1..]
        .iter()
        .map(|code| IntentTranslation {
            lang: lang(code),
            title: "x".repeat(160),
            summary: "y".repeat(2_048),
            includes: None,
            excludes: None,
            prerequisites: None,
        })
        .collect();
    offering.price = Some(fixed_price("EUR", 1_000));
    offering.deal_terms = Some(OfferingDealTerms {
        cancellation_terms: text("c"),
        refund_terms: text("r"),
        dispute_path: text("d"),
        quote_valid_secs: 3_600,
        payment_timing: None,
    });
    let label_text = "l".repeat(MAX_VARIANT_LABEL_LEN);
    let largest = Variant {
        variant_id: "big".to_string(),
        label: text(&label_text),
        attributes: (0..MAX_VARIANT_ATTRIBUTES)
            .map(|i| AttributeValue {
                code: format!("a{i}"),
                value: AttributeScalar::Text("v".to_string()),
            })
            .collect(),
        amount_minor: 1_000,
        sku: None,
    };
    offering.variants = vec![largest];
    build(&offering, &choose("big")).expect("the largest variant terms fit");
}
