//! Tests for the pure agree-as-listed core.

use super::*;
use crate::{
    deal::{CommitmentKind, ExtensionRef, LocalText, ResourceKind, TextTranslation, commitment_id},
    disclosure::{MAX_DETAILS_DISCLOSURE_BYTES, MAX_RECORD_DISCLOSURE_BYTES},
    extension::{self, SCHEDULING_EXTENSION, SCHEDULING_SLOT_SCHEMA},
    intent::{
        self, AcceptEntry, Acceptance, AddressDisclosure, DEFAULT_INSTANT_CAP, IntentKind,
        IntentPayload, IntentStatus, IntentTranslation, LocationTerms, OfferingDealTerms, OpenTo,
        PaymentModel, PaymentTiming, Price, RelationshipTerms, ServiceLocation,
    },
    lang::LangTag,
    money,
    transaction::{DealRole, QuoteLocation, TimeWindow},
};

const OWNER: &str = "did:key:zAsListedOwner";
const NOW: u64 = 1_700_000_000;

fn lang(code: &str) -> LangTag {
    LangTag::parse(code).expect("valid tag")
}

fn fixed_price(currency: &str, amount_minor: i64) -> Price {
    Price {
        currency: currency.to_string(),
        model: PaymentModel::Fixed,
        amount_minor: Some(amount_minor),
        tax_included: true,
        fees_minor: Some(100),
    }
}

fn currency_entry() -> AcceptEntry {
    AcceptEntry::Currency { methods: vec!["cash".to_string()], payee: "A. Gardener".to_string() }
}

fn currency_payee(offering: &mut IntentPayload) -> &mut String {
    match &mut offering.accepts[0] {
        AcceptEntry::Currency { payee, .. } => payee,
        _ => panic!("the fixture accepts currency"),
    }
}

/// A text in the offering's own language with a translation for each of its
/// translations, as `DealTerms::validate` and the offering's own check require.
fn translated(body: &str) -> LocalText {
    LocalText {
        lang: lang("en"),
        text: body.to_string(),
        translations: vec![TextTranslation { lang: lang("hi"), text: body.to_string() }],
    }
}

fn deal_terms() -> OfferingDealTerms {
    OfferingDealTerms {
        cancellation_terms: translated("Free until 24 hours before"),
        refund_terms: translated("Full refund"),
        dispute_path: translated("Write to us first"),
        quote_valid_secs: 3_600,
        payment_timing: None,
    }
}

fn base() -> IntentPayload {
    IntentPayload {
        intent_id: intent::derive_intent_id(OWNER, IntentKind::Offer, "hedge-trimming")
            .expect("intent id"),
        kind: IntentKind::Offer,
        slug: "hedge-trimming".to_string(),
        title: "Hedge trimming".to_string(),
        summary: "Neat hedges, fortnightly.".to_string(),
        lang: lang("en"),
        translations: vec![IntentTranslation {
            lang: lang("hi"),
            title: "झाड़ी काटना".to_string(),
            summary: "साफ झाड़ियाँ".to_string(),
            includes: None,
            excludes: None,
            prerequisites: None,
        }],
        categories: vec!["gardening".to_string()],
        conversation_address: "did:key:zListingOwnerConv".to_string(),
        shop_address: None,
        inbox_address: None,
        status: IntentStatus::Active,
        extension: None,
        booking: None,
        price: Some(fixed_price("EUR", 3_500)),
        accepts: vec![currency_entry()],
        product: None,
        service: None,
        location: Some(LocationTerms {
            where_: ServiceLocation::AtGiver,
            service_area: Vec::new(),
            address_disclosure: AddressDisclosure::OnAgreement,
        }),
        relationship: Some(RelationshipTerms { open_to: OpenTo::Anyone, member_of: None }),
        acceptance: Acceptance::Instant,
        not_limited: true,
        instant_cap: DEFAULT_INSTANT_CAP,
        deal_terms: Some(deal_terms()),
        images: Vec::new(),
        attributes: Vec::new(),
        variants: Vec::new(),
        links: Vec::new(),
        service_record: None,
        want: None,
    }
}

fn consent() -> AsListed {
    AsListed {
        record_id: "rec_intent".to_string(),
        slot: None,
        variant: None,
        valid_until_secs: NOW + 3_600,
    }
}

fn built(offering: &IntentPayload) -> DealTerms {
    terms_from_offering(offering, OWNER, &consent(), NOW).expect("terms")
}

fn refusal(offering: &IntentPayload) -> &'static str {
    terms_from_offering(offering, OWNER, &consent(), NOW).expect_err("refused").code()
}

#[test]
fn each_mapping_row_builds_its_field() {
    let offering = base();
    let terms = built(&offering);

    assert_eq!(terms.currency, "EUR");
    assert_eq!(terms.intent_id.as_deref(), Some(offering.intent_id.as_str()));
    assert_eq!(terms.scope.lang, lang("en"));
    assert_eq!(terms.scope.text, "Hedge trimming");
    assert_eq!(terms.scope.translations[0].lang, lang("hi"));
    assert_eq!(terms.scope.translations[0].text, "झाड़ी काटना");
    assert_eq!(terms.cancellation_terms.text, "Free until 24 hours before");
    assert_eq!(terms.refund_terms.text, "Full refund");
    assert_eq!(terms.dispute_path.text, "Write to us first");
    assert_eq!(terms.quote_expires_at_secs, NOW + 3_600);
    assert!(terms.home_exchange.is_none());
    assert_eq!(terms.category.as_deref(), Some("agriculture"));

    let [owner, payer] = terms.commitments.as_slice() else {
        panic!("two commitments");
    };
    assert_eq!(owner.commitment_id, commitment_id(0));
    assert_eq!(owner.giver, DealRole::QuoteAuthor);
    assert_eq!(owner.resource_kind, ResourceKind::GoodsOrService);
    assert_eq!(owner.kind, CommitmentKind::Fulfilment);
    assert!(owner.extension.is_none());
    assert!(owner.after.is_empty());
    assert!(owner.details.is_none());
    assert!(owner.window.is_none());
    assert_eq!(owner.description.text, "Neat hedges, fortnightly.");
    assert_eq!(owner.description.translations[0].text, "साफ झाड़ियाँ");
    assert_eq!(owner.declared_value_minor, 3_500);
    assert_eq!(
        owner.location,
        Some(QuoteLocation { where_: ServiceLocation::AtGiver, area: None, address: None })
    );
    assert!(owner.payee.is_none());

    assert_eq!(payer.commitment_id, commitment_id(1));
    assert_eq!(payer.giver, DealRole::Counterparty);
    assert_eq!(payer.resource_kind, ResourceKind::Currency);
    assert_eq!(payer.kind, CommitmentKind::Currency);
    assert!(payer.extension.is_none());
    assert!(payer.after.is_empty());
    assert_eq!(payer.description.text, "EUR 35.00");
    assert_eq!(payer.description.translations[0].text, "EUR 35.00");
    assert_eq!(payer.declared_value_minor, 3_500);
    assert_eq!(payer.payee.as_deref(), Some("A. Gardener"));
    assert_eq!(payer.payment_methods, Some(vec!["cash".to_string()]));
    assert_eq!(payer.fees_minor, Some(100));
    assert!(payer.tax_minor.is_none());
}

#[test]
fn payment_timing_orders_the_commitments() {
    let mut before = base();
    before.deal_terms.as_mut().expect("terms").payment_timing = Some(PaymentTiming::BeforeWork);
    let terms = built(&before);
    assert_eq!(terms.commitments[0].after, vec![commitment_id(1)]);
    assert!(terms.commitments[1].after.is_empty());

    let mut after = base();
    after.deal_terms.as_mut().expect("terms").payment_timing = Some(PaymentTiming::AfterWork);
    let terms = built(&after);
    assert!(terms.commitments[0].after.is_empty());
    assert_eq!(terms.commitments[1].after, vec![commitment_id(0)]);
}

#[test]
fn a_slot_offering_fills_the_scheduling_details_and_window() {
    let mut offering = base();
    offering.extension = Some(ExtensionRef { id: SCHEDULING_EXTENSION.to_string(), version: 1 });
    offering.booking = Some(intent::BookingTerms {
        lead_time_secs: 3_600,
        cancellation_window_secs: 86_400,
        max_per_booking: 2,
    });
    let window = TimeWindow { earliest_secs: NOW + 86_400, latest_secs: NOW + 90_000 };
    let slot_id =
        intent::derive_slot_id(&offering.intent_id, window.earliest_secs, window.latest_secs)
            .expect("slot id");
    let mut as_listed = consent();
    as_listed.slot = Some(SlotChoice { slot_id: slot_id.clone(), window });

    let terms = terms_from_offering(&offering, OWNER, &as_listed, NOW).expect("terms");
    let owner = &terms.commitments[0];
    assert_eq!(owner.resource_kind, ResourceKind::ServiceInSlot);
    assert_eq!(owner.window, Some(window));
    let details = owner.details.as_ref().expect("details");
    assert_eq!(details.extension, SCHEDULING_EXTENSION);
    assert_eq!(details.schema, SCHEDULING_SLOT_SCHEMA);
    assert_eq!(details.data["intent_id"], offering.intent_id);
    assert_eq!(details.data["slot_id"], slot_id);
}

#[test]
fn an_offering_with_another_extension_fills_its_details_block() {
    let mut offering = base();
    offering.extension = Some(ExtensionRef { id: "one-shot".to_string(), version: 1 });
    assert!(
        !extension::registry()
            .workflow(offering.extension.as_ref().unwrap())
            .expect("manifest")
            .has_reserve_hook()
    );

    let terms = built(&offering);
    let owner = &terms.commitments[0];
    assert_eq!(owner.extension.as_ref().map(|e| e.id.as_str()), Some("one-shot"));
    let details = owner.details.as_ref().expect("details");
    assert_eq!(details.schema, "one-shot/order@1");
    assert_eq!(details.data, serde_json::json!({}));
    assert!(owner.window.is_none());
}

#[test]
fn each_refusal_has_its_code() {
    let mut draft = base();
    draft.status = IntentStatus::Draft;
    assert_eq!(refusal(&draft), "offering-not-active");

    let mut per_hour = base();
    per_hour.price.as_mut().expect("price").model = PaymentModel::PerHour;
    assert_eq!(refusal(&per_hour), "price-not-fixed");

    let mut no_price = base();
    no_price.price = None;
    assert_eq!(refusal(&no_price), "price-not-fixed");

    let mut no_amount = base();
    no_amount.price.as_mut().expect("price").amount_minor = None;
    assert_eq!(refusal(&no_amount), "price-not-fixed");

    let mut tax_extra = base();
    tax_extra.price.as_mut().expect("price").tax_included = false;
    assert_eq!(refusal(&tax_extra), "tax-not-included");

    let mut at_receiver = base();
    at_receiver.location.as_mut().expect("location").where_ = ServiceLocation::AtReceiver;
    assert_eq!(refusal(&at_receiver), "at-receiver");

    let mut no_terms = base();
    no_terms.deal_terms = None;
    assert_eq!(refusal(&no_terms), "no-deal-terms");

    let mut slot_offering = base();
    slot_offering.extension =
        Some(ExtensionRef { id: SCHEDULING_EXTENSION.to_string(), version: 1 });
    slot_offering.booking = Some(intent::BookingTerms {
        lead_time_secs: 3_600,
        cancellation_window_secs: 86_400,
        max_per_booking: 2,
    });
    assert_eq!(refusal(&slot_offering), "slot-required");

    let mut unknown = base();
    unknown.extension = Some(ExtensionRef { id: "future".to_string(), version: 2 });
    assert_eq!(refusal(&unknown), "extension-unknown");

    let mut offered_unasked = consent();
    offered_unasked.slot = Some(SlotChoice {
        slot_id: "slot_1".to_string(),
        window: TimeWindow { earliest_secs: NOW + 10, latest_secs: NOW + 20 },
    });
    assert_eq!(
        terms_from_offering(&base(), OWNER, &offered_unasked, NOW).expect_err("refused").code(),
        "slot-not-offered"
    );

    assert_eq!(NotComplete::QuoteTooLarge.code(), "quote-too-large");
    assert_eq!(NotComplete::Invalid("deal-bug").code(), "deal-bug");
    assert_eq!(
        terms_from_offering(&base(), "did:key:zSomeoneElse", &consent(), NOW)
            .expect_err("refused")
            .code(),
        "intent-id-mismatch"
    );
}

#[test]
fn a_refusal_that_breaks_two_rules_reports_the_first_one() {
    let mut offering = base();
    offering.status = IntentStatus::Draft;
    offering.price.as_mut().expect("price").model = PaymentModel::PerHour;
    offering.price.as_mut().expect("price").tax_included = false;
    assert_eq!(refusal(&offering), "offering-not-active");

    let mut offering = base();
    offering.price.as_mut().expect("price").model = PaymentModel::PerHour;
    offering.price.as_mut().expect("price").tax_included = false;
    assert_eq!(refusal(&offering), "price-not-fixed");

    let mut offering = base();
    offering.price.as_mut().expect("price").tax_included = false;
    offering.location.as_mut().expect("location").where_ = ServiceLocation::AtReceiver;
    offering.deal_terms = None;
    assert_eq!(refusal(&offering), "tax-not-included");

    let mut offering = base();
    offering.location.as_mut().expect("location").where_ = ServiceLocation::AtReceiver;
    offering.deal_terms = None;
    assert_eq!(refusal(&offering), "at-receiver");

    let mut offering = base();
    offering.deal_terms = None;
    offering.extension = Some(ExtensionRef { id: SCHEDULING_EXTENSION.to_string(), version: 1 });
    assert_eq!(refusal(&offering), "no-deal-terms");
}

/// Offerings that cover every refusal, every shipped extension and the
/// shapes just outside them.
fn generated_intents() -> Vec<IntentPayload> {
    let mut out = vec![base()];

    for status in [IntentStatus::Draft, IntentStatus::Withdrawn] {
        let mut offering = base();
        offering.status = status;
        out.push(offering);
    }
    for model in [PaymentModel::PerHour, PaymentModel::PerUnit, PaymentModel::QuoteOnly] {
        let mut offering = base();
        offering.price.as_mut().expect("price").model = model;
        out.push(offering);
    }
    let mut no_price = base();
    no_price.price = None;
    out.push(no_price);
    let mut tax_extra = base();
    tax_extra.price.as_mut().expect("price").tax_included = false;
    out.push(tax_extra);
    let mut at_receiver = base();
    at_receiver.location.as_mut().expect("location").where_ = ServiceLocation::AtReceiver;
    out.push(at_receiver);
    let mut no_terms = base();
    no_terms.deal_terms = None;
    out.push(no_terms);
    let mut empty_payee = base();
    *currency_payee(&mut empty_payee) = "   ".to_string();
    out.push(empty_payee);

    let mut slot_offering = base();
    slot_offering.extension =
        Some(ExtensionRef { id: SCHEDULING_EXTENSION.to_string(), version: 1 });
    slot_offering.booking = Some(intent::BookingTerms {
        lead_time_secs: 3_600,
        cancellation_window_secs: 86_400,
        max_per_booking: 2,
    });
    out.push(slot_offering.clone());

    let mut one_shot = base();
    one_shot.extension = Some(ExtensionRef { id: "one-shot".to_string(), version: 1 });
    out.push(one_shot);

    let mut unknown = base();
    unknown.extension = Some(ExtensionRef { id: "future".to_string(), version: 2 });
    out.push(unknown);

    out
}

fn has_reserve_hook(offering: &IntentPayload) -> bool {
    offering
        .extension
        .as_ref()
        .and_then(|ext| extension::registry().workflow(ext))
        .is_some_and(extension::Manifest::has_reserve_hook)
}

#[test]
fn ready_agrees_with_the_full_build_without_a_slot() {
    for offering in generated_intents() {
        if has_reserve_hook(&offering) {
            assert!(as_listed_ready(&offering).is_ok(), "{}", offering.slug);
            assert_eq!(
                terms_from_offering(&offering, OWNER, &consent(), NOW).expect_err("slot").code(),
                "slot-required"
            );
            continue;
        }
        assert_eq!(
            as_listed_ready(&offering).is_ok(),
            terms_from_offering(&offering, OWNER, &consent(), NOW).is_ok(),
            "{}",
            offering.slug
        );
    }
}

#[test]
fn a_built_quote_never_fails_validate() {
    for offering in generated_intents() {
        if offering.validate().is_err() || as_listed_ready(&offering).is_err() {
            continue;
        }
        let mut as_listed = consent();
        if has_reserve_hook(&offering) {
            let window = TimeWindow { earliest_secs: NOW + 86_400, latest_secs: NOW + 90_000 };
            let slot_id = intent::derive_slot_id(
                &offering.intent_id,
                window.earliest_secs,
                window.latest_secs,
            )
            .expect("slot id");
            as_listed.slot = Some(SlotChoice { slot_id, window });
        }
        let terms = terms_from_offering(&offering, OWNER, &as_listed, NOW).expect("terms");
        assert!(terms.validate().is_ok(), "{}", offering.slug);
    }
}

#[test]
fn the_largest_offering_builds_terms_that_pass_the_size_check() {
    let others = ["hi", "fr", "de", "es"];
    let title = "t".repeat(intent::MAX_TITLE_LEN);
    let summary = "s".repeat(intent::MAX_SUMMARY_LEN);
    let long = "x".repeat(crate::deal::MAX_TERMS_TEXT_LEN);
    let translations: Vec<IntentTranslation> = others
        .iter()
        .map(|code| IntentTranslation {
            lang: lang(code),
            title: title.clone(),
            summary: summary.clone(),
            includes: None,
            excludes: None,
            prerequisites: None,
        })
        .collect();
    let translated = |body: &str| LocalText {
        lang: lang("en"),
        text: body.to_string(),
        translations: others
            .iter()
            .map(|code| TextTranslation { lang: lang(code), text: body.to_string() })
            .collect(),
    };

    let offering = IntentPayload {
        title: title.clone(),
        summary: summary.clone(),
        translations,
        deal_terms: Some(OfferingDealTerms {
            cancellation_terms: translated(&long),
            refund_terms: translated(&long),
            dispute_path: translated(&long),
            quote_valid_secs: intent::as_listed::MAX_OFFERING_QUOTE_VALID_SECS,
            payment_timing: Some(PaymentTiming::BeforeWork),
        }),
        images: Vec::new(),
        ..base()
    };
    assert!(offering.validate().is_ok(), "the fixture itself must be a valid offering");

    let terms = built(&offering);
    let size = terms.disclosure_size().expect("size");
    assert!(size.total_bytes <= MAX_RECORD_DISCLOSURE_BYTES);
    assert!(size.details.iter().all(|(_, bytes)| *bytes <= MAX_DETAILS_DISCLOSURE_BYTES));
}

#[test]
fn the_amount_text_uses_a_dot_and_the_currency_exponent() {
    assert_eq!(money::plain_amount(123_456, "INR").as_deref(), Some("1234.56"));
    assert_eq!(money::plain_amount(1_234, "JPY").as_deref(), Some("1234"));
    assert_eq!(money::plain_amount(1_234, "BHD").as_deref(), Some("1.234"));
    assert_eq!(money::plain_amount(5, "EUR").as_deref(), Some("0.05"));
    assert_eq!(money::plain_amount(-123_456, "INR").as_deref(), Some("-1234.56"));
    assert!(money::plain_amount(1, "XYZ").is_none());

    for (currency, amount, text) in
        [("INR", 123_456, "INR 1234.56"), ("JPY", 1_234, "JPY 1234"), ("BHD", 1_234, "BHD 1.234")]
    {
        let mut offering = base();
        offering.price = Some(fixed_price(currency, amount));
        let terms = built(&offering);
        assert_eq!(terms.commitments[1].description.text, text);
    }
}

#[test]
fn expiry_is_now_plus_quote_valid_secs() {
    let mut offering = base();
    offering.deal_terms.as_mut().expect("terms").quote_valid_secs = 60;
    assert_eq!(built(&offering).quote_expires_at_secs, NOW + 60);

    offering.deal_terms.as_mut().expect("terms").quote_valid_secs =
        intent::as_listed::MAX_OFFERING_QUOTE_VALID_SECS;
    assert!(offering.validate().is_ok());
    assert_eq!(built(&offering).quote_expires_at_secs, NOW + 7 * 86_400);
}

#[test]
fn an_offering_with_empty_payee_refuses_no_currency_accepted() {
    for payee in ["", " ", "\t\n"] {
        let mut offering = base();
        *currency_payee(&mut offering) = payee.to_string();
        assert_eq!(refusal(&offering), "no-currency-accepted");
        assert_eq!(as_listed_ready(&offering).expect_err("refused").code(), "no-currency-accepted");
    }
}
mod golden;
mod variant;

#[test]
fn a_want_is_not_an_offering() {
    let mut want = base();
    want.kind = intent::IntentKind::Want;
    assert_eq!(refusal(&want), "not-an-offering");
    assert_eq!(as_listed_ready(&want).expect_err("refused").code(), "not-an-offering");
}
