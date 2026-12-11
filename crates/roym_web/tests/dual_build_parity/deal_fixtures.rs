use serde_json::{Value, json};
use syneroym_data_db::host_store::RecordWriteValue;
use syneroym_roym_core::{
    card,
    deal::{self, Answers, DealTerms, SettlementRole},
    fulfilment, payment, progress, record,
    testing::sd::{
        PlainFulfilment, PlainPaymentAck, PlainQuote, conceal_fulfilment, conceal_payment_ack,
        conceal_quote,
    },
    transaction,
};
use syneroym_signed_record::{Envelope, RecordDraft};

use super::{fixtures::*, helpers::*};

pub(crate) async fn setup_peer_request(h: &Harness, conv: &str) -> (String, String) {
    let (req_id, req_env) = peer_signed_request(conv, 1, 1_000_000);
    deliver_peer_card(
        h,
        &format!("m-req-{req_id}"),
        conv,
        &peer_did(),
        transaction::RECORD_ENQUIRY,
        transaction::ENQUIRY_VERSION,
        &req_env,
    )
    .await;
    both_rpc(h, "transaction.sync", json!({ "conversation": conv, "full": true })).await;
    (req_id, req_env)
}

pub(crate) async fn setup_active_agreement(
    h: &Harness,
    conv: &str,
    timing: &str,
) -> (String, Value) {
    let (req_rec_id, _req_env) = setup_peer_request(h, conv).await;
    let mut q_params = valid_quote_params(conv, &req_rec_id);
    if timing == "before-work" {
        q_params["terms"]["commitments"][0]["after"] = json!(["c2"]);
        q_params["terms"]["commitments"][1]["after"] = json!([]);
    } else {
        q_params["terms"]["commitments"][0]["after"] = json!([]);
        q_params["terms"]["commitments"][1]["after"] = json!(["c1"]);
    }
    let (qw, qn) = both_rpc(h, "quote.set", q_params).await;
    assert_eq!(
        qw["result"]["record_id"], qn["result"]["record_id"],
        "quote.set record_id parity failed: qw: {qw}, qn: {qn}"
    );
    let quote_rec_id = qw["result"]["record_id"].as_str().unwrap().to_string();
    let quote_id = qw["result"]["quote_id"].as_str().unwrap().to_string();

    let (get_q, _) = both_rpc(h, "quote.get", json!({ "quote_id": quote_id })).await;
    let quote_env = Envelope::from_json(get_q["result"]["envelope"].as_str().unwrap()).unwrap();
    let terms = quote_env.payload["terms"].clone();

    let (agr_id, agr_env) = peer_counterparty_receipt(
        conv,
        &quote_rec_id,
        &peer_did(),
        &owner_did(),
        terms.clone(),
        1_001_000,
    );
    deliver_peer_card(
        h,
        &format!("m-agr-{agr_id}"),
        conv,
        &peer_did(),
        transaction::RECORD_AGREEMENT_RECEIPT,
        transaction::AGREEMENT_RECEIPT_VERSION,
        &agr_env,
    )
    .await;
    both_rpc(h, "transaction.sync", json!({ "conversation": conv, "full": true })).await;

    (quote_rec_id, terms)
}

#[allow(dead_code)]
pub(crate) async fn setup_active_agreement_native(
    h: &Harness,
    conv: &str,
    timing: &str,
) -> (String, Value) {
    let (req_rec_id, req_env) = peer_signed_request(conv, 1, 1_000_000);
    let card_msg = inbound_card(
        &format!("m-req-{req_rec_id}"),
        conv,
        &peer_did(),
        1_000,
        transaction::RECORD_ENQUIRY,
        transaction::ENQUIRY_VERSION,
        &req_env,
    );
    h.deliver(false, card_msg).await;
    one_rpc(h, false, "transaction.sync", json!({ "conversation": conv, "full": true })).await;

    let mut q_params = valid_quote_params(conv, &req_rec_id);
    if timing == "before-work" {
        q_params["terms"]["commitments"][0]["after"] = json!(["c2"]);
        q_params["terms"]["commitments"][1]["after"] = json!([]);
    } else {
        q_params["terms"]["commitments"][0]["after"] = json!([]);
        q_params["terms"]["commitments"][1]["after"] = json!(["c1"]);
    }
    let qn = one_rpc(h, false, "quote.set", q_params).await;
    let quote_rec_id = qn["result"]["record_id"].as_str().unwrap().to_string();
    let quote_id = qn["result"]["quote_id"].as_str().unwrap().to_string();

    let get_q = one_rpc(h, false, "quote.get", json!({ "quote_id": quote_id })).await;
    let quote_env = Envelope::from_json(get_q["result"]["envelope"].as_str().unwrap()).unwrap();
    let terms = quote_env.payload["terms"].clone();

    let (agr_id, agr_env) = peer_counterparty_receipt(
        conv,
        &quote_rec_id,
        &peer_did(),
        &owner_did(),
        terms.clone(),
        1_001_000,
    );
    let agr_msg = inbound_card(
        &format!("m-agr-{agr_id}"),
        conv,
        &peer_did(),
        1_000,
        transaction::RECORD_AGREEMENT_RECEIPT,
        transaction::AGREEMENT_RECEIPT_VERSION,
        &agr_env,
    );
    h.deliver(false, agr_msg).await;
    one_rpc(h, false, "transaction.sync", json!({ "conversation": conv, "full": true })).await;

    (quote_rec_id, terms)
}

pub(crate) async fn setup_offering_with_slot(
    h: &Harness,
    slug: &str,
    start: u64,
    end: u64,
    cap: u32,
) -> (String, String) {
    enrol_signing(h, "catalog").await;
    let (set, _) = both_rpc(h, "intent.set", full_offering_params(slug, "Fence Repair")).await;
    let intent_id = set["result"]["intent_id"].as_str().unwrap().to_string();

    let slots = json!([{ "start_secs": start, "end_secs": end, "capacity": cap }]);
    let (w, _) =
        both_rpc(h, "availability.set", json!({ "intent_id": intent_id, "slots": slots })).await;
    let slot_id = w["result"]["slot_ids"][0].as_str().unwrap().to_string();
    (intent_id, slot_id)
}

#[allow(dead_code)]
pub(crate) async fn setup_author_slot_quote_accepted_by_peer(
    h: &Harness,
    conv: &str,
    offering_name: &str,
) -> String {
    setup_slot_quote_accepted_by_peer(h, conv, offering_name, "quote-author").await
}

/// Like [`setup_author_slot_quote_accepted_by_peer`], with the slot given by
/// `slot_giver` (`"quote-author"` or `"counterparty"`).
pub(crate) async fn setup_slot_quote_accepted_by_peer(
    h: &Harness,
    conv: &str,
    offering_name: &str,
    slot_giver: &str,
) -> String {
    let start = wall_now() + 1_000_000;
    let end = start + 3600;
    let (intent_id, slot_id) = setup_offering_with_slot(h, offering_name, start, end, 1).await;
    let (peer_req_id, _) = setup_peer_request(h, conv).await;
    let mut q_slot_params = valid_quote_params(conv, &peer_req_id);
    q_slot_params["terms"]["intent_id"] = json!(intent_id);
    let c0 = &mut q_slot_params["terms"]["commitments"][0];
    c0["giver"] = json!(slot_giver);
    c0["resource_kind"] = json!("service-in-slot");
    c0["kind"] = json!("fulfilment");
    c0["extension"] = json!({ "id": "scheduling", "version": 1 });
    c0["details"] = json!({
        "extension": "scheduling",
        "schema": "scheduling/slot@1",
        "data": { "slot_id": slot_id, "intent_id": intent_id },
        "extra": []
    });
    c0["window"] = json!({ "earliest_secs": start, "latest_secs": end });
    let (_, q_slot_set_nat) = both_rpc(h, "quote.set", q_slot_params).await;
    let q_slot_rec_id = q_slot_set_nat["result"]["record_id"].as_str().unwrap().to_string();

    let (_, get_q_slot_nat) = both_rpc(
        h,
        "quote.get",
        json!({ "quote_id": q_slot_set_nat["result"]["quote_id"].as_str().unwrap() }),
    )
    .await;
    let env_slot =
        Envelope::from_json(get_q_slot_nat["result"]["envelope"].as_str().unwrap()).unwrap();
    let (agr_id, agr_env) = peer_counterparty_receipt(
        conv,
        &q_slot_rec_id,
        &peer_did(),
        &owner_did(),
        env_slot.payload["terms"].clone(),
        1_001_000,
    );
    deliver_peer_card(
        h,
        &format!("m-agr-{agr_id}"),
        conv,
        &peer_did(),
        transaction::RECORD_AGREEMENT_RECEIPT,
        transaction::AGREEMENT_RECEIPT_VERSION,
        &agr_env,
    )
    .await;
    both_rpc(h, "transaction.sync", json!({ "conversation": conv, "full": true })).await;

    q_slot_rec_id
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn inbound_card_with_disclosures(
    id: &str,
    conversation: &str,
    author: &str,
    ts: i64,
    card_type: &str,
    version: u32,
    envelope: &str,
    disclosures: &[String],
) -> syneroym_rpc::ConversationMessage {
    let body = card::card_body(card_type, version, envelope, disclosures).unwrap();
    let mut msg = inbound(id, conversation, author, ts, &body);
    msg.content_type = card::CARD_CONTENT_TYPE.to_string();
    msg
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn deliver_peer_card_with_disclosures(
    h: &Harness,
    msg_id: &str,
    conv: &str,
    sender_did: &str,
    record_type: &str,
    version: u32,
    env_json: &str,
    disclosures: &[String],
) {
    use std::sync::atomic::{AtomicI64, Ordering};
    static TS: AtomicI64 = AtomicI64::new(1_000);
    let ts = TS.fetch_add(10, Ordering::Relaxed);
    let card_msg = inbound_card_with_disclosures(
        msg_id,
        conv,
        sender_did,
        ts,
        record_type,
        version,
        env_json,
        disclosures,
    );
    h.deliver(true, card_msg.clone()).await;
    h.deliver(false, card_msg).await;
}

pub(crate) fn peer_signed_quote(
    conv: &str,
    seq: u32,
    req_record_id: &str,
    counterparty_did: &str,
    expires_at: Option<u64>,
    issued_at: u64,
) -> (String, String, Vec<String>) {
    peer_signed_quote_with(conv, seq, req_record_id, counterparty_did, expires_at, issued_at, None)
}

pub(crate) fn peer_signed_quote_with(
    conv: &str,
    seq: u32,
    req_record_id: &str,
    counterparty_did: &str,
    expires_at: Option<u64>,
    issued_at: u64,
    supersedes: Option<String>,
) -> (String, String, Vec<String>) {
    let now = wall_now();
    let (issued_at, exp_secs) = match expires_at {
        Some(exp) => (issued_at, exp),
        None => (now, now + 3600),
    };
    peer_signed_quote_from(
        conv,
        seq,
        req_record_id,
        counterparty_did,
        issued_at,
        exp_secs,
        supersedes,
        sample_quote_terms(),
    )
}

/// A peer-signed quote with the caller's terms, so a scenario can send the
/// holder an offer the standard sample does not carry.
pub(crate) fn peer_signed_quote_with_terms(
    conv: &str,
    seq: u32,
    req_record_id: &str,
    counterparty_did: &str,
    issued_at: u64,
    terms_val: Value,
) -> (String, String, Vec<String>) {
    let exp_secs = wall_now() + 3600;
    peer_signed_quote_from(
        conv,
        seq,
        req_record_id,
        counterparty_did,
        issued_at,
        exp_secs,
        None,
        terms_val,
    )
}

#[allow(clippy::too_many_arguments)]
fn peer_signed_quote_from(
    conv: &str,
    seq: u32,
    req_record_id: &str,
    counterparty_did: &str,
    issued_at: u64,
    exp_secs: u64,
    supersedes: Option<String>,
    mut terms_val: Value,
) -> (String, String, Vec<String>) {
    let quote_id = transaction::derive_quote_id(conv, &peer_did(), seq).unwrap();
    terms_val["quote_expires_at_secs"] = json!(exp_secs);
    if let Some(arr) = terms_val["commitments"].as_array_mut() {
        for (i, c) in arr.iter_mut().enumerate() {
            c["commitment_id"] = json!(deal::commitment_id(i));
        }
    }
    let terms: DealTerms = serde_json::from_value(terms_val).unwrap();
    let plain = PlainQuote {
        quote_id: quote_id.clone(),
        conversation: conv.to_string(),
        sequence: seq,
        answers: Answers::Enquiry { record_id: req_record_id.to_string() },
        counterparty_did: counterparty_did.to_string(),
        terms,
    };
    let (payload, disclosures) = conceal_quote(plain, seq as u64);
    let payload_val = serde_json::to_value(&payload).unwrap();
    let peer = peer_identity();
    let issuer = peer_did();
    let draft = RecordDraft {
        version: transaction::QUOTE_VERSION,
        record_type: transaction::RECORD_QUOTE.to_string(),
        subject: quote_id,
        payload: payload_val,
        expires_at_secs: Some(exp_secs),
        supersedes,
    };
    let (mut env, bytes) = Envelope::unsigned(draft, issuer, None, issued_at).unwrap();
    let sig = z32::encode(&peer.sign(&bytes).to_bytes());
    env.attach_signature(sig).unwrap();
    let env_json = env.to_json().unwrap();
    let record_id = env.record_id().unwrap();
    (record_id, env_json, disclosures)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn peer_signed_payment_ack(
    conv: &str,
    agreement: &str,
    counterparty_did: &str,
    quote_author_did: &str,
    role: &str,
    commitment_id: &str,
    observed_at_secs: u64,
    method: Option<&str>,
    reference: Option<&str>,
    supersedes: Option<String>,
    issued_at: u64,
) -> (String, String, Vec<String>) {
    let settlement_role =
        if role == "giver" { SettlementRole::Giver } else { SettlementRole::Receiver };
    let plain = PlainPaymentAck {
        agreement: agreement.to_string(),
        conversation: conv.to_string(),
        commitment_id: commitment_id.to_string(),
        quote_author_did: quote_author_did.to_string(),
        counterparty_did: counterparty_did.to_string(),
        role: settlement_role,
        observed_at_secs,
        method: method.map(String::from),
        reference: reference.map(String::from),
        settlement_note: None,
    };
    let (payload, disclosures) = conceal_payment_ack(plain, 1);
    let draft = RecordDraft {
        version: payment::PAYMENT_ACKNOWLEDGEMENT_VERSION,
        record_type: record::RECORD_PAYMENT_ACKNOWLEDGEMENT.to_string(),
        subject: agreement.to_string(),
        payload: serde_json::to_value(&payload).unwrap(),
        expires_at_secs: None,
        supersedes,
    };
    let (mut env, bytes) = Envelope::unsigned(draft, peer_did(), None, issued_at).unwrap();
    env.attach_signature(z32::encode(&peer_identity().sign(&bytes).to_bytes())).unwrap();
    (env.record_id().unwrap(), env.to_json().unwrap(), disclosures)
}

pub(crate) fn peer_signed_fulfilment(
    conv: &str,
    agreement: &str,
    counterparty_did: &str,
    quote_author_did: &str,
    role: &str,
    commitment_id: &str,
    issued_at: u64,
) -> (String, String, Vec<String>) {
    let settlement_role =
        if role == "giver" { SettlementRole::Giver } else { SettlementRole::Receiver };
    let plain = PlainFulfilment {
        agreement: agreement.to_string(),
        conversation: conv.to_string(),
        commitment_id: commitment_id.to_string(),
        counterparty_did: counterparty_did.to_string(),
        quote_author_did: quote_author_did.to_string(),
        role: settlement_role,
        settlement_note: None,
    };
    let (payload, disclosures) = conceal_fulfilment(plain, 1);
    let draft = RecordDraft {
        version: fulfilment::FULFILMENT_RECEIPT_VERSION,
        record_type: record::RECORD_FULFILMENT_RECEIPT.to_string(),
        subject: agreement.to_string(),
        payload: serde_json::to_value(&payload).unwrap(),
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut env, bytes) = Envelope::unsigned(draft, peer_did(), None, issued_at).unwrap();
    env.attach_signature(z32::encode(&peer_identity().sign(&bytes).to_bytes())).unwrap();
    (env.record_id().unwrap(), env.to_json().unwrap(), disclosures)
}

pub(crate) async fn setup_synced_counterparty_quote(
    h: &Harness,
    conv: &str,
    seq: u32,
    msg_id: &str,
) -> String {
    let req = both_rpc(
        h,
        "enquiry.set",
        json!({
            "conversation": conv,
            "description": { "lang": "en", "text": "Counterparty deal" },
            "categories": ["gardening"],
            "data_use_notice": transaction::DEFAULT_DATA_USE_NOTICE,
        }),
    )
    .await
    .1;
    let req_rec_id = req["result"]["record_id"].as_str().unwrap().to_string();

    let (q_rec_id, q_env, disclosures) =
        peer_signed_quote(conv, seq, &req_rec_id, &owner_did(), None, 1_000);
    deliver_peer_card_with_disclosures(
        h,
        msg_id,
        conv,
        &peer_did(),
        transaction::RECORD_QUOTE,
        transaction::QUOTE_VERSION,
        &q_env,
        &disclosures,
    )
    .await;
    both_rpc(h, "transaction.sync", json!({ "conversation": conv, "full": true })).await;
    q_rec_id
}

pub(crate) async fn setup_accepted_counterparty_quote(h: &Harness, conv: &str) -> String {
    let q_rec_id = setup_synced_counterparty_quote(h, conv, 1, "m-quote-157").await;
    both_rpc(h, "agreement.accept", json!({ "quote_record_id": q_rec_id })).await;
    q_rec_id
}

pub(crate) async fn seed_row(
    h: &Harness,
    wasm: bool,
    service: &str,
    collection: &str,
    id: &str,
    row: Value,
) {
    let (storage, ks) =
        if wasm { (&h.wasm_storage, &h.wasm_ks) } else { (&h.native_storage, &h.native_ks) };
    let db = storage.open_service_db(&did_for_service(service), ks).await.unwrap();
    let write = RecordWriteValue { id: id.to_string(), payload: serde_json::to_vec(&row).unwrap() };
    db.put(collection, &write, "seed", None).await.unwrap();
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn peer_signed_progress(
    conv: &str,
    agreement: &str,
    counterparty_did: &str,
    quote_author_did: &str,
    seq: u32,
    state: &str,
    commitments: Value,
    signer_identity: &syneroym_identity::Identity,
    issued_at: u64,
) -> (String, String) {
    let payload = json!({
        "agreement": agreement, "conversation": conv, "counterparty_did": counterparty_did,
        "quote_author_did": quote_author_did, "seq": seq, "state": state,
        "commitments": commitments, "formed_as": "quote",
    });
    let draft = syneroym_signed_record::RecordDraft {
        version: progress::AGREEMENT_PROGRESS_VERSION,
        record_type: record::RECORD_AGREEMENT_PROGRESS.to_string(),
        subject: agreement.to_string(),
        payload,
        expires_at_secs: None,
        supersedes: None,
    };
    let issuer = syneroym_identity::substrate::derive_did_key(&signer_identity.public_key());
    let (mut env, bytes) = Envelope::unsigned(draft, issuer, None, issued_at).unwrap();
    env.attach_signature(z32::encode(&signer_identity.sign(&bytes).to_bytes())).unwrap();
    (env.record_id().unwrap(), env.to_json().unwrap())
}
