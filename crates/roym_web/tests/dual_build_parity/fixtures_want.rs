//! Helpers for the want and bid parity scenarios.

use serde_json::Value;
use syneroym_roym_core::{
    deal::DealTerms,
    record::{Envelope, RECORD_QUOTE, RecordDraft},
    testing::sd::{PlainQuote, conceal_quote},
    transaction::{self, Answers, QUOTE_VERSION},
};

use super::{fixtures::*, helpers::*};

/// Creates one want owned by this node on both builds and returns its
/// `(intent_id, envelope, record_id)`.
pub(crate) async fn create_want(
    h: &Harness,
    slug: &str,
    title: &str,
    now: u64,
) -> (String, String, String) {
    let params = want_params(slug, title, now);
    let (sw, sn) = both_rpc(h, "intent.set", params).await;
    assert_eq!(stripped(&sw), stripped(&sn));
    assert!(sw["result"]["intent_id"].is_string(), "intent.set want: {sw}");
    let intent_id = sw["result"]["intent_id"].as_str().unwrap().to_string();
    let (gw, gn) = both_rpc(h, "intent.get", serde_json::json!({ "intent_id": intent_id })).await;
    assert_eq!(stripped(&gw), stripped(&gn));
    let envelope = gw["result"]["envelope"].as_str().unwrap().to_string();
    let record_id = gw["result"]["record_id"].as_str().unwrap().to_string();
    (intent_id, envelope, record_id)
}

pub(crate) struct PeerBid<'a> {
    pub(crate) conversation: &'a str,
    pub(crate) sequence: u32,
    pub(crate) want_intent_id: &'a str,
    pub(crate) want_record_id: &'a str,
    pub(crate) terms: Value,
    pub(crate) issued_at: u64,
    pub(crate) expires: u64,
    pub(crate) supersedes: Option<String>,
}

pub(crate) struct SignedBidCard {
    pub(crate) quote_id: String,
    pub(crate) record_id: String,
    pub(crate) envelope: String,
    pub(crate) disclosures: Vec<String>,
}

pub(crate) fn peer_want_quote(spec: &PeerBid<'_>) -> SignedBidCard {
    let peer = peer_identity();
    let quote_id =
        transaction::derive_quote_id(spec.conversation, &peer_did(), spec.sequence).unwrap();
    let mut terms_val = spec.terms.clone();
    terms_val["quote_expires_at_secs"] = serde_json::json!(spec.expires);
    if let Some(arr) = terms_val["commitments"].as_array_mut() {
        for (i, c) in arr.iter_mut().enumerate() {
            c["commitment_id"] = serde_json::json!(syneroym_roym_core::deal::commitment_id(i));
        }
    }
    let terms: DealTerms = serde_json::from_value(terms_val).expect("bid terms");
    let plain = PlainQuote {
        quote_id: quote_id.clone(),
        conversation: spec.conversation.to_string(),
        sequence: spec.sequence,
        answers: Answers::Want {
            intent_id: spec.want_intent_id.to_string(),
            record_id: spec.want_record_id.to_string(),
        },
        counterparty_did: owner_did(),
        terms,
    };
    let (payload, disclosures) = conceal_quote(plain, spec.sequence as u64 + spec.issued_at);
    let draft = RecordDraft {
        version: QUOTE_VERSION,
        record_type: RECORD_QUOTE.to_string(),
        subject: quote_id.clone(),
        payload: serde_json::to_value(&payload).expect("payload"),
        expires_at_secs: Some(spec.expires),
        supersedes: spec.supersedes.clone(),
    };
    let (mut env, bytes) = Envelope::unsigned(draft, peer_did(), None, spec.issued_at).unwrap();
    let sig = z32::encode(&peer.sign(&bytes).to_bytes());
    env.attach_signature(sig).unwrap();
    let envelope = env.to_json().unwrap();
    let record_id = env.record_id().unwrap();
    SignedBidCard { quote_id, record_id, envelope, disclosures }
}

pub(crate) async fn deliver_bid_card(
    h: &Harness,
    message_id: &str,
    conversation: &str,
    card: &SignedBidCard,
) {
    deliver_peer_card_with_disclosures(
        h,
        message_id,
        conversation,
        &peer_did(),
        transaction::RECORD_QUOTE,
        transaction::QUOTE_VERSION,
        &card.envelope,
        &card.disclosures,
    )
    .await;
}

pub(crate) async fn sync_conversation(h: &Harness, conversation: &str) -> (Value, Value) {
    let (sw, sn) = both_rpc(
        h,
        "transaction.sync",
        serde_json::json!({ "conversation": conversation, "full": true }),
    )
    .await;
    assert_eq!(stripped(&sw), stripped(&sn), "transaction.sync parity");
    assert!(sw.get("error").is_none(), "transaction.sync wasm: {sw}");
    assert!(sn.get("error").is_none(), "transaction.sync native: {sn}");
    (sw, sn)
}

pub(crate) fn want_bid_terms(home_exchange: Option<&str>) -> Value {
    let mut terms = sample_quote_terms();
    if let Some(home) = home_exchange {
        terms["home_exchange"] = serde_json::json!(home);
    }
    terms
}

pub(crate) fn want_bid_terms_with_eep_give() -> Value {
    serde_json::json!({
        "currency": "EUR",
        "commitments": [
            {
                "giver": "quote-author", "resource_kind": "goods-or-service", "kind": "fulfilment",
                "after": [], "description": { "lang": "en", "text": "Rice" },
                "declared_value_minor": 50000
            },
            {
                "giver": "counterparty", "resource_kind": "eep", "kind": "eep-issue",
                "after": [], "description": { "lang": "en", "text": "EEP" },
                "declared_value_minor": 50000,
                "eep": {
                    "face_value_minor": 50000,
                    "expires_in_secs": 365 * 24 * 60 * 60,
                    "transferable": true
                }
            }
        ],
        "scope": { "lang": "en", "text": "Rice" },
        "cancellation_terms": { "lang": "en", "text": "Cancel 24h prior for full refund" },
        "refund_terms": { "lang": "en", "text": "Full refund if unsatisfactory" },
        "dispute_path": { "lang": "en", "text": "Contact disputes@example.com" }
    })
}
