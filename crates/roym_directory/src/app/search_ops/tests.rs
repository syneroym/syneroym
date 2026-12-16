use serde_json::Value;
use syneroym_roym_core::{
    area::{Area, MAX_NAMED_LABEL_LEN},
    deal::{ExtensionRef, LocalText},
    image::{ImageRef, MediaType},
    intent::{
        AcceptEntry, Acceptance, AddressDisclosure, AttributeValue, DEFAULT_INSTANT_CAP,
        IntentKind, IntentPayload, IntentStatus, IntentTranslation, LocationTerms, MAX_CATEGORIES,
        MAX_CATEGORY_LEN, MAX_SUMMARY_LEN, MAX_TITLE_LEN, PaymentModel, Price, ServiceLocation,
        Variant,
        attributes::{
            AttributeScalar, MAX_ATTRIBUTE_VALUE_LEN, MAX_ATTRIBUTES, MAX_VARIANT_ATTRIBUTES,
        },
        derive_intent_id,
        variants::MAX_VARIANTS,
    },
    lang::{LangTag, MAX_TRANSLATIONS},
    storefront::MAX_SHOP_NAME_LEN,
};

use super::{build_index_rows, index_text};

fn sample_payload() -> IntentPayload {
    IntentPayload {
        intent_id: derive_intent_id("did:key:zIssuer", IntentKind::Offer, "pipe-fix").unwrap(),
        kind: IntentKind::Offer,
        slug: "pipe-fix".to_string(),
        title: "नल वाला".to_string(),
        summary: "काम अच्छा".to_string(),
        lang: LangTag::parse("hi").unwrap(),
        translations: vec![IntentTranslation {
            lang: LangTag::parse("en").unwrap(),
            title: "Tap fixer".to_string(),
            summary: "Good work".to_string(),
            includes: None,
            excludes: None,
            prerequisites: None,
        }],
        categories: vec!["plumbing".to_string(), "repair".to_string()],
        conversation_address: "did:key:zListingOwnerConv".to_string(),
        shop_address: None,
        status: IntentStatus::Active,
        extension: None,
        booking: None,
        price: Some(Price {
            currency: "INR".to_string(),
            model: PaymentModel::PerHour,
            amount_minor: Some(50000),
            tax_included: true,
            fees_minor: None,
        }),
        accepts: vec![AcceptEntry::Currency {
            methods: vec!["cash".to_string()],
            payee: "A. Plumber".to_string(),
        }],
        product: None,
        service: None,
        location: None,
        relationship: None,
        service_record: None,
        acceptance: Acceptance::default(),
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

#[test]
fn index_text_joins_title_summary_categories_translations() {
    let payload = sample_payload();
    let text = index_text(&payload, None);
    assert_eq!(text, "नल वाला काम अच्छा plumbing repair Tap fixer Good work");
}

#[test]
fn an_extension_and_its_index_column_are_written() {
    let mut scheduled = sample_payload();
    scheduled.extension = Some(ExtensionRef { id: "scheduling".to_string(), version: 1 });
    let rows = build_index_rows(&scheduled, "rec_1", "did:key:zIssuer", 10, 10, None, (0, 0));
    assert_eq!(serde_json::to_value(&rows[0]).unwrap()["extension"], "scheduling");

    let plain =
        build_index_rows(&sample_payload(), "rec_2", "did:key:zIssuer", 10, 10, None, (0, 0));
    assert!(serde_json::to_value(&plain[0]).unwrap().get("extension").is_none());
}

#[test]
fn browse_index_row_serializes_its_columns() {
    let mut payload = sample_payload();
    payload.categories = vec!["kurta".to_string()];
    payload.attributes = vec![AttributeValue {
        code: "fabric".to_string(),
        value: AttributeScalar::Text("cotton".into()),
    }];
    let rows = build_index_rows(&payload, "rec_1", "did:key:zIssuer", 10, 20, None, (5, 50));
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].columns.categories, "|kurta|");
    assert_eq!(rows[0].columns.attr_tokens, "|fabric=cotton|");
    assert_eq!(rows[0].columns.price_currency.as_deref(), Some("INR"));
    assert_eq!(rows[0].browse.categories, vec!["kurta"]);

    let json_bytes = serde_json::to_vec(&rows[0]).unwrap();
    let value: Value = serde_json::from_slice(&json_bytes).unwrap();
    assert_eq!(value["categories"], "|kurta|");
    assert_eq!(value["intent_id"], payload.intent_id);
}

#[test]
fn measure_largest_index_row() {
    let mut payload = sample_payload();
    payload.title = "t".repeat(MAX_TITLE_LEN);
    payload.summary = "x".repeat(MAX_SUMMARY_LEN);
    payload.translations = ["en", "ta", "bn", "mr"]
        .into_iter()
        .take(MAX_TRANSLATIONS)
        .map(|tag| IntentTranslation {
            lang: LangTag::parse(tag).unwrap(),
            title: "t".repeat(MAX_TITLE_LEN),
            summary: "x".repeat(MAX_SUMMARY_LEN),
            includes: None,
            excludes: None,
            prerequisites: None,
        })
        .collect();
    payload.categories = (0..MAX_CATEGORIES)
        .map(|i| format!("{i:02}-{}", "c".repeat(MAX_CATEGORY_LEN - 3)))
        .collect();
    payload.location = Some(LocationTerms {
        where_: ServiceLocation::AtGiver,
        service_area: (0..8)
            .map(|i| Area::Named {
                label: format!("l{i}-{}", "a".repeat(MAX_NAMED_LABEL_LEN - 3)),
                code: None,
            })
            .collect(),
        address_disclosure: AddressDisclosure::OnAgreement,
    });
    payload.images = vec![ImageRef {
        hash: "a".repeat(64),
        media_type: MediaType::Jpeg,
        width: 100,
        height: 100,
        bytes: 1_000,
        thumb_hash: "b".repeat(64),
        alt: String::new(),
        lang: None,
    }];
    payload.attributes = (0..MAX_ATTRIBUTES)
        .map(|i| AttributeValue {
            code: format!("attr-{i:02}"),
            value: AttributeScalar::Text("v".repeat(MAX_ATTRIBUTE_VALUE_LEN)),
        })
        .collect();
    payload.variants = (0..MAX_VARIANTS)
        .map(|v| Variant {
            variant_id: format!("v{v:02}"),
            label: LocalText {
                lang: LangTag::parse("en").unwrap(),
                text: format!("Variant {v:02}"),
                translations: Vec::new(),
            },
            attributes: (0..MAX_VARIANT_ATTRIBUTES)
                .map(|a| AttributeValue {
                    code: format!("a{a}"),
                    value: AttributeScalar::Text("y".repeat(MAX_ATTRIBUTE_VALUE_LEN)),
                })
                .collect(),
            amount_minor: 100_000 + v as i64,
            sku: None,
        })
        .collect();
    let shop_name = "s".repeat(MAX_SHOP_NAME_LEN);
    let rows = build_index_rows(
        &payload,
        "rec_large",
        "did:key:zIssuer",
        10,
        20,
        Some(&shop_name),
        (1, 999),
    );
    let len = serde_json::to_vec(&rows[0]).unwrap().len();
    eprintln!("largest BrowseIndexRow: {len} bytes (x 800 = {} bytes)", len * 800);
    assert!(len > 55_000 && len <= 65_536, "unexpected largest BrowseIndexRow size: {len} bytes");
}
