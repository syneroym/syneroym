use serde_json::json;
use syneroym_roym_core::{
    area::Area,
    deal::LocalText,
    intent::{
        AddressDisclosure, AttributeValue, IntentKind, IntentPayload, IntentStatus, LocationTerms,
        OpenTo, PaymentModel, Price, RelationshipTerms, ServiceLocation, Variant, WantTerms,
    },
    lang::LangTag,
    method::obligation::ReceiveInput,
    record::{Envelope, RECORD_INTENT, RecordDraft},
    transaction::TimeWindow,
};

use crate::app::{
    receive,
    tests::{Person, issue_to, person},
};

pub(crate) fn sign_intent(
    owner: &Person,
    kind: IntentKind,
    slug: &str,
    variant: Option<&str>,
    expires_at: Option<u64>,
) -> String {
    let now = owner.host.now();
    let payload = IntentPayload {
        intent_id: format!("int_{slug}"),
        kind,
        slug: slug.to_string(),
        title: format!("Title {slug}"),
        summary: "Offering summary".to_string(),
        lang: LangTag::parse("en").unwrap(),
        translations: vec![],
        categories: vec!["food".to_string()],
        conversation_address: format!("did:key:roym-conv-{}", owner.master_did),
        shop_address: None,
        inbox_address: None,
        status: IntentStatus::Active,
        extension: None,
        booking: None,
        price: Some(Price {
            model: PaymentModel::Fixed,
            amount_minor: Some(10_000),
            currency: "INR".to_string(),
            tax_included: false,
            fees_minor: None,
        }),
        accepts: vec![],
        product: None,
        service: None,
        location: Some(LocationTerms {
            where_: ServiceLocation::Remote,
            service_area: vec![],
            address_disclosure: AddressDisclosure::Public,
        }),
        relationship: Some(RelationshipTerms { open_to: OpenTo::Anyone, member_of: None }),
        service_record: None,
        acceptance: Default::default(),
        not_limited: false,
        instant_cap: 5,
        deal_terms: None,
        images: vec![],
        attributes: Vec::<AttributeValue>::new(),
        variants: variant
            .map(|id| {
                vec![Variant {
                    variant_id: id.to_string(),
                    label: LocalText::plain(LangTag::parse("en").unwrap(), "Standard"),
                    amount_minor: 10_000,
                    sku: None,
                    attributes: vec![],
                }]
            })
            .unwrap_or_default(),
        links: vec![],
        want: if kind == IntentKind::Want {
            Some(WantTerms {
                description: LocalText::plain(LangTag::parse("en").unwrap(), "Need tea"),
                required_attributes: vec![],
                area: Area::Named { label: "City".to_string(), code: None },
                window: TimeWindow { earliest_secs: now, latest_secs: now + 7_200 },
                closes_at_secs: now + 3_600,
                gives: vec![],
                budget: None,
            })
        } else {
            None
        },
    };
    let draft = RecordDraft {
        version: 1,
        record_type: RECORD_INTENT.to_string(),
        subject: payload.intent_id.clone(),
        payload: json!(payload),
        expires_at_secs: expires_at,
        supersedes: None,
    };
    let (mut env, bytes) =
        Envelope::unsigned(draft, owner.master_did.clone(), Some(owner.cert_json.clone()), now)
            .unwrap();
    env.attach_signature(z32::encode(&owner.service_key.sign(&bytes).to_bytes())).unwrap();
    env.to_json().unwrap()
}

pub(crate) async fn setup_held_eep() -> (Person, Person, String, String) {
    let alice = person();
    let bob = person();
    alice.use_service_id();
    bob.use_service_id();
    let card = issue_to(&alice, &bob.master_did).await.envelope;
    receive::receive(&bob.host, ReceiveInput { envelope: card.clone() }).await.unwrap();
    let eep_id =
        Envelope::from_json(&card).unwrap().payload["eep_id"].as_str().unwrap().to_string();
    (alice, bob, card, eep_id)
}

mod answered;
mod issuer;
mod send;
