#![allow(clippy::cognitive_complexity)]

use serde_json::Value;
use syneroym_identity::{Identity, substrate};
use syneroym_signed_record::{Envelope, RecordDraft};

use super::*;
use crate::{deal::LocalText, lang::TranslationError, record, transaction::TimeWindow};

/// Signs with the issuer this payload's `intent_id` was actually
/// derived from -- the only shape `verify_envelope` accepts as
/// `verified: true`.
fn sign_offering_with_own_issuer(payload: &IntentPayload, now: u64) -> String {
    let issuer_key = Identity::generate().unwrap();
    let issuer = substrate::derive_did_key(&issuer_key.public_key());
    let mut p = payload.clone();
    p.intent_id = derive_intent_id(&issuer, p.kind, &p.slug).unwrap();
    let draft = RecordDraft {
        version: INTENT_VERSION,
        record_type: record::RECORD_INTENT.to_string(),
        subject: p.intent_id.clone(),
        payload: serde_json::to_value(&p).unwrap(),
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut env, bytes) = Envelope::unsigned(draft, issuer.clone(), None, now).unwrap();
    let sig = z32::encode(&issuer_key.sign(&bytes).to_bytes());
    env.attach_signature(sig).unwrap();
    env.to_json().unwrap()
}

#[test]
fn verify_envelope_accepts_a_correctly_signed_offering() {
    let p = core();
    let env = sign_offering_with_own_issuer(&p, 1000);
    let verdict = verify_envelope(&env, 1000);
    assert!(verdict.verified, "{:?}", verdict.reason);
    assert_eq!(verdict.status, Some(IntentStatus::Active));
    assert!(verdict.conversation_address.is_some());
    assert_eq!(verdict.revocation_status.as_deref(), Some("unknown"));
}

#[test]
fn verify_envelope_refuses_a_tampered_envelope() {
    let p = core();
    let mut env: serde_json::Value =
        serde_json::from_str(&sign_offering_with_own_issuer(&p, 1000)).unwrap();
    env["payload"]["title"] = serde_json::json!("Tampered");
    let verdict = verify_envelope(&env.to_string(), 1000);
    assert!(!verdict.verified);
    assert!(verdict.reason.is_some());
}

#[test]
fn verify_envelope_refuses_a_intent_id_not_derivable_from_the_issuer() {
    let key = Identity::generate().unwrap();
    let issuer = substrate::derive_did_key(&key.public_key());
    // `core()`'s intent_id is derived from a different issuer entirely.
    let p = core();
    let draft = syneroym_signed_record::RecordDraft {
        version: INTENT_VERSION,
        record_type: crate::record::RECORD_INTENT.to_string(),
        subject: p.intent_id.clone(),
        payload: serde_json::to_value(&p).unwrap(),
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut sealed, bytes) =
        syneroym_signed_record::Envelope::unsigned(draft, issuer, None, 1000).unwrap();
    let sig = z32::encode(&key.sign(&bytes).to_bytes());
    sealed.attach_signature(sig).unwrap();
    let env = sealed.to_json().unwrap();
    let verdict = verify_envelope(&env, 1000);
    assert!(!verdict.verified);
    assert_eq!(
        verdict.reason.as_deref(),
        Some("intent_id is not derivable from the signature's own issuer")
    );
}

fn core() -> IntentPayload {
    IntentPayload {
        intent_id: derive_intent_id("did:key:zIssuer", IntentKind::Offer, "hedge-trimming")
            .unwrap(),
        kind: IntentKind::Offer,
        slug: "hedge-trimming".to_string(),
        title: "Hedge trimming".to_string(),
        summary: "Neat hedges, fortnightly.".to_string(),
        lang: LangTag::parse("en").unwrap(),
        translations: vec![],
        categories: vec!["gardening".to_string(), "outdoor".to_string()],
        conversation_address: "did:key:zListingOwnerConv".to_string(),
        shop_address: None,
        inbox_address: None,
        status: IntentStatus::Active,
        extension: None,
        booking: None,
        price: Some(Price {
            currency: "EUR".to_string(),
            model: PaymentModel::PerHour,
            amount_minor: Some(3500),
            tax_included: true,
            fees_minor: None,
        }),
        accepts: vec![AcceptEntry::Currency {
            methods: vec!["cash".to_string()],
            payee: "A. Gardener".to_string(),
        }],
        product: None,
        service: None,
        location: None,
        relationship: None,
        acceptance: Acceptance::default(),
        not_limited: false,
        instant_cap: DEFAULT_INSTANT_CAP,
        deal_terms: None,
        images: Vec::new(),
        attributes: Vec::new(),
        variants: Vec::new(),
        links: Vec::new(),
        service_record: None,
        want: None,
    }
}

fn set_currency_methods(p: &mut IntentPayload, methods: Vec<String>) {
    match &mut p.accepts[0] {
        AcceptEntry::Currency { methods: slot, .. } => *slot = methods,
        _ => panic!("the fixture accepts currency"),
    }
}

#[test]
fn inbox_address_round_trips_in_a_signed_intent() {
    let mut p = core();
    p.inbox_address = Some("did:key:zInboxAddress".to_string());
    let env = sign_offering_with_own_issuer(&p, 1000);
    let verdict = verify_envelope(&env, 1000);
    assert!(verdict.verified, "{:?}", verdict.reason);
    assert_eq!(verdict.payload.unwrap().inbox_address.as_deref(), Some("did:key:zInboxAddress"));
}

#[test]
fn inbox_address_refuses_too_long_and_non_did_values() {
    let mut long = core();
    long.inbox_address = Some(format!("did:key:{}", "z".repeat(300)));
    assert!(matches!(long.validate(), Err(IntentError::InboxAddressTooLong)));

    let mut not_did = core();
    not_did.inbox_address = Some("https://example.org/inbox".to_string());
    assert!(matches!(not_did.validate(), Err(IntentError::InboxAddressNotDid(_))));
}

#[test]
fn an_old_envelope_without_inbox_address_verifies() {
    let p = core();
    let env = sign_offering_with_own_issuer(&p, 1000);
    let value: Value = serde_json::from_str(&env).unwrap();
    assert!(value["payload"].get("inbox_address").is_none());
    let verdict = verify_envelope(&env, 1000);
    assert!(verdict.verified, "{:?}", verdict.reason);
    assert_eq!(verdict.payload.unwrap().inbox_address, None);
}

#[test]
fn a_full_payload_validates_and_signs() {
    let mut p = core();
    p.extension = Some(ExtensionRef { id: "scheduling".to_string(), version: 1 });
    p.booking = Some(BookingTerms {
        lead_time_secs: 3600,
        cancellation_window_secs: 86_400,
        max_per_booking: 2,
    });
    p.product = Some(ProductDetail {
        unit: "hour".to_string(),
        pack_size: 1,
        condition: ProductCondition::New,
        sku: Some("HT-1".to_string()),
    });
    p.service = Some(ServiceDetail {
        duration_secs: 3600,
        includes: vec!["clippings removed".to_string()],
        excludes: vec![],
        prerequisites: vec![],
    });
    p.location = Some(LocationTerms {
        where_: ServiceLocation::AtReceiver,
        service_area: vec![Area::Circle {
            lat_e6: 48_856_600,
            lon_e6: 2_352_200,
            radius_m: 15_000,
        }],
        address_disclosure: AddressDisclosure::OnAgreement,
    });
    p.relationship = Some(RelationshipTerms { open_to: OpenTo::Anyone, member_of: None });
    p.service_record = Some(ServiceRecordTerms {
        issues_fulfilment_receipt: true,
        warranty_secs: 0,
        retention_secs: 31_536_000,
    });
    p.validate().unwrap();

    // The host would sign it: a `RecordDraft` over this payload passes
    // `RecordDraft::validate` (no non-integer number anywhere).
    let draft = syneroym_signed_record::RecordDraft {
        version: INTENT_VERSION,
        record_type: crate::record::RECORD_INTENT.to_string(),
        subject: p.intent_id.clone(),
        payload: serde_json::to_value(&p).unwrap(),
        expires_at_secs: None,
        supersedes: None,
    };
    draft.validate(0).unwrap();
}

#[test]
fn a_float_in_the_payload_is_refused_by_draft_validate() {
    let mut v = serde_json::to_value(core()).unwrap();
    v["price"]["amount_minor"] = serde_json::json!(35.5);
    let draft = syneroym_signed_record::RecordDraft {
        version: INTENT_VERSION,
        record_type: crate::record::RECORD_INTENT.to_string(),
        subject: "sub".to_string(),
        payload: v,
        expires_at_secs: None,
        supersedes: None,
    };
    assert!(draft.validate(0).is_err(), "a decimal price must be refused before signing");
}

#[test]
fn derive_intent_id_is_stable_and_issuer_separated() {
    let a = derive_intent_id("did:key:zA", IntentKind::Offer, "x").unwrap();
    assert_eq!(a, derive_intent_id("did:key:zA", IntentKind::Offer, "x").unwrap());
    assert_ne!(a, derive_intent_id("did:key:zB", IntentKind::Offer, "x").unwrap());
    assert_ne!(a, derive_intent_id("did:key:zA", IntentKind::Offer, "y").unwrap());
    assert!(a.starts_with("int_"));
}

#[test]
fn title_bounds() {
    let mut p = core();
    p.title = String::new();
    assert_eq!(p.validate(), Err(IntentError::TitleEmpty));
    p.title = "a".repeat(MAX_TITLE_LEN + 1);
    assert_eq!(p.validate(), Err(IntentError::TitleTooLong));
    p.title = "a".repeat(MAX_TITLE_LEN);
    assert!(p.validate().is_ok());
}

#[test]
fn summary_bound() {
    let mut p = core();
    p.summary = "a".repeat(MAX_SUMMARY_LEN + 1);
    assert_eq!(p.validate(), Err(IntentError::SummaryTooLong));
}

#[test]
fn slug_shape() {
    let mut p = core();
    p.slug = "Bad Slug".to_string();
    assert!(matches!(p.validate(), Err(IntentError::SlugShape(_))));
    p.slug = "a".repeat(MAX_SLUG_LEN + 1);
    assert!(matches!(p.validate(), Err(IntentError::SlugShape(_))));
    p.slug = String::new();
    assert!(matches!(p.validate(), Err(IntentError::SlugShape(_))));
}

#[test]
fn category_count_and_shape() {
    let mut p = core();
    p.categories = (0..MAX_CATEGORIES + 1).map(|i| format!("c{i}")).collect();
    assert_eq!(p.validate(), Err(IntentError::TooManyCategories));
    p.categories = vec!["Bad Cat".to_string()];
    assert!(matches!(p.validate(), Err(IntentError::CategoryShape(_))));
}

#[test]
fn conversation_address_and_intent_id_required() {
    let mut p = core();
    p.conversation_address = "  ".to_string();
    assert_eq!(p.validate(), Err(IntentError::ConversationAddressEmpty));
    let mut p = core();
    p.intent_id = String::new();
    assert_eq!(p.validate(), Err(IntentError::OfferingIdEmpty));
}

#[test]
fn a_long_conversation_address_is_refused() {
    let mut p = core();
    p.conversation_address = "a".repeat(MAX_CONVERSATION_ADDRESS_LEN);
    assert!(p.validate().is_ok(), "the limit itself is allowed");
    p.conversation_address = "a".repeat(MAX_CONVERSATION_ADDRESS_LEN + 1);
    assert_eq!(p.validate(), Err(IntentError::ConversationAddressTooLong));
}

#[test]
fn a_long_shop_address_is_refused() {
    let mut p = core();
    p.shop_address = Some("a".repeat(MAX_SHOP_ADDRESS_LEN));
    assert!(p.validate().is_ok(), "the limit itself is allowed");
    p.shop_address = Some("a".repeat(MAX_SHOP_ADDRESS_LEN + 1));
    assert_eq!(p.validate(), Err(IntentError::ShopAddressTooLong));
}

#[test]
fn currency_unknown() {
    let mut p = core();
    p.price.as_mut().unwrap().currency = "eur".to_string();
    assert!(matches!(p.validate(), Err(IntentError::CurrencyUnknown(_))));
    p.price.as_mut().unwrap().currency = "EURO".to_string();
    assert!(matches!(p.validate(), Err(IntentError::CurrencyUnknown(_))));
    p.price.as_mut().unwrap().currency = "XYZ".to_string();
    assert!(matches!(p.validate(), Err(IntentError::CurrencyUnknown(_))));
}

#[test]
fn price_required_when_the_offering_names_an_extension() {
    let mut p = core();
    p.price = None;
    p.accepts.clear();
    assert!(p.validate().is_ok(), "no extension: the plain enquiry flow needs no price block");
    p.booking =
        Some(BookingTerms { lead_time_secs: 0, cancellation_window_secs: 0, max_per_booking: 1 });
    assert!(p.validate().is_ok(), "booking terms with no extension need no price block");
    p.extension = Some(ExtensionRef { id: "one-shot".to_string(), version: 1 });
    assert_eq!(p.validate(), Err(IntentError::PriceRequired));
}

#[test]
fn the_extension_refusals_have_codes() {
    assert_eq!(IntentError::PriceRequired.code(), Some("price-required"));
    assert_eq!(IntentError::ExtensionShape("x".to_string()).code(), Some("extension-shape"));
    assert_eq!(IntentError::BookingRequired.code(), Some("booking-required"));
    assert_eq!(IntentError::TitleEmpty.code(), None);
}

#[test]
fn the_extension_has_a_shape() {
    let mut p = core();
    for id in ["", "Scheduling", "has space", "a_b", &"a".repeat(33)] {
        p.extension = Some(ExtensionRef { id: id.to_string(), version: 1 });
        assert!(matches!(p.validate(), Err(IntentError::ExtensionShape(_))), "id {id:?}");
    }
    p.extension = Some(ExtensionRef { id: "one-shot".to_string(), version: 0 });
    assert!(matches!(p.validate(), Err(IntentError::ExtensionShape(_))));
    // A shape that no registry knows is still a valid offering: a stranger's
    // exchange checks shape only.
    p.extension = Some(ExtensionRef { id: "future".to_string(), version: 7 });
    assert!(p.validate().is_ok());
}

#[test]
fn scheduling_needs_booking_terms_and_the_other_choices_do_not() {
    let mut p = core();
    p.extension = Some(ExtensionRef { id: "scheduling".to_string(), version: 1 });
    assert_eq!(p.validate(), Err(IntentError::BookingRequired));
    p.booking = Some(BookingTerms {
        lead_time_secs: 3600,
        cancellation_window_secs: 86_400,
        max_per_booking: 2,
    });
    assert!(p.validate().is_ok());

    p.booking = None;
    p.extension = Some(ExtensionRef { id: "one-shot".to_string(), version: 1 });
    assert!(p.validate().is_ok(), "one-shot needs no booking terms");
}

#[test]
fn the_extension_check_comes_before_the_price_check() {
    let mut p = core();
    p.price = None;
    p.accepts.clear();
    p.extension = Some(ExtensionRef { id: "scheduling".to_string(), version: 1 });
    assert_eq!(p.validate(), Err(IntentError::BookingRequired));
}

#[test]
fn old_offering_with_booking_mode_has_no_extension() {
    let old = serde_json::json!({
        "intent_id": derive_intent_id("did:key:zIssuer", IntentKind::Offer, "hedge-trimming").unwrap(),
        "kind": "offer",
        "slug": "hedge-trimming",
        "title": "Hedge trimming",
        "summary": "Neat hedges.",
        "lang": "en",
        "conversation_address": "did:key:zListingOwnerConv",
        "status": "active",
        "booking": {
            "mode": "slots",
            "lead_time_secs": 3600,
            "cancellation_window_secs": 86400,
            "max_per_booking": 2
        },
        "price": {
            "currency": "EUR", "model": "per-hour", "amount_minor": 3500,
            "tax_included": true
        },
        "accepts": [{ "kind": "currency", "payee": "A. Gardener" }]
    });
    let p: IntentPayload = serde_json::from_value(old).unwrap();
    assert_eq!(p.extension, None, "the old key is ignored");
    assert!(p.booking.is_some());
    assert!(p.validate().is_ok());
}

#[test]
fn amount_minor_rules_by_model() {
    let mut p = core();
    p.price.as_mut().unwrap().model = PaymentModel::Fixed;
    p.price.as_mut().unwrap().amount_minor = None;
    assert_eq!(p.validate(), Err(IntentError::AmountMinorRequired));
    p.price.as_mut().unwrap().model = PaymentModel::QuoteOnly;
    p.price.as_mut().unwrap().amount_minor = Some(1);
    assert_eq!(p.validate(), Err(IntentError::AmountMinorForbidden));
    p.price.as_mut().unwrap().amount_minor = None;
    assert!(p.validate().is_ok());
}

#[test]
fn service_area_bounds() {
    let mut p = core();
    p.location = Some(LocationTerms {
        where_: ServiceLocation::Remote,
        service_area: (0..MAX_AREAS + 1)
            .map(|_| Area::Named { label: "x".to_string(), code: None })
            .collect(),
        address_disclosure: AddressDisclosure::Public,
    });
    assert_eq!(p.validate(), Err(IntentError::TooManyAreas));
    p.location.as_mut().unwrap().service_area =
        vec![Area::Circle { lat_e6: 0, lon_e6: 0, radius_m: area::MAX_RADIUS_M + 1 }];
    assert!(matches!(p.validate(), Err(IntentError::Area(_))));
}

#[test]
fn relationship_member_of_rules() {
    let mut p = core();
    p.relationship = Some(RelationshipTerms { open_to: OpenTo::Members, member_of: None });
    assert_eq!(p.validate(), Err(IntentError::MemberOfRequired));
    p.relationship =
        Some(RelationshipTerms { open_to: OpenTo::Members, member_of: Some("nope".to_string()) });
    assert!(matches!(p.validate(), Err(IntentError::MemberOfNotDid(_))));
    p.relationship = Some(RelationshipTerms {
        open_to: OpenTo::Members,
        member_of: Some("did:key:zGroup".to_string()),
    });
    assert!(p.validate().is_ok());
}

#[test]
fn slug_from_title_shapes() {
    assert_eq!(slug_from_title("Hedge Trimming!!"), Some("hedge-trimming".to_string()));
    assert_eq!(slug_from_title("  --  "), None);
    assert_eq!(slug_from_title(""), None);
    assert_eq!(slug_from_title("A").as_deref(), Some("a"));
    assert!(slug_from_title(&"x ".repeat(100)).unwrap().len() <= MAX_SLUG_LEN);
}

#[test]
fn absent_blocks_contribute_no_bytes() {
    // A payload with three blocks and one where four are explicitly
    // null must serialize identically to one with just the three.
    let mut with_nulls = serde_json::to_value(core()).unwrap();
    with_nulls["product"] = serde_json::Value::Null;
    with_nulls["service"] = serde_json::Value::Null;
    let reparsed: IntentPayload = serde_json::from_value(with_nulls).unwrap();
    assert_eq!(serde_json::to_value(&reparsed).unwrap(), serde_json::to_value(core()).unwrap());
}

#[test]
fn unit_code_rules() {
    let mut p = core();
    p.product = Some(ProductDetail {
        unit: String::new(),
        pack_size: 1,
        condition: ProductCondition::New,
        sku: None,
    });
    let too_long_unit = "u".repeat(MAX_UNIT_LEN + 1);
    for bad in ["", "Kilogram", "k g", too_long_unit.as_str()] {
        p.product.as_mut().unwrap().unit = bad.to_string();
        assert_eq!(p.validate(), Err(IntentError::UnitShape(bad.to_string())));
    }
    for good in ["kg", "x9", "bundle-of-5"] {
        p.product.as_mut().unwrap().unit = good.to_string();
        assert!(p.validate().is_ok());
    }
}

#[test]
fn payment_method_code_rules() {
    let mut p = core();
    let too_long_method = "m".repeat(MAX_PAYMENT_METHOD_LEN + 1);
    for bad in ["", "Cash", "c a", too_long_method.as_str()] {
        set_currency_methods(&mut p, vec![bad.to_string()]);
        assert_eq!(p.validate(), Err(IntentError::PaymentMethodShape(bad.to_string())));
    }
    for good in ["cash", "x9"] {
        set_currency_methods(&mut p, vec![good.to_string()]);
        assert!(p.validate().is_ok());
    }
}

#[test]
fn derive_slot_id_is_stable_and_scoped() {
    let s1 = derive_slot_id("int_abc", 1000, 2000).unwrap();
    assert_eq!(s1, derive_slot_id("int_abc", 1000, 2000).unwrap());
    assert!(s1.starts_with("slot_"));
    let s2 = derive_slot_id("int_abc", 1000, 3000).unwrap();
    assert_ne!(s1, s2);
    let s3 = derive_slot_id("int_other", 1000, 2000).unwrap();
    assert_ne!(s1, s3);
}

#[test]
fn the_wire_values_of_locations_and_audiences_are_pinned() {
    for (location, wire) in [
        (ServiceLocation::AtGiver, "at-giver"),
        (ServiceLocation::AtReceiver, "at-receiver"),
        (ServiceLocation::Remote, "remote"),
    ] {
        assert_eq!(serde_json::to_value(location).unwrap(), wire);
    }
    for (open_to, wire) in [
        (OpenTo::Anyone, "anyone"),
        (OpenTo::Members, "members"),
        (OpenTo::Referral, "referral"),
        (OpenTo::PastCounterparties, "past-counterparties"),
    ] {
        assert_eq!(serde_json::to_value(open_to).unwrap(), wire);
    }
}

fn sign_raw_payload(payload: serde_json::Value, slug: &str, now: u64) -> String {
    let issuer_key = Identity::generate().unwrap();
    let issuer = substrate::derive_did_key(&issuer_key.public_key());
    let kind = serde_json::from_value(payload.get("kind").cloned().unwrap_or_default())
        .unwrap_or(IntentKind::Offer);
    let intent_id = derive_intent_id(&issuer, kind, slug).unwrap();
    let mut p = payload;
    p["intent_id"] = serde_json::json!(intent_id);
    let draft = RecordDraft {
        version: INTENT_VERSION,
        record_type: record::RECORD_INTENT.to_string(),
        subject: intent_id,
        payload: p,
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut env, bytes) = Envelope::unsigned(draft, issuer, None, now).unwrap();
    let sig = z32::encode(&issuer_key.sign(&bytes).to_bytes());
    env.attach_signature(sig).unwrap();
    env.to_json().unwrap()
}

#[test]
fn payload_deserialization_requires_canonical_lang() {
    let p = core();
    let base_val = serde_json::to_value(&p).unwrap();

    // Missing lang
    let mut missing_lang = base_val.clone();
    missing_lang.as_object_mut().unwrap().remove("lang");
    let env_missing = sign_raw_payload(missing_lang, &p.slug, 1000);
    let v_missing = verify_envelope(&env_missing, 1000);
    assert!(!v_missing.verified);
    assert!(
        v_missing.reason.as_deref().unwrap_or("").contains("payload: missing field `lang`"),
        "expected missing field lang refusal: {:?}",
        v_missing.reason
    );

    // Malformed lang: hi_IN
    let mut malformed = base_val.clone();
    malformed["lang"] = serde_json::json!("hi_IN");
    let env_malformed = sign_raw_payload(malformed, &p.slug, 1000);
    let v_malformed = verify_envelope(&env_malformed, 1000);
    assert!(!v_malformed.verified);

    // Non-canonical lang: HI
    let mut non_canonical = base_val.clone();
    non_canonical["lang"] = serde_json::json!("HI");
    let env_non_canonical = sign_raw_payload(non_canonical, &p.slug, 1000);
    let v_non_canonical = verify_envelope(&env_non_canonical, 1000);
    assert!(!v_non_canonical.verified);
    assert!(
        v_non_canonical
            .reason
            .as_deref()
            .unwrap_or("")
            .contains("is not in canonical form; send 'hi'"),
        "expected non-canonical refusal: {:?}",
        v_non_canonical.reason
    );
}

#[test]
fn offering_translation_rules() {
    let mut p = core();
    p.lang = LangTag::parse("hi").unwrap();
    let tr = |code: &str, title: &str| IntentTranslation {
        lang: LangTag::parse(code).unwrap(),
        title: title.to_string(),
        summary: String::new(),
        includes: None,
        excludes: None,
        prerequisites: None,
    };

    // 5 translations exceeds MAX_TRANSLATIONS (4)
    let tags = ["ta", "bn", "gu", "kn", "ml"];
    p.translations = tags.into_iter().map(|t| tr(t, &format!("Title {t}"))).collect();
    assert_eq!(p.validate(), Err(IntentError::Translation(TranslationError::TooMany)));

    // 4 translations pass
    p.translations.pop();
    assert!(p.validate().is_ok());

    // One with record's own tag
    p.translations = vec![tr("hi", "Same as record")];
    assert_eq!(
        p.validate(),
        Err(IntentError::Translation(TranslationError::SameAsRecord("hi".to_string())))
    );

    // Two translations with the same tag
    p.translations = vec![tr("en", "English 1"), tr("en", "English 2")];
    assert_eq!(
        p.validate(),
        Err(IntentError::Translation(TranslationError::Duplicate("en".to_string())))
    );

    // Empty title
    p.translations = vec![tr("en", "   ")];
    assert_eq!(
        p.validate(),
        Err(IntentError::Translation(TranslationError::Empty {
            lang: "en".to_string(),
            field: "title",
        }))
    );

    // 161-byte title (exceeds MAX_TITLE_LEN = 160)
    p.translations = vec![tr("en", &"a".repeat(161))];
    assert_eq!(
        p.validate(),
        Err(IntentError::Translation(TranslationError::TooLong {
            lang: "en".to_string(),
            field: "title",
            max: MAX_TITLE_LEN,
        }))
    );

    // Empty summary passes
    p.translations = vec![tr("en", "Valid Title")];
    assert!(p.validate().is_ok());
}

/// A valid want, for a child test module to bend one rule at a time.
fn want_terms() -> WantTerms {
    WantTerms {
        description: LocalText::plain(
            LangTag::parse("en").unwrap(),
            "Need a bag of rice".to_string(),
        ),
        required_attributes: Vec::new(),
        area: Area::Named { label: "Near the market".to_string(), code: None },
        window: TimeWindow { earliest_secs: 1_000, latest_secs: 2_000 },
        closes_at_secs: 10_000,
        gives: vec![GiveEntry::Currency { methods: vec!["cash".to_string()] }],
        budget: Some(Budget { currency: "INR".to_string(), max_minor: 50_000 }),
    }
}

fn want_payload() -> IntentPayload {
    IntentPayload {
        intent_id: derive_intent_id("did:key:zIssuer", IntentKind::Want, "rice").unwrap(),
        kind: IntentKind::Want,
        slug: "rice".to_string(),
        title: "Rice".to_string(),
        summary: String::new(),
        lang: LangTag::parse("en").unwrap(),
        translations: Vec::new(),
        categories: vec!["grain".to_string()],
        conversation_address: "did:key:zWanterConv".to_string(),
        shop_address: None,
        inbox_address: None,
        status: IntentStatus::Active,
        extension: None,
        booking: None,
        price: None,
        accepts: Vec::new(),
        product: None,
        service: None,
        location: None,
        relationship: None,
        acceptance: Acceptance::default(),
        not_limited: false,
        instant_cap: DEFAULT_INSTANT_CAP,
        deal_terms: None,
        images: Vec::new(),
        attributes: Vec::new(),
        variants: Vec::new(),
        links: Vec::new(),
        service_record: None,
        want: Some(want_terms()),
    }
}

mod attributes;
mod images;
mod kind;
mod links;
mod price;
mod size;
mod translation;
mod variants;
mod want;
