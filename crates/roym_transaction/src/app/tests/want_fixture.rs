//! Shared helpers for the want bid tests: signed wants, signed bids and cards.

use syneroym_identity::{Identity, substrate};
use syneroym_roym_core::{
    conversation::Direction,
    deal::{CommitmentKind, DealTerms, LocalText, ResourceKind},
    intent::IntentStatus,
    lang::LangTag,
    record::{Envelope, RECORD_QUOTE, RecordDraft},
    testing::sd::{PlainQuote, conceal_quote},
    transaction::{self, Answers, DealRole, QUOTE_VERSION, QuotePayload, RecordVerdict},
};
use z32;

use super::as_listed_fixture::{sign_offering, want_offering};
use crate::app::{CardRow, QUOTES, RecordPointerRow, disclosures, put_bytes, put_row};

pub(crate) fn lang() -> LangTag {
    LangTag::parse_canonical("en").expect("en")
}

pub(crate) fn terms_input(home_exchange: Option<&str>) -> crate::app::quote_ops::DealTermsInput {
    use crate::app::quote_ops::{CommitmentInput, DealTermsInput};
    DealTermsInput {
        currency: "EUR".to_string(),
        home_exchange: home_exchange.map(str::to_string),
        commitments: vec![CommitmentInput {
            giver: DealRole::QuoteAuthor,
            resource_kind: ResourceKind::GoodsOrService,
            kind: CommitmentKind::Fulfilment,
            extension: None,
            after: vec![],
            description: LocalText::plain(lang(), "Fix doors"),
            declared_value_minor: 5_000,
            details: None,
            window: None,
            location: None,
            payee: None,
            payment_methods: None,
            tax_minor: None,
            fees_minor: None,
            eep: None,
        }],
        intent_id: Some("int_bidder_offer".to_string()),
        scope: LocalText::plain(lang(), "Door repair"),
        cancellation_terms: LocalText::plain(lang(), "Standard"),
        refund_terms: LocalText::plain(lang(), "Full refund"),
        dispute_path: LocalText::plain(lang(), "Mediation"),
    }
}

pub(crate) fn signed_want(
    peer: &Identity,
    closes: u64,
    status: IntentStatus,
    now: u64,
) -> (String, String, String) {
    let mut payload = want_offering(now);
    payload.conversation_address = "did:key:zPeerWantConversation".to_string();
    payload.status = status;
    if let Some(want) = payload.want.as_mut() {
        want.closes_at_secs = closes;
        want.window.latest_secs = closes;
    }
    let (envelope, payload) = sign_offering(peer, payload, now);
    let record_id =
        Envelope::from_json(&envelope).expect("want envelope").record_id().expect("want record id");
    (envelope, payload.intent_id, record_id)
}

pub(crate) struct BidSpec<'a> {
    pub(crate) bidder: &'a Identity,
    pub(crate) owner_did: &'a str,
    pub(crate) conversation: &'a str,
    pub(crate) quote_id: &'a str,
    pub(crate) sequence: u32,
    pub(crate) want_intent_id: &'a str,
    pub(crate) want_record_id: &'a str,
    pub(crate) home_exchange: Option<&'a str>,
    pub(crate) expires: u64,
    pub(crate) now: u64,
}

pub(crate) struct SignedBid {
    pub(crate) envelope: String,
    pub(crate) record_id: String,
    pub(crate) payload: QuotePayload,
    pub(crate) disclosures: Vec<String>,
    pub(crate) verdict: RecordVerdict<QuotePayload>,
}

pub(crate) fn sign_bid(spec: &BidSpec<'_>) -> SignedBid {
    sign_bid_in_category(spec, None)
}

/// The same, naming a category in the signed terms.
pub(crate) fn sign_bid_in_category(spec: &BidSpec<'_>, category: Option<&str>) -> SignedBid {
    let issuer = substrate::derive_did_key(&spec.bidder.public_key());
    let mut terms: DealTerms = terms_input(spec.home_exchange).into_deal_terms(spec.expires);
    terms.category = category.map(str::to_string);
    let plain = PlainQuote {
        quote_id: spec.quote_id.to_string(),
        conversation: spec.conversation.to_string(),
        sequence: spec.sequence,
        answers: Answers::Want {
            intent_id: spec.want_intent_id.to_string(),
            record_id: spec.want_record_id.to_string(),
        },
        counterparty_did: spec.owner_did.to_string(),
        terms,
    };
    let (payload, disclosures) = conceal_quote(plain, spec.now);
    let draft = RecordDraft {
        version: QUOTE_VERSION,
        record_type: RECORD_QUOTE.to_string(),
        subject: spec.quote_id.to_string(),
        payload: serde_json::to_value(&payload).expect("payload"),
        expires_at_secs: Some(spec.expires),
        supersedes: None,
    };
    let (mut env, bytes) = Envelope::unsigned(draft, issuer, None, spec.now).expect("unsigned bid");
    env.attach_signature(z32::encode(&spec.bidder.sign(&bytes).to_bytes())).expect("signature");
    let envelope = env.to_json().expect("envelope json");
    let verdict = transaction::verify_quote(&envelope, spec.now);
    assert!(verdict.verified, "{:?}", verdict.reason);
    let record_id = verdict.record_id.clone().expect("bid record id");
    SignedBid { envelope, record_id, payload, disclosures, verdict }
}

pub(crate) fn card_row(message_id: &str, conversation: &str, now: u64) -> CardRow {
    CardRow {
        message_id: message_id.to_string(),
        conversation: conversation.to_string(),
        direction: Direction::Incoming,
        sender_timestamp_ms: (now * 1000) as i64,
        card_type: "quote".to_string(),
        version: QUOTE_VERSION,
        known: true,
        verified: false,
        expired: false,
        repeat: false,
        reason: None,
        issuer: None,
        record_id: None,
        revocation_status: None,
        data: None,
        stored_at_secs: now,
        declined: None,
        deal_state: None,
        version_count: None,
        agreement_payee: None,
        agreement_payment_methods: Vec::new(),
    }
}

pub(crate) async fn store_bid_records(
    host: &syneroym_roym_core::testing::TestHost,
    bid: &SignedBid,
    spec: &BidSpec<'_>,
) {
    put_bytes(host, crate::app::QUOTE_HISTORY, &bid.record_id, bid.envelope.as_bytes())
        .await
        .expect("quote history");
    disclosures::store(host, &bid.record_id, RECORD_QUOTE, &bid.disclosures, spec.now)
        .await
        .expect("disclosures");
}

pub(crate) fn pointer_for_bid(
    bid: &SignedBid,
    spec: &BidSpec<'_>,
    updated_at_secs: u64,
) -> RecordPointerRow {
    RecordPointerRow {
        envelope: bid.envelope.clone(),
        record_id: bid.record_id.clone(),
        id: spec.quote_id.to_string(),
        conversation: spec.conversation.to_string(),
        sequence: spec.sequence,
        issuer: substrate::derive_did_key(&spec.bidder.public_key()),
        mine: false,
        updated_at_secs,
        version_count: 1,
        issued_at_secs: spec.now,
        request_record_id: None,
        want_intent_id: Some(spec.want_intent_id.to_string()),
        counterparty_did: Some(spec.owner_did.to_string()),
        declined_at_secs: None,
        decline_note: None,
        formed_as: None,
        price_check: None,
        checks: None,
    }
}

pub(crate) async fn seed_bid_pointer(
    host: &syneroym_roym_core::testing::TestHost,
    bid: &SignedBid,
    spec: &BidSpec<'_>,
    updated_at_secs: u64,
    declined_at_secs: Option<u64>,
) {
    store_bid_records(host, bid, spec).await;
    let mut pointer = pointer_for_bid(bid, spec, updated_at_secs);
    pointer.declined_at_secs = declined_at_secs;
    put_row(host, QUOTES, spec.quote_id, &pointer).await.expect("pointer row");
}

pub(crate) fn intent_get_result(
    envelope: &str,
    record_id: &str,
    intent_id: &str,
    kind: &str,
    status: &str,
    updated_at_secs: u64,
) -> String {
    serde_json::json!({
        "result": {
            "envelope": envelope,
            "record_id": record_id,
            "intent_id": intent_id,
            "kind": kind,
            "status": status,
            "updated_at_secs": updated_at_secs,
        }
    })
    .to_string()
}

pub(crate) fn emit_catalog_get_stub(
    host: &syneroym_roym_core::testing::TestHost,
    envelope: String,
    record_id: String,
    intent_id: String,
    status: String,
    now: u64,
) {
    host.on_call("catalog", "intent.get", move |_params| {
        Ok(intent_get_result(&envelope, &record_id, &intent_id, "want", &status, now))
    });
}

pub(crate) fn stub_catalog_missing(host: &syneroym_roym_core::testing::TestHost) {
    host.on_call("catalog", "intent.get", |_params| Ok(r#"{"result": null}"#.to_string()));
}

pub(crate) fn stub_catalog_transport_error(host: &syneroym_roym_core::testing::TestHost) {
    host.on_call("catalog", "intent.get", |_params| {
        Err(syneroym_app_host::types::proxy::ProxyError::Transport("offline".to_string()))
    });
}
