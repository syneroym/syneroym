//! Shared test helpers and fake AppProxy implementation.

use std::sync::Mutex;

use serde_json::{Value, json};
use syneroym_app_host::{
    AppProxy,
    types::proxy::{CallOptions, CallRequest, CallTarget, ProxyError},
};
use syneroym_identity::{Identity, substrate};
use syneroym_roym_core::{
    area::Area,
    browse::{AreaMatch, BrowseOutput, BrowseResult, Facets, Truncated},
    deal::LocalText,
    image::{ImageRef, MediaType},
    intent::{
        AcceptEntry, Acceptance, AddressDisclosure, Budget, DEFAULT_INSTANT_CAP, GiveEntry,
        INTENT_VERSION, IntentKind, IntentPayload, IntentStatus, IntentTranslation, IntentVerdict,
        LocationTerms, OfferingDealTerms, OpenTo, PaymentModel, Price, RelationshipTerms,
        ServiceLocation, WantTerms, derive_intent_id, verify_envelope,
    },
    lang::LangTag,
    membership::{
        MAX_REASON_LEN, MAX_RULE_LEN, MEMBERSHIP_CREDENTIAL_VERSION, MODERATION_DECISION_VERSION,
        MembershipCredentialPayload, MembershipEvidence, MembershipPair, MembershipScope,
        ModerationAction, ModerationDecisionPayload, ModerationScope, REVOCATION_VERSION,
        RevocationPayload,
    },
    record::{
        RECORD_INTENT, RECORD_MEMBERSHIP_CREDENTIAL, RECORD_MODERATION_DECISION, RECORD_REVOCATION,
    },
    transaction::TimeWindow,
};
use syneroym_signed_record::{Envelope, RecordDraft};

pub type FakeCallAllResponse = Result<Vec<Result<String, ProxyError>>, ProxyError>;

pub struct FakeProxy {
    pub recorded_calls: Mutex<Vec<CallRequest>>,
    pub response: Mutex<Option<FakeCallAllResponse>>,
}

impl FakeProxy {
    pub fn new(response: FakeCallAllResponse) -> Self {
        Self { recorded_calls: Mutex::new(Vec::new()), response: Mutex::new(Some(response)) }
    }

    pub fn calls(&self) -> Vec<CallRequest> {
        self.recorded_calls.lock().unwrap().clone()
    }
}

impl AppProxy for FakeProxy {
    async fn call(
        &self,
        _target: CallTarget,
        _interface: String,
        _method: String,
        _params: String,
        _options: Option<CallOptions>,
    ) -> Result<String, ProxyError> {
        unimplemented!()
    }

    async fn call_all(
        &self,
        calls: Vec<CallRequest>,
    ) -> Result<Vec<Result<String, ProxyError>>, ProxyError> {
        self.recorded_calls.lock().unwrap().extend(calls);
        self.response.lock().unwrap().take().expect("FakeProxy response called once")
    }

    async fn enqueue(
        &self,
        _target: CallTarget,
        _interface: String,
        _method: String,
        _params: String,
        _options: Option<CallOptions>,
    ) -> Result<(), ProxyError> {
        unimplemented!()
    }
}

pub fn sign_test_offering(slug: &str, title: &str, now: u64) -> (String, String, String) {
    let key = Identity::generate().unwrap();
    let issuer = substrate::derive_did_key(&key.public_key());
    sign_test_offering_with_issuer(&key, &issuer, slug, title, now)
}

/// Sign one payload as an intent record and return its ids and envelope.
fn sign_payload(
    key: &Identity,
    issuer: &str,
    intent_id: String,
    payload: IntentPayload,
    now: u64,
) -> (String, String, String) {
    let draft = RecordDraft {
        version: INTENT_VERSION,
        record_type: RECORD_INTENT.to_string(),
        subject: intent_id.clone(),
        payload: serde_json::to_value(&payload).unwrap(),
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut env, bytes) = Envelope::unsigned(draft, issuer.to_string(), None, now).unwrap();
    let sig = z32::encode(&key.sign(&bytes).to_bytes());
    env.attach_signature(sig).unwrap();
    let envelope_json = env.to_json().unwrap();
    let verdict: IntentVerdict = verify_envelope(&envelope_json, now);
    let record_id = verdict.record_id.unwrap();
    (intent_id, record_id, envelope_json)
}

/// An offering that `as_listed_ready` accepts: a fixed price, tax included,
/// and the deal terms a quote needs.
pub fn sign_ready_offering(slug: &str, title: &str, now: u64) -> (String, String, String) {
    let key = Identity::generate().unwrap();
    let issuer = substrate::derive_did_key(&key.public_key());
    let intent_id = derive_intent_id(&issuer, IntentKind::Offer, slug).unwrap();
    let text = |body: &str| LocalText::plain(LangTag::parse_canonical("en").unwrap(), body);
    let payload = IntentPayload {
        intent_id: intent_id.clone(),
        kind: IntentKind::Offer,
        slug: slug.to_string(),
        title: title.to_string(),
        summary: format!("Summary {slug}"),
        lang: LangTag::parse_canonical("en").expect("valid tag"),
        translations: Vec::new(),
        categories: vec!["services".to_string()],
        conversation_address: format!("{issuer}#conv"),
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
            payee: "A. Provider".to_string(),
        }],
        product: None,
        service: None,
        location: None,
        relationship: Some(RelationshipTerms { open_to: OpenTo::Anyone, member_of: None }),
        service_record: None,
        acceptance: Acceptance::Instant,
        not_limited: true,
        instant_cap: DEFAULT_INSTANT_CAP,
        deal_terms: Some(OfferingDealTerms {
            cancellation_terms: text("Free until 24 hours before"),
            refund_terms: text("Full refund"),
            dispute_path: text("Write to us first"),
            quote_valid_secs: 3_600,
            payment_timing: None,
        }),
        images: Vec::new(),
        attributes: Vec::new(),
        variants: Vec::new(),
        links: Vec::new(),
        want: None,
    };
    sign_payload(&key, &issuer, intent_id, payload, now)
}

/// An active offering with a fixed price but no `currency` accept entry, so
/// nobody can agree it as listed.
pub fn sign_offering_without_money(slug: &str, title: &str, now: u64) -> (String, String, String) {
    let key = Identity::generate().unwrap();
    let issuer = substrate::derive_did_key(&key.public_key());
    let intent_id = derive_intent_id(&issuer, IntentKind::Offer, slug).unwrap();
    let payload = IntentPayload {
        intent_id: intent_id.clone(),
        kind: IntentKind::Offer,
        slug: slug.to_string(),
        title: title.to_string(),
        summary: format!("Summary {slug}"),
        lang: LangTag::parse_canonical("en").expect("valid tag"),
        translations: Vec::new(),
        categories: vec!["services".to_string()],
        conversation_address: format!("{issuer}#conv"),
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
        want: None,
    };
    sign_payload(&key, &issuer, intent_id, payload, now)
}

/// A signed want, for the tests that need a record an exchange must refuse.
pub fn sign_test_want(slug: &str, title: &str, now: u64) -> (String, String, String) {
    let key = Identity::generate().unwrap();
    let issuer = substrate::derive_did_key(&key.public_key());
    let intent_id = derive_intent_id(&issuer, IntentKind::Want, slug).unwrap();
    let payload = IntentPayload {
        intent_id: intent_id.clone(),
        kind: IntentKind::Want,
        slug: slug.to_string(),
        title: title.to_string(),
        summary: format!("Summary {slug}"),
        lang: LangTag::parse_canonical("en").expect("valid tag"),
        translations: Vec::new(),
        categories: vec!["groceries".to_string()],
        conversation_address: format!("{issuer}#conv"),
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
        service_record: None,
        acceptance: Acceptance::default(),
        not_limited: false,
        instant_cap: DEFAULT_INSTANT_CAP,
        deal_terms: None,
        images: Vec::new(),
        attributes: Vec::new(),
        variants: Vec::new(),
        links: Vec::new(),
        want: Some(WantTerms {
            description: LocalText::plain(
                LangTag::parse_canonical("en").expect("lang"),
                "Need a bag of rice".to_string(),
            ),
            required_attributes: Vec::new(),
            area: Area::Named { label: "Market".to_string(), code: None },
            window: TimeWindow { earliest_secs: now + 60, latest_secs: now + 1_200 },
            closes_at_secs: now + 86_400,
            gives: vec![GiveEntry::Currency { methods: vec!["cash".to_string()] }],
            budget: Some(Budget { currency: "INR".to_string(), max_minor: 50_000 }),
        }),
    };
    sign_payload(&key, &issuer, intent_id, payload, now)
}

pub fn sign_test_offering_with_translation(
    slug: &str,
    title: &str,
    tr_lang: &str,
    tr_title: &str,
    now: u64,
) -> (String, String, String) {
    let key = Identity::generate().unwrap();
    let issuer = substrate::derive_did_key(&key.public_key());
    let translations = vec![IntentTranslation {
        lang: LangTag::parse_canonical(tr_lang).expect("valid tr tag"),
        title: tr_title.to_string(),
        summary: format!("Summary {tr_title}"),
        includes: None,
        excludes: None,
        prerequisites: None,
    }];
    sign_test_offering_with_issuer_and_translations(&key, &issuer, slug, title, translations, now)
}

pub fn max_escaping_summary() -> String {
    let pattern = "text \"quoted\" \\\n ";
    pattern.repeat(2000 / pattern.len())
}

pub fn sign_max_payload_offering_with_issuer(
    key: &Identity,
    issuer: &str,
    slug: &str,
    title: &str,
    now: u64,
) -> (String, String, String) {
    let intent_id = derive_intent_id(issuer, IntentKind::Offer, slug).unwrap();
    let payload = IntentPayload {
        intent_id: intent_id.clone(),
        kind: IntentKind::Offer,
        slug: slug.to_string(),
        title: title.to_string(),
        summary: max_escaping_summary(),
        lang: LangTag::parse_canonical("en").expect("valid tag"),
        translations: Vec::new(),
        categories: vec!["services".to_string()],
        conversation_address: format!("{issuer}#conv"),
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
            payee: "A. Provider".to_string(),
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
    };
    let mut payload_val = serde_json::to_value(&payload).unwrap();
    payload_val["description"] = Value::String(String::new());
    let base_bytes = substrate::canonicalize_json_value(&payload_val).to_string().len();
    // In canonical JSON, each `"` character inside a JSON string escapes to `\"` (2
    // bytes).
    let target_canonical_bytes = 65_500usize;
    let quotes_count = target_canonical_bytes.saturating_sub(base_bytes) / 2;
    payload_val["description"] = Value::String("\"".repeat(quotes_count));
    let canonical_len = substrate::canonicalize_json_value(&payload_val).to_string().len();
    assert!(
        canonical_len > 64_000 && canonical_len <= 65_536,
        "canonical payload length must be between 64,000 and 65,536 bytes, got {canonical_len}"
    );

    let draft = RecordDraft {
        version: INTENT_VERSION,
        record_type: RECORD_INTENT.to_string(),
        subject: intent_id.clone(),
        payload: payload_val,
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut env, bytes) = Envelope::unsigned(draft, issuer.to_string(), None, now).unwrap();
    let sig = z32::encode(&key.sign(&bytes).to_bytes());
    env.attach_signature(sig).unwrap();
    let envelope_json = env.to_json().unwrap();
    let verdict: IntentVerdict = verify_envelope(&envelope_json, now);
    let record_id = verdict.record_id.unwrap();
    (intent_id, record_id, envelope_json)
}

pub fn sign_test_offering_with_issuer(
    key: &Identity,
    issuer: &str,
    slug: &str,
    title: &str,
    now: u64,
) -> (String, String, String) {
    sign_test_offering_with_issuer_and_translations(key, issuer, slug, title, Vec::new(), now)
}

/// An active offering with one image and a shop address, so a merged hit's
/// shop fields can be checked.
pub fn sign_offering_with_image(slug: &str, title: &str, now: u64) -> (String, String, String) {
    let key = Identity::generate().unwrap();
    let issuer = substrate::derive_did_key(&key.public_key());
    let intent_id = derive_intent_id(&issuer, IntentKind::Offer, slug).unwrap();
    let mut payload = offering_payload(&issuer, slug, title, Vec::new());
    payload.intent_id = intent_id.clone();
    payload.shop_address = Some("did:key:sShop".to_string());
    payload.images = vec![ImageRef {
        hash: "a".repeat(64),
        media_type: MediaType::Jpeg,
        width: 1200,
        height: 900,
        bytes: 120_000,
        thumb_hash: "b".repeat(64),
        alt: String::new(),
        lang: None,
    }];
    sign_payload(&key, &issuer, intent_id, payload, now)
}

fn sign_test_offering_with_issuer_and_translations(
    key: &Identity,
    issuer: &str,
    slug: &str,
    title: &str,
    translations: Vec<IntentTranslation>,
    now: u64,
) -> (String, String, String) {
    let payload = offering_payload(issuer, slug, title, translations);
    let intent_id = payload.intent_id.clone();
    sign_payload(key, issuer, intent_id, payload, now)
}

/// The offering every helper above starts from.
fn offering_payload(
    issuer: &str,
    slug: &str,
    title: &str,
    translations: Vec<IntentTranslation>,
) -> IntentPayload {
    IntentPayload {
        intent_id: derive_intent_id(issuer, IntentKind::Offer, slug).unwrap(),
        kind: IntentKind::Offer,
        slug: slug.to_string(),
        title: title.to_string(),
        summary: format!("Summary {slug}"),
        lang: LangTag::parse_canonical("en").expect("valid tag"),
        translations,
        categories: vec!["services".to_string()],
        conversation_address: format!("{issuer}#conv"),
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
            payee: "A. Provider".to_string(),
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

/// A signed offering version with chosen categories and one service area,
/// so a client check can tell a stale version from a passing one.
pub fn sign_offering_with_version(
    key: &Identity,
    issuer: &str,
    slug: &str,
    title: &str,
    categories: Vec<String>,
    area: &Area,
    now: u64,
) -> (String, String, String) {
    let mut payload = offering_payload(issuer, slug, title, Vec::new());
    payload.categories = categories;
    payload.location = Some(LocationTerms {
        where_: ServiceLocation::AtGiver,
        service_area: vec![area.clone()],
        address_disclosure: AddressDisclosure::OnAgreement,
    });
    let intent_id = payload.intent_id.clone();
    sign_payload(key, issuer, intent_id, payload, now)
}

pub fn canned_browse_result(
    intent_id: &str,
    record_id: &str,
    envelope: &str,
    now: u64,
) -> BrowseResult {
    BrowseResult {
        intent_id: intent_id.to_string(),
        record_id: record_id.to_string(),
        envelope: envelope.to_string(),
        issued_at_secs: now,
        variant_ids: Vec::new(),
        area_match: AreaMatch::NotQueried,
        thumb: None,
        sources: Vec::new(),
    }
}

pub fn canned_pair(
    member_did: &str,
    issuer_did: &str,
    evidence: MembershipEvidence,
) -> MembershipPair {
    MembershipPair {
        member_did: member_did.to_string(),
        issuer_did: issuer_did.to_string(),
        evidence,
    }
}

pub fn canned_browse_response(
    results: Vec<BrowseResult>,
    memberships: Vec<MembershipPair>,
    truncated: bool,
) -> String {
    let mut output = BrowseOutput {
        results,
        memberships,
        truncated: Truncated { results: truncated, facets: false },
        answered_at_secs: 1000,
        ..Default::default()
    };
    output.facets = Facets::default();
    json!({
        "jsonrpc": "2.0",
        "result": output,
        "id": null
    })
    .to_string()
}

pub fn sign_record(key: &Identity, issuer: &str, draft: RecordDraft, now: u64) -> String {
    let (mut env, bytes) = Envelope::unsigned(draft, issuer.to_string(), None, now).unwrap();
    let sig = z32::encode(&key.sign(&bytes).to_bytes());
    env.attach_signature(sig).unwrap();
    env.to_json().unwrap()
}

pub fn build_max_evidence(
    issuer_key: &Identity,
    issuer_did: &str,
    member_did: &str,
    intent_id: &str,
    now: u64,
) -> MembershipEvidence {
    let mut credentials = Vec::new();
    for i in 0..4 {
        let payload = MembershipCredentialPayload {
            synorg_name: "Guild".to_string(),
            member_did: member_did.to_string(),
            scope: MembershipScope {
                categories: vec!["services".to_string(), format!("cat_{i}")],
                area: vec![],
            },
        };
        let draft = RecordDraft {
            version: MEMBERSHIP_CREDENTIAL_VERSION,
            record_type: RECORD_MEMBERSHIP_CREDENTIAL.to_string(),
            subject: member_did.to_string(),
            payload: serde_json::to_value(&payload).unwrap(),
            expires_at_secs: Some(now + 3600),
            supersedes: None,
        };
        credentials.push(sign_record(issuer_key, issuer_did, draft, now));
    }

    let mut revocations = Vec::new();
    for i in 0..4 {
        let payload = RevocationPayload {
            credential_record_id: format!("did:key:other_cred_{i}"),
            member_did: member_did.to_string(),
            reason: "x".repeat(MAX_REASON_LEN),
        };
        let draft = RecordDraft {
            version: REVOCATION_VERSION,
            record_type: RECORD_REVOCATION.to_string(),
            subject: format!("did:key:other_cred_{i}"),
            payload: serde_json::to_value(&payload).unwrap(),
            expires_at_secs: None,
            supersedes: None,
        };
        revocations.push(sign_record(issuer_key, issuer_did, draft, now));
    }

    let mut decisions = Vec::new();
    for _i in 0..8 {
        let payload = ModerationDecisionPayload {
            action: ModerationAction::Lift,
            member_did: member_did.to_string(),
            scope: ModerationScope::Intent { intent_id: intent_id.to_string() },
            rule: "r".repeat(MAX_RULE_LEN),
            reason: "m".repeat(MAX_REASON_LEN),
            until_secs: None,
        };
        let draft = RecordDraft {
            version: MODERATION_DECISION_VERSION,
            record_type: RECORD_MODERATION_DECISION.to_string(),
            subject: member_did.to_string(),
            payload: serde_json::to_value(&payload).unwrap(),
            expires_at_secs: None,
            supersedes: None,
        };
        decisions.push(sign_record(issuer_key, issuer_did, draft, now));
    }

    MembershipEvidence { credentials, revocations, decisions }
}
