//! Dual-build parity tests for transaction driving and as-listed agreements.

use std::time::{Duration, Instant};

use serde_json::{Value, json};
use syneroym_identity::{Identity, substrate::derive_did_key};
use syneroym_roym_core::transaction;
use syneroym_signed_record::{Envelope, RecordDraft};

use super::{fixtures::*, helpers::*};

#[tokio::test]
async fn scenario_252_transaction_drive_with_two_changed_conversations() {
    let h = harness().await;
    enrol_signing(&h, "conversation").await;
    enrol_signing(&h, "transaction").await;

    // Initial drive to register collections and capture the baseline event cursor.
    both_rpc(&h, "transaction.drive", json!({})).await;

    let peer1 = Identity::from_bytes(&[11; 32]);
    let peer2 = Identity::from_bytes(&[12; 32]);

    let peer1_did = derive_did_key(&peer1.public_key());
    let peer2_did = derive_did_key(&peer2.public_key());

    let conv1 = open_conv(&h, &peer1_did).await;
    let conv2 = open_conv(&h, &peer2_did).await;

    let (_, _, req1) = peer_signed_request_with_identity(&peer1, &conv1, 1, 1_000_000);
    let (_, _, req2) = peer_signed_request_with_identity(&peer2, &conv2, 1, 1_000_000);

    deliver_peer_card(
        &h,
        "m-req-1",
        &conv1,
        &peer1_did,
        transaction::RECORD_ENQUIRY,
        transaction::ENQUIRY_VERSION,
        &req1,
    )
    .await;

    deliver_peer_card(
        &h,
        "m-req-2",
        &conv2,
        &peer2_did,
        transaction::RECORD_ENQUIRY,
        transaction::ENQUIRY_VERSION,
        &req2,
    )
    .await;

    let (w, n) = both_rpc(&h, "transaction.drive", json!({})).await;
    assert_eq!(w["result"]["synced"], 2, "wasm synced: {w}");
    assert_eq!(n["result"]["synced"], 2, "native synced: {n}");
    assert_eq!(w["result"]["pending"], 0);
    assert_eq!(n["result"]["pending"], 0);
    assert_eq!(w["result"]["again"], false);
    assert_eq!(n["result"]["again"], false);

    let (tw1, tn1) = both_rpc(&h, "transaction.thread", json!({ "conversation": conv1 })).await;
    let (tw2, tn2) = both_rpc(&h, "transaction.thread", json!({ "conversation": conv2 })).await;
    assert_eq!(tw1["result"]["cards"].as_array().unwrap().len(), 1);
    assert_eq!(tn1["result"]["cards"].as_array().unwrap().len(), 1);
    assert_eq!(tw2["result"]["cards"].as_array().unwrap().len(), 1);
    assert_eq!(tn2["result"]["cards"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn scenario_stop_rule_measurement_200_agreements_8_conversations() {
    let h = harness().await;
    enrol_signing(&h, "conversation").await;
    enrol_signing(&h, "transaction").await;

    // Initial drive ensures collections exist before seeding agreements
    both_rpc(&h, "transaction.drive", json!({})).await;

    for i in 0..200 {
        let agr_id = format!("rec_agr_{i}");
        let row = json!({
            "quote_record_id": agr_id,
            "quote_id": format!("q_{i}"),
            "conversation": format!("conv_unrelated_{i}"),
            "counterparty_did": peer_did(),
            "quote_author_did": h.owner_did,
            "terms": sample_quote_terms(),
            "state": "agreed",
            "seq": 1,
            "commitments": [],
            "updated_at_secs": 1_000_000,
        });
        seed_row(&h, true, "transaction", "agreements", &agr_id, row.clone()).await;
        seed_row(&h, false, "transaction", "agreements", &agr_id, row).await;
    }

    for i in 0..8 {
        let peer = Identity::from_bytes(&[20 + i as u8; 32]);
        let peer_did = derive_did_key(&peer.public_key());
        let conv = open_conv(&h, &peer_did).await;
        let (_, _, req) = peer_signed_request_with_identity(&peer, &conv, 1, 1_000_000);
        deliver_peer_card(
            &h,
            &format!("m-card-{i}"),
            &conv,
            &peer_did,
            transaction::RECORD_ENQUIRY,
            transaction::ENQUIRY_VERSION,
            &req,
        )
        .await;
    }

    let t0 = Instant::now();
    let (w, n) = both_rpc(&h, "transaction.drive", json!({})).await;
    let elapsed = t0.elapsed();

    eprintln!(
        "STOP_RULE_MEASUREMENT: transaction.drive took {} ms (elapsed: {:?})",
        elapsed.as_millis(),
        elapsed
    );

    assert_eq!(w["result"]["synced"], 8, "wasm synced: {w}");
    assert_eq!(n["result"]["synced"], 8, "native synced: {n}");
    assert!(elapsed < Duration::from_secs(2), "stop rule: must run under 2s, took {:?}", elapsed);
}

/// Signs an offering owned by `key` whose conversation address is the peer's
/// own DID, so a direct conversation to that peer matches it.
fn peer_offering(key: &Identity, peer_did: &str, model: &str, now: u64) -> (String, String) {
    use syneroym_roym_core::{
        deal::LocalText,
        intent::{
            self, AcceptEntry, AddressDisclosure, IntentKind, IntentPayload, IntentStatus,
            LocationTerms, OfferingDealTerms, OpenTo, PaymentModel, Price, RelationshipTerms,
            ServiceLocation,
        },
        lang::LangTag,
        record::{Envelope, RECORD_INTENT, RecordDraft},
    };

    let issuer = derive_did_key(&key.public_key());
    let intent_id =
        intent::derive_intent_id(&issuer, IntentKind::Offer, "peer-hedges").expect("intent id");
    let text = |body: &str| LocalText::plain(LangTag::parse_canonical("en").expect("lang"), body);
    let payload = IntentPayload {
        intent_id: intent_id.clone(),
        kind: IntentKind::Offer,
        slug: "peer-hedges".to_string(),
        title: "Peer hedges".to_string(),
        summary: "Neat hedges.".to_string(),
        lang: LangTag::parse_canonical("en").expect("lang"),
        translations: Vec::new(),
        categories: vec!["gardening".to_string()],
        conversation_address: peer_did.to_string(),
        shop_address: None,
        inbox_address: None,
        status: IntentStatus::Active,
        extension: None,
        booking: None,
        price: Some(Price {
            currency: "EUR".to_string(),
            model: match model {
                "fixed" => PaymentModel::Fixed,
                _ => PaymentModel::PerHour,
            },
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
        acceptance: syneroym_roym_core::intent::Acceptance::ConfirmFirst,
        not_limited: true,
        instant_cap: syneroym_roym_core::intent::DEFAULT_INSTANT_CAP,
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
        service_record: None,
        want: None,
    };
    let draft = RecordDraft {
        version: intent::INTENT_VERSION,
        record_type: RECORD_INTENT.to_string(),
        subject: intent_id.clone(),
        payload: serde_json::to_value(&payload).expect("payload"),
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut env, bytes) = Envelope::unsigned(draft, issuer, None, now).expect("envelope");
    let sig = z32::encode(&key.sign(&bytes).to_bytes());
    env.attach_signature(sig).expect("signature");
    (env.to_json().expect("json"), intent_id)
}

#[tokio::test]
async fn scenario_256_enquiry_set_as_listed_not_complete_parity() {
    let h = harness().await;
    enrol_signing(&h, "transaction").await;
    let now = 1_000_000;
    let peer = Identity::from_bytes(&[31; 32]);
    let peer_did = derive_did_key(&peer.public_key());
    let conv = open_conv(&h, &peer_did).await;
    let (envelope, _) = peer_offering(&peer, &peer_did, "per-hour", now);

    let params = json!({
        "conversation": conv,
        "as_listed": {
            "envelope": envelope,
            "valid_for_secs": 3600,
            "viewed_lang": "en",
            "viewed_via_mt": false
        },
        "data_use_notice": "This data stays on the two nodes."
    });
    let (w, n) = both_rpc(&h, "enquiry.set", params).await;
    assert_eq!(w, n, "both builds must refuse the same way");
    assert_eq!(w["error"]["data"]["code"], "as-listed-not-complete", "{w}");
    assert_eq!(w["error"]["data"]["reason"], "price-not-fixed", "{w}");
}

#[tokio::test]
async fn scenario_259_deal_as_listed_status_parity() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    enrol_signing(&h, "transaction").await;
    let mut params = full_offering_params("as-listed-status", "Hedge trimming");
    params["acceptance"] = json!("instant");
    params["not_limited"] = json!(true);
    params["instant_cap"] = json!(3);
    params["deal_terms"] = json!({
        "cancellation_terms": { "lang": "en", "text": "Free until 24 hours before" },
        "refund_terms": { "lang": "en", "text": "Full refund" },
        "dispute_path": { "lang": "en", "text": "Write to us first" },
        "quote_valid_secs": 3600
    });
    let (set, _) = both_rpc(&h, "intent.set", params).await;
    let intent_id = set["result"]["intent_id"].as_str().expect("intent id").to_string();

    let (w, n) = both_rpc(&h, "deal.as-listed-status", json!({ "intent_id": intent_id })).await;
    assert_eq!(w, n);
    assert_eq!(w["result"]["acceptance"], "instant", "{w}");
    assert_eq!(w["result"]["instant_cap"], 3);
    assert_eq!(w["result"]["signing_ready"], true);
    assert_eq!(w["result"]["open_instant"], json!([]));
    assert_eq!(w["result"]["in_flight_instant"], 0);
}

/// An offering both nodes can agree as listed: no reserve hook, a fixed price,
/// and the deal texts the tap shows.
pub(super) fn as_listed_offering_params(slug: &str, acceptance: &str, peer_did: &str) -> Value {
    json!({
        "slug": slug,
        "lang": "en",
        "title": "Hedge trimming",
        "summary": "Neat hedges.",
        "categories": ["gardening"],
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
        }
    })
}

/// Signs an as-listed enquiry from `peer` against one offering version.
fn peer_as_listed_enquiry(
    peer: &Identity,
    conv: &str,
    seq: u32,
    intent_id: &str,
    record_id: &str,
    valid_until_secs: u64,
    issued_at: u64,
) -> (String, String) {
    let peer_did = derive_did_key(&peer.public_key());
    let req_id = transaction::derive_enquiry_id(conv, &peer_did, seq).unwrap();
    let payload = json!({
        "enquiry_id": req_id,
        "conversation": conv,
        "sequence": seq,
        "intent_id": intent_id,
        "as_listed": { "record_id": record_id, "valid_until_secs": valid_until_secs },
        "data_use_notice": transaction::DEFAULT_DATA_USE_NOTICE,
    });
    let draft = RecordDraft {
        version: transaction::ENQUIRY_VERSION,
        record_type: transaction::RECORD_ENQUIRY.to_string(),
        subject: req_id,
        payload,
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut env, bytes) = Envelope::unsigned(draft, peer_did, None, issued_at).unwrap();
    let sig = z32::encode(&peer.sign(&bytes).to_bytes());
    env.attach_signature(sig).unwrap();
    let env_json = env.to_json().unwrap();
    (env.record_id().unwrap(), env_json)
}

fn thread_has_quote(thread: &Value) -> bool {
    thread["result"]["cards"]
        .as_array()
        .is_some_and(|cards| cards.iter().any(|c| c["card_type"] == "quote"))
}

/// Creates the offering on both stacks, delivers one as-listed enquiry to each,
/// and returns the two enquiry record ids.
pub(super) async fn hold_as_listed_tap(
    h: &Harness,
    peer: &Identity,
    conv: &str,
    intent_id: &str,
    now: u64,
) -> (String, String) {
    let peer_did = derive_did_key(&peer.public_key());
    let mut records = Vec::new();
    for (index, wasm) in [true, false].into_iter().enumerate() {
        let got = one_rpc(h, wasm, "intent.get", json!({ "intent_id": intent_id })).await;
        let record_id = got["result"]["record_id"].as_str().expect("intent record id");
        let (enquiry_record, envelope) =
            peer_as_listed_enquiry(peer, conv, 1, intent_id, record_id, now + 3_600, now);
        let card = inbound_card_with_disclosures(
            &format!("m-253-{index}"),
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

#[tokio::test]
async fn scenario_253_the_driver_answers_an_as_listed_enquiry_parity() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    enrol_signing(&h, "conversation").await;
    enrol_signing(&h, "transaction").await;

    let peer = Identity::from_bytes(&[41; 32]);
    let peer_did = derive_did_key(&peer.public_key());
    let conv = open_conv(&h, &peer_did).await;
    let now = wall_now();
    let (set, _) = both_rpc(
        &h,
        "intent.set",
        as_listed_offering_params("as-listed-driver", "instant", &peer_did),
    )
    .await;
    let intent_id = set["result"]["intent_id"].as_str().expect("intent id").to_string();
    hold_as_listed_tap(&h, &peer, &conv, &intent_id, now).await;

    let w = one_rpc(&h, true, "transaction.drive", json!({})).await;
    let n = one_rpc(&h, false, "transaction.drive", json!({})).await;
    assert_eq!(w["result"]["synced"], 1, "{w}");
    assert_eq!(n["result"]["synced"], 1, "{n}");

    let tw = one_rpc(&h, true, "transaction.thread", json!({ "conversation": conv })).await;
    let tn = one_rpc(&h, false, "transaction.thread", json!({ "conversation": conv })).await;
    assert!(thread_has_quote(&tw), "{tw}");
    assert!(thread_has_quote(&tn), "{tn}");

    let qw = one_rpc(&h, true, "quote.list", json!({})).await;
    let qn = one_rpc(&h, false, "quote.list", json!({})).await;
    assert_eq!(qw["result"]["quotes"].as_array().map(Vec::len), Some(1), "{qw}");
    assert_eq!(qn["result"]["quotes"].as_array().map(Vec::len), Some(1), "{qn}");
}

#[tokio::test]
async fn scenario_254_quote_from_offering_answers_a_confirm_first_tap_parity() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    enrol_signing(&h, "conversation").await;
    enrol_signing(&h, "transaction").await;

    let peer = Identity::from_bytes(&[43; 32]);
    let peer_did = derive_did_key(&peer.public_key());
    let conv = open_conv(&h, &peer_did).await;
    let now = wall_now();
    let (set, _) = both_rpc(
        &h,
        "intent.set",
        as_listed_offering_params("as-listed-confirm", "confirm-first", &peer_did),
    )
    .await;
    let intent_id = set["result"]["intent_id"].as_str().expect("intent id").to_string();
    let (wasm_enquiry, native_enquiry) =
        hold_as_listed_tap(&h, &peer, &conv, &intent_id, now).await;

    one_rpc(&h, true, "transaction.drive", json!({})).await;
    one_rpc(&h, false, "transaction.drive", json!({})).await;
    let tw = one_rpc(&h, true, "transaction.thread", json!({ "conversation": conv })).await;
    let tn = one_rpc(&h, false, "transaction.thread", json!({ "conversation": conv })).await;
    assert!(!thread_has_quote(&tw), "confirm-first waits: {tw}");
    assert!(!thread_has_quote(&tn), "confirm-first waits: {tn}");

    let aw = one_rpc(&h, true, "quote.from-offering", json!({ "enquiry_record_id": wasm_enquiry }))
        .await;
    let an =
        one_rpc(&h, false, "quote.from-offering", json!({ "enquiry_record_id": native_enquiry }))
            .await;
    assert!(aw["result"]["quote_id"].is_string(), "{aw}");
    assert!(an["result"]["quote_id"].is_string(), "{an}");

    let tw = one_rpc(&h, true, "transaction.thread", json!({ "conversation": conv })).await;
    let tn = one_rpc(&h, false, "transaction.thread", json!({ "conversation": conv })).await;
    assert!(thread_has_quote(&tw), "{tw}");
    assert!(thread_has_quote(&tn), "{tn}");
}
