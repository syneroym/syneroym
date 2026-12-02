//! The kind is part of the record's identity and its field rules.

use serde_json::json;
use syneroym_identity::{Identity, substrate};
use syneroym_signed_record::{Envelope, RecordDraft};

use super::*;
use crate::{
    area::Area,
    deal::{ExtensionRef, LocalText},
    intent::{
        Acceptance, AddressDisclosure, AttributeScalar, AttributeValue, BookingTerms, IntentError,
        IntentKind, LocationTerms, OfferingDealTerms, OpenTo, Price, ProductCondition,
        ProductDetail, RelationshipTerms, ServiceDetail, ServiceLocation, ServiceRecordTerms,
        Variant,
    },
    record,
    transaction::TimeWindow,
};

fn refused_field(payload: &IntentPayload) -> &'static str {
    match payload.validate() {
        Err(IntentError::FieldNotForKind(field)) => field,
        other => panic!("expected a field refusal, got {other:?}"),
    }
}

#[test]
fn an_offering_and_a_want_with_one_slug_have_two_ids() {
    let offering = derive_intent_id("did:key:zA", IntentKind::Offer, "rice").expect("id");
    let want = derive_intent_id("did:key:zA", IntentKind::Want, "rice").expect("id");
    assert_ne!(offering, want);
    assert!(offering.starts_with("int_"));
}

#[test]
fn a_want_block_on_an_offering_is_refused() {
    let mut offering = core();
    offering.want = Some(want_terms());
    assert_eq!(refused_field(&offering), "want");
}

#[test]
fn each_field_a_want_cannot_hold_is_refused_by_name() {
    let mut shop_address = want_payload();
    shop_address.shop_address = Some("did:key:zShop".to_string());

    let mut price = want_payload();
    price.price = Some(Price {
        currency: "INR".to_string(),
        model: PaymentModel::Fixed,
        amount_minor: Some(100),
        tax_included: true,
        fees_minor: None,
    });

    let mut accepts = want_payload();
    accepts.accepts = vec![AcceptEntry::Eep];

    let mut extension = want_payload();
    extension.extension = Some(ExtensionRef { id: "one-shot".to_string(), version: 1 });

    let mut booking = want_payload();
    booking.booking =
        Some(BookingTerms { lead_time_secs: 0, cancellation_window_secs: 0, max_per_booking: 1 });

    let mut product = want_payload();
    product.product = Some(ProductDetail {
        unit: "kg".to_string(),
        pack_size: 1,
        condition: ProductCondition::New,
        sku: None,
    });

    let mut service = want_payload();
    service.service = Some(ServiceDetail {
        duration_secs: 60,
        includes: Vec::new(),
        excludes: Vec::new(),
        prerequisites: Vec::new(),
    });

    let mut location = want_payload();
    location.location = Some(LocationTerms {
        where_: ServiceLocation::Remote,
        service_area: Vec::new(),
        address_disclosure: AddressDisclosure::Public,
    });

    let mut relationship = want_payload();
    relationship.relationship =
        Some(RelationshipTerms { open_to: OpenTo::Anyone, member_of: None });

    let mut service_record = want_payload();
    service_record.service_record = Some(ServiceRecordTerms {
        issues_fulfilment_receipt: false,
        warranty_secs: 0,
        retention_secs: 0,
    });

    let mut acceptance = want_payload();
    acceptance.acceptance = Acceptance::Instant;

    let mut not_limited = want_payload();
    not_limited.not_limited = true;

    let mut instant_cap = want_payload();
    instant_cap.instant_cap = DEFAULT_INSTANT_CAP + 1;

    let mut deal_terms = want_payload();
    deal_terms.deal_terms = Some(OfferingDealTerms {
        cancellation_terms: LocalText::plain(
            LangTag::parse("en").unwrap(),
            "No refund".to_string(),
        ),
        refund_terms: LocalText::plain(LangTag::parse("en").unwrap(), "No refund".to_string()),
        dispute_path: LocalText::plain(LangTag::parse("en").unwrap(), "Write".to_string()),
        quote_valid_secs: 3_600,
        payment_timing: None,
    });

    for (name, payload) in [
        ("shop_address", shop_address),
        ("price", price),
        ("accepts", accepts),
        ("extension", extension),
        ("booking", booking),
        ("product", product),
        ("service", service),
        ("location", location),
        ("relationship", relationship),
        ("service_record", service_record),
        ("acceptance", acceptance),
        ("not_limited", not_limited),
        ("instant_cap", instant_cap),
        ("deal_terms", deal_terms),
    ] {
        let error = payload.validate().expect_err("refused");
        assert_eq!(error.code(), Some("field-not-for-kind"), "{name}");
        assert_eq!(error.field(), Some(name), "{name}");
    }
}

#[test]
fn as_listed_fields_on_a_want_are_refused() {
    // Default values are absent on the wire, so they pass.
    assert!(want_payload().validate().is_ok());

    for (name, payload) in [
        ("acceptance", {
            let mut p = want_payload();
            p.acceptance = Acceptance::Instant;
            p
        }),
        ("not_limited", {
            let mut p = want_payload();
            p.not_limited = true;
            p
        }),
        ("instant_cap", {
            let mut p = want_payload();
            p.instant_cap = 7;
            p
        }),
    ] {
        assert_eq!(refused_field(&payload), name);
    }
}

#[test]
fn a_want_may_not_hold_offering_attributes_or_variants() {
    let mut attributes = want_payload();
    attributes.attributes = vec![AttributeValue {
        code: "fabric".to_string(),
        value: AttributeScalar::Text("cotton".to_string()),
    }];
    assert_eq!(refused_field(&attributes), "attributes");

    let mut variants = want_payload();
    variants.variants = vec![Variant {
        variant_id: "m".to_string(),
        label: LocalText::plain(LangTag::parse("en").unwrap(), "Size M".to_string()),
        attributes: Vec::new(),
        amount_minor: 1_200,
        sku: None,
    }];
    assert_eq!(refused_field(&variants), "variants");
}

#[test]
fn a_version_cannot_change_the_kind() {
    // A want whose id was derived as an offering fails the id check, because
    // the kind is part of the digest.
    let offering = core();
    let mut payload = want_payload();
    payload.intent_id = offering.intent_id.clone();
    payload.slug = offering.slug.clone();
    payload.want.as_mut().expect("want").closes_at_secs = 2_000;

    let key = Identity::generate().unwrap();
    let issuer = substrate::derive_did_key(&key.public_key());
    let draft = RecordDraft {
        version: INTENT_VERSION,
        record_type: record::RECORD_INTENT.to_string(),
        subject: payload.intent_id.clone(),
        payload: serde_json::to_value(&payload).expect("json"),
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut envelope, bytes) = Envelope::unsigned(draft, issuer, None, 1_000).expect("unsigned");
    let signature = z32::encode(&key.sign(&bytes).to_bytes());
    envelope.attach_signature(signature).expect("signature");
    let verdict = verify_envelope(&envelope.to_json().expect("json"), 1_000);
    assert!(!verdict.verified);
}

#[test]
fn a_full_want_validates() {
    let want = want_payload();
    want.validate().expect("a full want is valid");
    let json = serde_json::to_value(&want).expect("json");
    assert_eq!(json["kind"], json!("want"));
    assert!(json.get("price").is_none());
    assert!(json.get("accepts").is_none());
}

#[test]
fn a_want_has_no_address_field() {
    let json = serde_json::to_value(want_payload()).expect("json");
    let object = json.as_object().expect("an object");
    assert!(!object.contains_key("address"));
    assert!(!object.contains_key("location"));
    assert!(!object.contains_key("shop_address"));
}

#[test]
fn a_want_area_must_be_an_area() {
    // The area is a plain `Area`, so a want with a named area is valid.
    let mut want = want_payload();
    want.want.as_mut().expect("want").area =
        Area::Named { label: "Market".to_string(), code: None };
    assert!(want.validate().is_ok());
    want.want.as_mut().expect("want").window =
        TimeWindow { earliest_secs: 1_000, latest_secs: 2_000 };
    assert!(want.validate().is_ok());
}
