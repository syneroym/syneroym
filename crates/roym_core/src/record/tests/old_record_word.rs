//! No fixed name a reader can see off the node, and no sample of the record
//! shapes, still says the old word for the intent record. The Hub keeps the
//! word for people, so the check reads wire names only.

use serde_json::{Value, json};
use syneroym_signed_record::decode_disclosure;

use super::wire_words::find_old_words;
use crate::{
    as_listed::{NotComplete, SlotChoice},
    backup::{
        SECTION_AGREEMENTS, SECTION_AVAILABILITY, SECTION_BLOCKS, SECTION_CARDS, SECTION_CONTACTS,
        SECTION_CONVERSATIONS, SECTION_ENQUIRIES, SECTION_ENQUIRY_HISTORY, SECTION_INTENTS,
        SECTION_MEMBERS, SECTION_MESSAGES, SECTION_PUBLICATION_LOG, SECTION_PUBLICATIONS,
        SECTION_QUOTE_HISTORY, SECTION_QUOTES, SECTION_REPORTS, SECTION_RESERVATIONS,
        SECTION_SOURCES, SECTION_SYNORG,
    },
    deal::{
        Answers, Commitment, CommitmentKind, DealTerms, Details, ExtensionRef, LocalText,
        ResourceKind, TextTranslation, commitment_id,
    },
    intent::ServiceLocation,
    lang::LangTag,
    record::RECORD_TYPES,
    record_forward::RECORD_FORWARD_TYPES,
    router::ROUTES,
    testing::sd::{self, PlainQuote},
    transaction::{DEFAULT_DATA_USE_NOTICE, DealRole, QuoteLocation, TimeWindow},
};

const OLD_WORD: [&str; 1] = ["listing"];

const ISSUER: &str = "did:key:zIntentIssuer";

fn assert_no_old_word(name: &str, value: &Value) {
    let mut found = Vec::new();
    find_old_words(name, value, &OLD_WORD, &mut found);
    assert!(found.is_empty(), "the old record word is on the wire: {found:#?}");
}

fn assert_text_has_no_old_word(name: &str, text: &str) {
    assert_no_old_word(name, &Value::String(text.to_string()));
}

/// A text with one translation, as a signed record holds it.
fn translated(text: &str) -> LocalText {
    LocalText {
        lang: LangTag::parse("en").expect("en"),
        text: text.to_string(),
        translations: vec![TextTranslation {
            lang: LangTag::parse("hi").expect("hi"),
            text: text.to_string(),
        }],
    }
}

/// One offering sample that fills every block a record can carry.
fn offering_sample() -> Value {
    json!({
        "intent_id": "int_1",
        "slug": "hedge-trimming",
        "title": "Hedge trimming",
        "summary": "Neat hedges.",
        "lang": "en",
        "translations": [{ "lang": "hi", "title": "झाड़ी काटना", "summary": "साफ झाड़ियाँ" }],
        "categories": ["gardening"],
        "conversation_address": "did:key:zOwnerConversation",
        "status": "active",
        "extension": { "id": "scheduling", "version": 1 },
        "booking": { "lead_time_secs": 3600, "cancellation_window_secs": 86400, "max_per_booking": 2 },
        "payment": {
            "currency": "EUR",
            "model": "fixed",
            "amount_minor": 3500,
            "tax_included": true,
            "fees_minor": 100,
            "methods": ["cash"],
            "payee": "A. Gardener"
        },
        "product": { "unit": "hour", "pack_size": 1, "condition": "new", "sku": "HT-1" },
        "service": {
            "duration_secs": 3600,
            "includes": ["clippings removed"],
            "excludes": ["ladders"],
            "prerequisites": ["access to the garden"]
        },
        "location": {
            "where": "at-giver",
            "service_area": [{ "kind": "circle", "lat_e6": 10000, "lon_e6": 10000, "radius_m": 1000 }],
            "address_disclosure": "on-agreement"
        },
        "relationship": { "open_to": "anyone", "member_of": "did:key:zGroup" },
        "service_record": { "issues_fulfilment_receipt": true, "warranty_secs": 10, "retention_secs": 20 },
        "acceptance": "instant",
        "not_limited": true,
        "instant_cap": 20,
        "deal_terms": {
            "cancellation_terms": { "lang": "en", "text": "Free until 24 hours before" },
            "refund_terms": { "lang": "en", "text": "Full refund" },
            "dispute_path": { "lang": "en", "text": "Write to us first" },
            "quote_valid_secs": 3600,
            "payment_timing": "after-work"
        }
    })
}

fn enquiry_sample() -> Value {
    json!({
        "enquiry_id": "enq_1",
        "conversation": "conv_1",
        "sequence": 1,
        "intent_id": "int_1",
        "categories": ["gardening"],
        "description": { "lang": "en", "text": "Trim the hedge" },
        "as_listed": {
            "record_id": "rec_1",
            "slot": { "slot_id": "slot_1", "window": { "earliest_secs": 1000, "latest_secs": 2000 } },
            "valid_until_secs": 5000
        },
        "area": { "kind": "circle", "lat_e6": 10000, "lon_e6": 10000, "radius_m": 1000 },
        "window": { "earliest_secs": 1000, "latest_secs": 2000 },
        "data_use_notice": DEFAULT_DATA_USE_NOTICE
    })
}

fn terms_with_a_slot() -> DealTerms {
    DealTerms {
        currency: "EUR".to_string(),
        quote_expires_at_secs: 5_000,
        home_exchange: None,
        commitments: vec![Commitment {
            commitment_id: commitment_id(0),
            giver: DealRole::QuoteAuthor,
            resource_kind: ResourceKind::ServiceInSlot,
            kind: CommitmentKind::Fulfilment,
            extension: Some(ExtensionRef { id: "scheduling".to_string(), version: 1 }),
            after: Vec::new(),
            description: translated("Trim the hedge"),
            declared_value_minor: 3_500,
            details: Some(Details {
                extension: "scheduling".to_string(),
                schema: "scheduling/slot@1".to_string(),
                data: json!({ "intent_id": "int_1", "slot_id": "slot_1" }),
                extra: Vec::new(),
            }),
            window: Some(TimeWindow { earliest_secs: 1_000, latest_secs: 2_000 }),
            location: Some(QuoteLocation {
                where_: ServiceLocation::AtGiver,
                area: None,
                address: None,
            }),
            payee: None,
            payment_methods: None,
            tax_minor: None,
            fees_minor: None,
            eep: None,
        }],
        intent_id: Some("int_1".to_string()),
        scope: translated("Hedge trimming"),
        cancellation_terms: translated("Free until a day before"),
        refund_terms: translated("Refund if not done"),
        dispute_path: translated("Write to the author"),
    }
}

#[test]
fn every_fixed_record_name_avoids_the_old_word() {
    for &(record_type, _) in RECORD_TYPES {
        assert_text_has_no_old_word("record type", record_type);
    }
    for record_type in RECORD_FORWARD_TYPES {
        assert_text_has_no_old_word("record forward type", record_type);
    }
    for row in ROUTES {
        assert_text_has_no_old_word("route prefix", row.0);
    }
    for section in [
        SECTION_AGREEMENTS,
        SECTION_AVAILABILITY,
        SECTION_BLOCKS,
        SECTION_CARDS,
        SECTION_CONTACTS,
        SECTION_CONVERSATIONS,
        SECTION_ENQUIRIES,
        SECTION_ENQUIRY_HISTORY,
        SECTION_INTENTS,
        SECTION_MEMBERS,
        SECTION_MESSAGES,
        SECTION_PUBLICATION_LOG,
        SECTION_PUBLICATIONS,
        SECTION_QUOTES,
        SECTION_QUOTE_HISTORY,
        SECTION_REPORTS,
        SECTION_RESERVATIONS,
        SECTION_SOURCES,
        SECTION_SYNORG,
    ] {
        assert_text_has_no_old_word("backup section", section);
    }
    for code in [
        NotComplete::PriceNotFixed,
        NotComplete::TaxNotIncluded,
        NotComplete::AtReceiver,
        NotComplete::SlotRequired,
        NotComplete::SlotNotOffered,
        NotComplete::NoDealTerms,
        NotComplete::ExtensionUnknown,
        NotComplete::OfferingNotActive,
        NotComplete::QuoteTooLarge,
    ] {
        assert_text_has_no_old_word("refusal code", code.code());
    }
}

#[test]
fn the_full_record_samples_avoid_the_old_word() {
    assert_no_old_word("offering", &offering_sample());
    assert_no_old_word("enquiry", &enquiry_sample());
    assert_no_old_word("deal terms", &serde_json::to_value(terms_with_a_slot()).unwrap());
    assert_no_old_word(
        "search hit",
        &json!({
            "intent_id": "int_1",
            "record_id": "rec_1",
            "envelope": "envelope",
            "issuer": ISSUER,
            "title": "Hedge trimming",
            "summary": "Neat hedges.",
            "lang": "en",
            "translations": [{ "lang": "hi", "title": "झाड़ी काटना", "summary": "साफ झाड़ियाँ" }],
            "categories": ["gardening"],
            "areas": [],
            "conversation_address": "did:key:zOwnerConversation",
            "status": "active",
            "verdict": { "verified": true, "intent_id": "int_1" },
            "can_agree_as_listed": true
        }),
    );
    assert_no_old_word(
        "moderation decision",
        &json!({
            "action": "suspend",
            "member_did": "did:key:zMember",
            "scope": { "kind": "intent", "intent_id": "int_1" },
            "rule": "no-shows",
            "reason": "late twice"
        }),
    );
    assert_no_old_word(
        "record forward",
        &json!({
            "record_forward_version": 1,
            "record_type": "intent",
            "envelope": "envelope"
        }),
    );
}

#[test]
fn the_slot_details_carry_the_new_field_name() {
    let details = SlotChoice {
        slot_id: "slot_1".to_string(),
        window: TimeWindow { earliest_secs: 1_000, latest_secs: 2_000 },
    };
    assert_no_old_word("slot choice", &serde_json::to_value(details).unwrap());
    let terms = terms_with_a_slot();
    let details = terms.commitments[0].details.as_ref().expect("slot details");
    assert_eq!(details.data["intent_id"], "int_1");
    assert_eq!(details.data["slot_id"], "slot_1");
}

#[test]
fn a_quote_disclosure_claims_hold_no_old_word() {
    let plain = PlainQuote {
        quote_id: "quo_1".to_string(),
        conversation: "conv_1".to_string(),
        sequence: 1,
        answers: Answers::Enquiry { record_id: "rec_enquiry".to_string() },
        counterparty_did: "did:key:zCounterparty".to_string(),
        terms: terms_with_a_slot(),
    };
    let (quote, disclosures) = sd::conceal_quote(plain, 1);
    assert_no_old_word("quote", &serde_json::to_value(quote).unwrap());
    for (i, disclosure) in disclosures.iter().enumerate() {
        let decoded = decode_disclosure(disclosure).expect("a disclosure this build wrote");
        assert_no_old_word(&format!("quote.disclosures[{i}]"), &decoded.value);
    }
}
