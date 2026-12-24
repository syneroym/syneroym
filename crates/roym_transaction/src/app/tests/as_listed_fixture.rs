//! Shared fixtures for the "agree as listed" service tests: the small offering
//! shapes, their signing, and the consent a tap carries.

use syneroym_identity::{Identity, substrate};
use syneroym_roym_core::{
    area::Area,
    as_listed::AsListed,
    deal::LocalText,
    intent::{
        self, AcceptEntry, Acceptance, AddressDisclosure, DEFAULT_INSTANT_CAP, GiveEntry,
        IntentKind, IntentPayload, IntentStatus, LocationTerms, OfferingDealTerms, OpenTo,
        PaymentModel, Price, RelationshipTerms, ServiceLocation, Variant, WantTerms,
    },
    lang::LangTag,
    record::{Envelope, RECORD_INTENT, RecordDraft},
    transaction::TimeWindow,
};
use z32;

pub(crate) const CONVERSATION: &str = "conv_tap";
pub(crate) const CONVERSATION_ADDRESS: &str = "did:key:zOwnerConversation";
pub(crate) const SLUG: &str = "hedge-trimming";

pub(crate) fn lang(code: &str) -> LangTag {
    LangTag::parse_canonical(code).expect("valid tag")
}

pub(crate) fn text(body: &str) -> LocalText {
    LocalText::plain(lang("en"), body)
}

pub(crate) fn deal_terms() -> OfferingDealTerms {
    OfferingDealTerms {
        cancellation_terms: text("Free until 24 hours before"),
        refund_terms: text("Full refund"),
        dispute_path: text("Write to us first"),
        quote_valid_secs: 3_600,
        payment_timing: None,
    }
}

fn base_offering() -> IntentPayload {
    IntentPayload {
        intent_id: String::new(),
        kind: IntentKind::Offer,
        slug: SLUG.to_string(),
        title: "Hedge trimming".to_string(),
        summary: "Neat hedges.".to_string(),
        lang: lang("en"),
        translations: Vec::new(),
        categories: vec!["gardening".to_string()],
        conversation_address: CONVERSATION_ADDRESS.to_string(),
        shop_address: None,
        inbox_address: None,
        status: IntentStatus::Active,
        extension: None,
        booking: None,
        price: Some(Price {
            currency: "EUR".to_string(),
            model: PaymentModel::Fixed,
            amount_minor: Some(3_500),
            tax_included: true,
            fees_minor: None,
        }),
        accepts: vec![AcceptEntry::Currency {
            methods: vec!["cash".to_string()],
            payee: "A. Gardener".to_string(),
        }],
        product: None,
        service: None,
        location: Some(LocationTerms {
            where_: ServiceLocation::AtGiver,
            service_area: Vec::new(),
            address_disclosure: AddressDisclosure::OnAgreement,
        }),
        relationship: Some(RelationshipTerms { open_to: OpenTo::Anyone, member_of: None }),
        acceptance: Acceptance::ConfirmFirst,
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

/// The owner's offering with the requested acceptance and cap.
pub(crate) fn offering(acceptance: Acceptance, cap: u16) -> IntentPayload {
    IntentPayload { acceptance, instant_cap: cap, ..base_offering() }
}

/// The counterparty's offering with the requested payment model.
pub(crate) fn offering_payload(model: PaymentModel) -> IntentPayload {
    let mut payload = base_offering();
    payload.acceptance = Acceptance::Instant;
    if let Some(price) = &mut payload.price {
        price.model = model;
        price.fees_minor = Some(100);
    }
    payload.deal_terms = Some(OfferingDealTerms {
        payment_timing: Some(intent::PaymentTiming::AfterWork),
        ..deal_terms()
    });
    payload
}

/// An offered shape with two variants: size M at EUR 12.00 and size L at
/// EUR 13.00, with the price at the lowest.
pub(crate) fn variant_offering() -> IntentPayload {
    let mut payload = offering_payload(PaymentModel::Fixed);
    payload.price.as_mut().expect("a price").amount_minor = Some(1_200);
    let label = |body: &str| LocalText::plain(lang("en"), body);
    payload.variants = vec![
        Variant {
            variant_id: "m".to_string(),
            label: label("Size M"),
            attributes: Vec::new(),
            amount_minor: 1_200,
            sku: None,
        },
        Variant {
            variant_id: "l".to_string(),
            label: label("Size L"),
            attributes: Vec::new(),
            amount_minor: 1_300,
            sku: None,
        },
    ];
    payload
}

/// The enquiry test's offering: confirm first, and not open until the owner
/// says it is.
pub(crate) fn ready_offering(model: PaymentModel) -> IntentPayload {
    let mut payload = offering_payload(model);
    payload.acceptance = Acceptance::ConfirmFirst;
    payload.not_limited = false;
    payload
}

/// A signed want, which no one agrees as listed.
pub(crate) fn want_offering(now: u64) -> IntentPayload {
    let mut payload = base_offering();
    payload.kind = IntentKind::Want;
    payload.categories = vec!["grain".to_string()];
    payload.price = None;
    payload.accepts.clear();
    payload.extension = None;
    payload.booking = None;
    payload.product = None;
    payload.service = None;
    payload.location = None;
    payload.relationship = None;
    payload.service_record = None;
    payload.acceptance = Acceptance::default();
    payload.not_limited = false;
    payload.instant_cap = DEFAULT_INSTANT_CAP;
    payload.deal_terms = None;
    payload.want = Some(WantTerms {
        description: text("Need a bag of rice"),
        required_attributes: Vec::new(),
        area: Area::Named { label: "Near the market".to_string(), code: None },
        window: TimeWindow { earliest_secs: now, latest_secs: now + 1_000 },
        closes_at_secs: now + 3_600,
        gives: vec![GiveEntry::Currency { methods: vec!["cash".to_string()] }],
        budget: None,
    });
    payload
}

/// Signs the offering under `key`, which must be its own issuer so the id
/// derives from it.
pub(crate) fn sign_offering(
    key: &Identity,
    mut payload: IntentPayload,
    now: u64,
) -> (String, IntentPayload) {
    let issuer = substrate::derive_did_key(&key.public_key());
    payload.intent_id =
        intent::derive_intent_id(&issuer, payload.kind, &payload.slug).expect("intent id");
    let draft = RecordDraft {
        version: intent::INTENT_VERSION,
        record_type: RECORD_INTENT.to_string(),
        subject: payload.intent_id.clone(),
        payload: serde_json::to_value(&payload).expect("payload"),
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut env, bytes) = Envelope::unsigned(draft, issuer, None, now).expect("envelope");
    let sig = z32::encode(&key.sign(&bytes).to_bytes());
    env.attach_signature(sig).expect("signature");
    (env.to_json().expect("json"), payload)
}

pub(crate) fn consent(record_id: &str, valid_until_secs: u64) -> AsListed {
    AsListed { record_id: record_id.to_string(), slot: None, variant: None, valid_until_secs }
}
