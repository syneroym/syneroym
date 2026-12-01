//! The terms an offering builds are recorded once, so a later change to the
//! mapping is visible as a diff in a file instead of hiding inside the rule.

use serde_json::{Value, json};

use super::*;
use crate::intent::{AcceptEntry, BookingTerms, ServiceDetail};

const GOLDEN: &str = include_str!("golden_terms.json");

fn with_timing(timing: PaymentTiming) -> IntentPayload {
    let mut offering = base();
    let mut terms = deal_terms();
    terms.payment_timing = Some(timing);
    offering.deal_terms = Some(terms);
    offering
}

fn slot_offering() -> (IntentPayload, SlotChoice) {
    let mut offering = base();
    offering.extension = Some(ExtensionRef { id: SCHEDULING_EXTENSION.to_string(), version: 1 });
    offering.booking = Some(BookingTerms {
        lead_time_secs: 3_600,
        cancellation_window_secs: 86_400,
        max_per_booking: 2,
    });
    offering.service = Some(ServiceDetail {
        duration_secs: 3_600,
        includes: vec!["clippings removed".to_string()],
        excludes: vec!["ladders".to_string()],
        prerequisites: vec!["access to the garden".to_string()],
    });
    let window = TimeWindow { earliest_secs: NOW + 86_400, latest_secs: NOW + 90_000 };
    let slot_id =
        intent::derive_slot_id(&offering.intent_id, window.earliest_secs, window.latest_secs)
            .expect("slot id");
    (offering, SlotChoice { slot_id, window })
}

fn fees_methods_and_two_translations() -> IntentPayload {
    let mut offering = base();
    offering.translations.push(IntentTranslation {
        lang: lang("fr"),
        title: "Taille de haie".to_string(),
        summary: "Haies nettes".to_string(),
        includes: None,
        excludes: None,
        prerequisites: None,
    });
    let mut terms = deal_terms();
    for text in [&mut terms.cancellation_terms, &mut terms.refund_terms, &mut terms.dispute_path] {
        text.translations.push(TextTranslation { lang: lang("fr"), text: text.text.clone() });
    }
    offering.deal_terms = Some(terms);
    let mut price = fixed_price("EUR", 3_500);
    price.fees_minor = Some(250);
    offering.price = Some(price);
    offering.accepts = vec![AcceptEntry::Currency {
        methods: vec!["cash".to_string(), "upi".to_string()],
        payee: "A. Gardener".to_string(),
    }];
    offering
}

fn terms_of(offering: &IntentPayload, slot: Option<SlotChoice>) -> Value {
    let consent = AsListed {
        record_id: "rec_intent".to_string(),
        slot: slot.clone(),
        variant: None,
        valid_until_secs: NOW + 3_600,
    };
    let terms = terms_from_offering(offering, OWNER, &consent, NOW).expect("terms");
    let text = serde_json::to_string(&terms).expect("terms JSON");
    let text = text.replace(&offering.intent_id, "<intent-id>");
    let text = match &slot {
        Some(choice) => text.replace(&choice.slot_id, "<slot-id>"),
        None => text,
    };
    serde_json::from_str(&text).expect("placeheld terms")
}

fn built_terms() -> Value {
    let (slot_offering, slot) = slot_offering();
    json!({
        "after-work": terms_of(&with_timing(PaymentTiming::AfterWork), None),
        "before-work": terms_of(&with_timing(PaymentTiming::BeforeWork), None),
        "slot": terms_of(&slot_offering, Some(slot)),
        "fees-methods-translations": terms_of(&fees_methods_and_two_translations(), None),
    })
}

#[test]
fn the_built_terms_equal_the_recorded_terms() {
    let expected: Value = serde_json::from_str(GOLDEN).expect("golden JSON");
    assert_eq!(built_terms(), expected, "the joined terms differ from the recorded ones");
}
