//! No fixed name a reader can see off the node, and no sample of the record
//! shapes, still says the old word for the intent record. The Hub keeps the
//! word for people, so the check reads wire names only.

use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use syneroym_signed_record::decode_disclosure;

use super::wire_words::find_old_words;
use crate::{
    as_listed::{AsListed, NotComplete, SlotChoice, terms_from_offering},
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
    directory::{AreaMatch, SearchHit},
    intent::{self, IntentPayload, ServiceLocation},
    lang::LangTag,
    membership::{
        MembershipEvidence, ModerationAction, ModerationDecisionPayload, ModerationScope,
    },
    record::{RECORD_INTENT, RECORD_TYPES},
    record_forward::{RECORD_FORWARD_TYPES, RecordForwardBody},
    router::ROUTES,
    testing::sd::{self, PlainQuote},
    transaction::{DEFAULT_DATA_USE_NOTICE, DealRole, EnquiryPayload, QuoteLocation, TimeWindow},
};

const OLD_WORD: [&str; 1] = ["listing"];

fn assert_no_old_word(name: &str, value: &Value) {
    let mut found = Vec::new();
    find_old_words(name, value, &OLD_WORD, &mut found);
    assert!(found.is_empty(), "the old record word is on the wire: {found:#?}");
}

fn assert_text_has_no_old_word(name: &str, text: &str) {
    assert_no_old_word(name, &Value::String(text.to_string()));
}

/// Reads a sample into its own type and serializes it back, so the check sees
/// the keys the type writes, not the keys the sample holds.
fn built_sample<T>(name: &str, sample: Value) -> Value
where
    T: DeserializeOwned + Serialize,
{
    let value: T = serde_json::from_value(sample.clone())
        .unwrap_or_else(|e| panic!("the {name} sample does not match its type: {e}"));
    let built = serde_json::to_value(value).expect("the sample serializes");
    assert_eq!(built, sample, "the {name} sample lost a key in its type");
    built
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
        "kind": "offer",
        "slug": "hedge-trimming",
        "title": "Hedge trimming",
        "summary": "Neat hedges.",
        "lang": "en",
        "translations": [{ "lang": "hi", "title": "झाड़ी काटना", "summary": "साफ झाड़ियाँ" }],
        "categories": ["gardening"],
        "conversation_address": "did:key:zOwnerConversation",
        "shop_address": "did:key:zOwnerCatalog",
        "status": "active",
        "extension": { "id": "scheduling", "version": 1 },
        "booking": { "lead_time_secs": 3600, "cancellation_window_secs": 86400, "max_per_booking": 2 },
        "price": {
            "currency": "EUR",
            "model": "fixed",
            "amount_minor": 3500,
            "tax_included": true,
            "fees_minor": 100
        },
        "accepts": [{ "kind": "currency", "methods": ["cash"], "payee": "A. Gardener" }],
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
        "instant_cap": 7,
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

fn search_hit_sample() -> SearchHit {
    SearchHit {
        intent_id: "int_1".to_string(),
        record_id: "rec_1".to_string(),
        envelope: "envelope".to_string(),
        issued_at_secs: 1_000,
        received_at_secs: 1_100,
        area_match: AreaMatch::NotQueried,
        membership: MembershipEvidence::default(),
    }
}

fn moderation_decision_sample() -> ModerationDecisionPayload {
    ModerationDecisionPayload {
        action: ModerationAction::Suspend,
        member_did: "did:key:zMember".to_string(),
        scope: ModerationScope::Intent { intent_id: "int_1".to_string() },
        rule: "no-shows".to_string(),
        reason: "late twice".to_string(),
        until_secs: None,
    }
}

/// The details block an offering that books a slot builds for its quote.
fn slot_details_from_an_offering() -> Details {
    const OWNER: &str = "did:key:zIntentOwner";
    let mut offering: IntentPayload =
        serde_json::from_value(offering_sample()).expect("the offering sample matches its type");
    offering.intent_id =
        intent::derive_intent_id(OWNER, offering.kind, &offering.slug).expect("intent id");
    // The sample's deal terms carry no translations, so the offering must not
    // carry any either for the built terms to pass their own check.
    offering.translations.clear();
    let window = TimeWindow { earliest_secs: 1_000, latest_secs: 2_000 };
    let slot_id =
        intent::derive_slot_id(&offering.intent_id, window.earliest_secs, window.latest_secs)
            .expect("slot id");
    let consent = AsListed {
        record_id: "rec_1".to_string(),
        slot: Some(SlotChoice { slot_id, window }),
        variant: None,
        valid_until_secs: 5_000,
    };
    let terms = terms_from_offering(&offering, OWNER, &consent, 1_000).expect("terms");
    terms.commitments[0].details.clone().expect("slot details")
}

#[test]
fn the_full_record_samples_avoid_the_old_word() {
    assert_no_old_word("offering", &built_sample::<IntentPayload>("offering", offering_sample()));
    assert_no_old_word("enquiry", &built_sample::<EnquiryPayload>("enquiry", enquiry_sample()));
    assert_no_old_word("deal terms", &serde_json::to_value(terms_with_a_slot()).unwrap());
    assert_no_old_word("search hit", &serde_json::to_value(search_hit_sample()).unwrap());
    assert_no_old_word(
        "moderation decision",
        &serde_json::to_value(moderation_decision_sample()).unwrap(),
    );
    assert_no_old_word(
        "record forward",
        &serde_json::to_value(
            RecordForwardBody::new(
                RECORD_INTENT,
                &json!({ "record_type": RECORD_INTENT, "payload": { "kind": "offer" } })
                    .to_string(),
            )
            .expect("record forward body"),
        )
        .unwrap(),
    );
}

#[test]
fn the_slot_details_carry_the_new_field_name() {
    let details = slot_details_from_an_offering();
    assert_no_old_word("slot details", &serde_json::to_value(&details).unwrap());
    assert!(details.data.get("intent_id").is_some(), "the details hold no intent id");
    assert!(details.data.get("slot_id").is_some(), "the details hold no slot id");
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
