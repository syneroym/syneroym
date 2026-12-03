//! Offering shapes with attribute values and variants, and the taps that name
//! one, for the parity scenarios.

use serde_json::{Value, json};
use syneroym_identity::{Identity, substrate::derive_did_key};
use syneroym_roym_core::{
    intent::{self, IntentKind},
    record::RECORD_INTENT,
    transaction,
};
use syneroym_signed_record::{Envelope, RecordDraft};

use super::{
    fixtures::{inbound_card_with_disclosures, one_rpc, peer_did, sign_as_peer, wall_now},
    helpers::{Harness, did_for_service},
};

/// A fixed-price offering with one attribute value and two variants.
pub(crate) fn variant_offering_params(slug: &str, acceptance: &str, peer_did: &str) -> Value {
    json!({
        "slug": slug,
        "lang": "en",
        "title": "Cotton kurta",
        "summary": "Handloom cotton.",
        "categories": ["clothing"],
        "conversation_address": peer_did,
        "shop_address": did_for_service("catalog"),
        "price": { "currency": "EUR", "model": "fixed", "amount_minor": 3500, "tax_included": true },
        "accepts": [{ "kind": "currency", "methods": ["cash"], "payee": "A. Gardener" }],
        "location": { "where": "at-giver", "address_disclosure": "on-agreement" },
        "relationship": { "open_to": "anyone" },
        "acceptance": acceptance,
        "not_limited": true,
        "instant_cap": 20,
        "deal_terms": {
            "cancellation_terms": { "lang": "en", "text": "Free until 24 hours before" },
            "refund_terms": { "lang": "en", "text": "Full refund" },
            "dispute_path": { "lang": "en", "text": "Write to us first" },
            "quote_valid_secs": 3600
        },
        "attributes": [{ "code": "fabric", "value": "cotton" }],
        "variants": [
            {
                "variant_id": "m",
                "label": { "lang": "en", "text": "Size M" },
                "attributes": [{ "code": "size", "value": "m" }],
                "amount_minor": 3500
            },
            {
                "variant_id": "l",
                "label": { "lang": "en", "text": "Size L" },
                "attributes": [{ "code": "size", "value": "l" }],
                "amount_minor": 3600
            }
        ]
    })
}

/// Signs an as-listed enquiry from `peer` against one offering version, naming
/// `variant`.
fn peer_variant_enquiry(
    peer: &Identity,
    conv: &str,
    intent_id: &str,
    record_id: &str,
    variant: &str,
    now: u64,
) -> (String, String) {
    let peer_did = derive_did_key(&peer.public_key());
    let seq = 1;
    let req_id = transaction::derive_enquiry_id(conv, &peer_did, seq).unwrap();
    let payload = json!({
        "enquiry_id": req_id,
        "conversation": conv,
        "sequence": seq,
        "intent_id": intent_id,
        "as_listed": { "record_id": record_id, "variant": variant, "valid_until_secs": now + 3_600 },
        "data_use_notice": transaction::DEFAULT_DATA_USE_NOTICE,
    });
    let draft = RecordDraft {
        version: transaction::ENQUIRY_VERSION,
        record_type: transaction::RECORD_ENQUIRY.to_string(),
        subject: req_id.clone(),
        payload,
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut env, bytes) = Envelope::unsigned(draft, peer_did, None, now).unwrap();
    let sig = z32::encode(&peer.sign(&bytes).to_bytes());
    env.attach_signature(sig).unwrap();
    (env.record_id().unwrap(), env.to_json().unwrap())
}

/// Creates the offering on both stacks, delivers one as-listed enquiry naming
/// `variant` to each, and returns the two enquiry record ids.
pub(crate) async fn hold_variant_tap(
    h: &Harness,
    peer: &Identity,
    conv: &str,
    intent_id: &str,
    variant: &str,
    now: u64,
) -> (String, String) {
    let peer_did = derive_did_key(&peer.public_key());
    let mut records = Vec::new();
    for (index, wasm) in [true, false].into_iter().enumerate() {
        let got = one_rpc(h, wasm, "intent.get", json!({ "intent_id": intent_id })).await;
        let record_id = got["result"]["record_id"].as_str().expect("intent record id");
        let (enquiry_record, envelope) =
            peer_variant_enquiry(peer, conv, intent_id, record_id, variant, now);
        let card = inbound_card_with_disclosures(
            &format!("m-variant-{index}"),
            conv,
            &peer_did,
            1_000 + index as i64,
            transaction::RECORD_ENQUIRY,
            transaction::ENQUIRY_VERSION,
            &envelope,
            &[],
        );
        h.deliver(wasm, card).await;
        records.push(enquiry_record);
    }
    (records[0].clone(), records[1].clone())
}

/// The envelope of an offering signed by the fixed peer identity. `variants`
/// decides whether it offers any, so the enquiry reasons can be driven.
pub(crate) fn peer_offering_envelope(slug: &str, with_variants: bool) -> String {
    let did = peer_did();
    let intent_id = intent::derive_intent_id(&did, IntentKind::Offer, slug).unwrap();
    let mut payload = json!({
        "intent_id": intent_id,
        "kind": "offer",
        "slug": slug,
        "title": "Peer kurta",
        "summary": "Handloom cotton.",
        "lang": "en",
        "categories": ["clothing"],
        "conversation_address": did,
        "shop_address": "did:key:zPeerShop",
        "status": "active",
        "price": { "currency": "EUR", "model": "fixed", "amount_minor": 3500, "tax_included": true },
        "accepts": [{ "kind": "currency", "methods": ["cash"], "payee": "A. Gardener" }],
        "location": { "where": "at-giver", "address_disclosure": "on-agreement" },
        "relationship": { "open_to": "anyone" },
        "deal_terms": {
            "cancellation_terms": { "lang": "en", "text": "Free until 24 hours before" },
            "refund_terms": { "lang": "en", "text": "Full refund" },
            "dispute_path": { "lang": "en", "text": "Write to us first" },
            "quote_valid_secs": 3600
        }
    });
    if with_variants {
        payload["variants"] = json!([
            { "variant_id": "m", "label": { "lang": "en", "text": "Size M" }, "amount_minor": 3500 }
        ]);
    }
    sign_as_peer(RECORD_INTENT, intent::INTENT_VERSION, &intent_id, payload, None, wall_now())
}
