use serde_json::json;
use syneroym_app_host::types::{invocation::CallerOrigin, signing::SigningIdentity};
use syneroym_identity::{Identity, substrate};
use syneroym_roym_core::{
    admit::NOT_LOCAL,
    area::Area,
    clock,
    envelope::Request,
    intent::{
        Acceptance, Budget, DEFAULT_INSTANT_CAP, GiveEntry, INTENT_VERSION, IntentKind,
        IntentPayload, IntentStatus, WantTerms, derive_intent_id,
    },
    lang::LangTag,
    method::inbox::{NotifyInput, NotifyKey, NotifyRole},
    record::{self, Envelope, RECORD_INTENT, RecordDraft},
    testing::TestHost,
    transaction::TimeWindow,
};

use super::*;

pub(crate) fn assert_no_outbound(host: &TestHost) {
    assert!(host.last_call().is_none(), "inbox made an outbound call");
    assert!(host.tracked_calls().is_empty(), "inbox queued an outbound call");
}

#[tokio::test]
async fn ping_answers_and_makes_no_outbound_call() {
    let host = TestHost::default();
    let response =
        invoke(&host, Request { method: "inbox.ping".to_string(), params: json!({}) }).await;
    assert_eq!(response.result.unwrap()["service"], "inbox");
    assert_no_outbound(&host);
}

#[tokio::test]
async fn address_answers_the_service_id_and_local_only_methods_refuse_a_person() {
    let host = TestHost::default();
    host.set_service_id("did:key:zInbox");
    let response =
        invoke(&host, Request { method: "inbox.address".to_string(), params: json!({}) }).await;
    assert_eq!(response.result.unwrap()["address"], "did:key:zInbox");

    for method in ["inbox.address", "inbox.set-allowed"] {
        host.set_caller_origin(CallerOrigin::Verified("did:key:zPerson".to_string()));
        let response = invoke(
            &host,
            Request { method: method.to_string(), params: json!({ "exchanges": [] }) },
        )
        .await;
        assert_eq!(response.error.unwrap().code, NOT_LOCAL, "{method}");
    }
    assert_no_outbound(&host);
}

pub(crate) struct Actor {
    pub(crate) key: Identity,
    pub(crate) did: String,
}

pub(crate) fn actor(seed: u8) -> Actor {
    let key = Identity::from_bytes(&[seed; 32]);
    let did = substrate::derive_did_key(&key.public_key());
    Actor { key, did }
}

pub(crate) struct SignedIntent {
    pub(crate) intent_id: String,
    pub(crate) record_id: String,
    pub(crate) envelope: String,
}

pub(crate) fn sign_intent(
    actor: &Actor,
    kind: IntentKind,
    slug: &str,
    issued_at: u64,
) -> SignedIntent {
    let intent_id = derive_intent_id(&actor.did, kind, slug).unwrap();
    let want = (kind == IntentKind::Want).then(|| WantTerms {
        description: syneroym_roym_core::deal::LocalText::plain(
            LangTag::parse("en").unwrap(),
            "Need a thing".to_string(),
        ),
        required_attributes: Vec::new(),
        area: Area::Named { label: "Near the market".to_string(), code: None },
        window: TimeWindow { earliest_secs: 0, latest_secs: issued_at + 3_600 },
        closes_at_secs: issued_at + 3_600,
        gives: vec![GiveEntry::Eep],
        budget: Some(Budget { currency: "INR".to_string(), max_minor: 50_000 }),
    });
    let payload = IntentPayload {
        intent_id: intent_id.clone(),
        kind,
        slug: slug.to_string(),
        title: "Cotton kurta".to_string(),
        summary: String::new(),
        lang: LangTag::parse("en").unwrap(),
        translations: Vec::new(),
        categories: vec!["clothing".to_string()],
        conversation_address: "did:key:zConv".to_string(),
        shop_address: (kind == IntentKind::Offer).then(|| "did:key:zShop".to_string()),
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
        service_record: None,
        acceptance: Acceptance::default(),
        not_limited: false,
        instant_cap: DEFAULT_INSTANT_CAP,
        deal_terms: None,
        images: Vec::new(),
        attributes: Vec::new(),
        variants: Vec::new(),
        links: Vec::new(),
        want,
    };
    let draft = RecordDraft {
        version: INTENT_VERSION,
        record_type: RECORD_INTENT.to_string(),
        subject: intent_id.clone(),
        payload: serde_json::to_value(&payload).unwrap(),
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut env, bytes) = Envelope::unsigned(draft, actor.did.clone(), None, issued_at).unwrap();
    let sig = z32::encode(&actor.key.sign(&bytes).to_bytes());
    env.attach_signature(sig).unwrap();
    let record_id = env.record_id().unwrap();
    SignedIntent { intent_id, record_id, envelope: env.to_json().unwrap() }
}

pub(crate) fn owner_host(owner: &Actor) -> TestHost {
    let host = TestHost::default();
    host.set_signing_id(SigningIdentity {
        signing_did: "did:key:zInboxService".to_string(),
        pubkey_hex: "00".to_string(),
        owner_did: Some(owner.did.clone()),
    });
    host
}

pub(crate) fn offering_input(
    now: u64,
    wanter: &Actor,
    seller: &Actor,
    own_intent_id: &str,
    slug: &str,
) -> (NotifyInput, SignedIntent) {
    let offer = sign_intent(seller, IntentKind::Offer, slug, now);
    let input = NotifyInput {
        key: NotifyKey {
            want_id: own_intent_id.to_string(),
            offering_id: offer.intent_id.clone(),
            offering_record_id: offer.record_id.clone(),
        },
        role: NotifyRole::Wanter,
        own_intent_id: own_intent_id.to_string(),
        own_issuer: wanter.did.clone(),
        matched: offer.envelope.clone(),
        source_exchange: "did:key:zExchange".to_string(),
        valid_until_secs: now + 86_400,
    };
    (input, offer)
}

pub(crate) fn current_time() -> u64 {
    clock::now_secs()
}

pub(crate) fn _record_import_is_used() -> &'static str {
    record::RECORD_INTENT
}
