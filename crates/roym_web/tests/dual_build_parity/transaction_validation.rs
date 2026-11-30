use serde_json::json;
use syneroym_roym_core::{services, transaction};
use syneroym_signed_record::Envelope;

use super::{fixtures::*, helpers::*};

#[tokio::test]
async fn scenario_144_every_transaction_verb_refused_over_wire_parity() {
    let h = harness().await;
    for method in [
        "enquiry.ping",
        "quote.ping",
        "agreement.ping",
        "receipt.ping",
        "payment.ping",
        "fulfilment.ping",
        "deal.ping",
        "step.ping",
        "eventlog.ping",
        "statement.ping",
        "enquiry.set",
        "enquiry.get",
        "enquiry.list",
        "enquiry.history",
        "enquiry.verify",
        "quote.set",
        "quote.measure",
        "quote.get",
        "quote.list",
        "quote.history",
        "quote.verify",
        "quote.from-offering",
        "deal.decline",
        "deal.present",
        "deal.verify-presentation",
        "deal.as-listed-status",
        "deal.defaults-get",
        "deal.defaults-set",
        "agreement.accept",
        "agreement.close",
        "agreement.get",
        "agreement.list",
        "agreement.cancel",
        "agreement.progress",
        "agreement.verify",
        "payment.request",
        "payment.acknowledge",
        "payment.get",
        "payment.verify",
        "fulfilment.sign",
        "fulfilment.get",
        "fulfilment.verify",
        "step.add",
        "step.list",
        "step.verify",
        "eventlog.list",
        "eventlog.rebuild",
        "statement.export",
        "transaction.sync",
        "transaction.drive",
        "transaction.thread",
        "transaction.export",
        "transaction.import",
        "transaction.signing-status",
        "transaction.install-signing-certificate",
    ] {
        let (w, n) = h.wire_invoke(services::TRANSACTION, &env(method, json!({}))).await;
        assert_eq!(w, n, "{method}");
        assert_eq!(w["error"]["code"], -32013, "{method}: {w}");
    }
}

#[tokio::test]
async fn scenario_145_currency_unknown_refused_and_jpy_accepted_parity() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    enrol_signing(&h, "conversation").await;
    enrol_signing(&h, "transaction").await;
    let conv = open_conv(&h, &peer_did()).await;

    // 1. intent.set with "XYZ" is refused
    let mut offering_params = full_offering_params("unknown-cur-offering", "Unknown cur");
    offering_params["payment"]["currency"] = json!("XYZ");
    let (lw, ln) = both_rpc(&h, "intent.set", offering_params).await;
    assert_eq!(lw, ln);
    assert_eq!(lw["error"]["code"], -32602);
    assert!(lw["error"]["message"].as_str().unwrap().contains("XYZ"));

    // 2. quote.set with "XYZ" is refused
    let (req_rec_id, req_env) = peer_signed_request(&conv, 1, 1_000);
    let card_msg = inbound_card(
        "m-req-145",
        &conv,
        &peer_did(),
        1_000,
        transaction::RECORD_ENQUIRY,
        transaction::ENQUIRY_VERSION,
        &req_env,
    );
    h.deliver(true, card_msg.clone()).await;
    h.deliver(false, card_msg).await;
    both_rpc(&h, "transaction.sync", json!({ "conversation": conv })).await;

    let mut xyz_terms = sample_quote_terms();
    xyz_terms["currency"] = json!("XYZ");
    let (qw_xyz, qn_xyz) = both_rpc(
        &h,
        "quote.set",
        json!({
            "enquiry_record_id": req_rec_id,
            "expires_in_secs": 3600,
            "terms": xyz_terms,
        }),
    )
    .await;
    assert_eq!(qw_xyz, qn_xyz);
    assert_eq!(qw_xyz["error"]["code"], -32602);
    assert!(qw_xyz["error"]["message"].as_str().unwrap().contains("XYZ"));

    // 3. quote.set with "JPY" (minor exponent 0) is accepted and signed
    let mut jpy_terms = sample_quote_terms();
    jpy_terms["currency"] = json!("JPY");
    jpy_terms["commitments"][0]["declared_value_minor"] = json!(5000);
    jpy_terms["commitments"][1]["declared_value_minor"] = json!(5000);
    jpy_terms["commitments"][1]["tax_minor"] = json!(0);
    jpy_terms["commitments"][1]["fees_minor"] = json!(0);
    let (qw_jpy, qn_jpy) = both_rpc(
        &h,
        "quote.set",
        json!({
            "enquiry_record_id": req_rec_id,
            "expires_in_secs": 3600,
            "terms": jpy_terms,
        }),
    )
    .await;
    assert_eq!(qw_jpy["result"]["quote_id"], qn_jpy["result"]["quote_id"]);

    let q_id = qw_jpy["result"]["quote_id"].as_str().unwrap();
    let (gw, gn) = both_rpc(&h, "quote.get", json!({ "quote_id": q_id })).await;
    assert_eq!(gw["result"]["quote_id"], gn["result"]["quote_id"]);
    let q_data_w = Envelope::from_json(gw["result"]["envelope"].as_str().unwrap()).unwrap().payload;
    let q_data_n = Envelope::from_json(gn["result"]["envelope"].as_str().unwrap()).unwrap().payload;
    assert_eq!(gw["result"]["terms"]["currency"], "JPY");
    assert_eq!(gw["result"]["terms"]["commitments"][1]["declared_value_minor"], 5000);
    assert_eq!(gn["result"]["terms"]["currency"], "JPY");
    assert_eq!(gn["result"]["terms"]["commitments"][1]["declared_value_minor"], 5000);
    assert_eq!(q_data_w["terms"]["currency"], "JPY");
    assert_eq!(q_data_n["terms"]["currency"], "JPY");
}

#[tokio::test]
async fn scenario_244_quote_set_with_a_one_shot_or_unknown_extension_parity() {
    let h = harness().await;
    enrol_signing(&h, "conversation").await;
    enrol_signing(&h, "transaction").await;
    let conv = open_conv(&h, &peer_did()).await;

    let (req_rec_id, req_env) = peer_signed_request(&conv, 1, 1_000);
    let card_msg = inbound_card(
        "m-req-244",
        &conv,
        &peer_did(),
        1_000,
        transaction::RECORD_ENQUIRY,
        transaction::ENQUIRY_VERSION,
        &req_env,
    );
    h.deliver(true, card_msg.clone()).await;
    h.deliver(false, card_msg).await;
    both_rpc(&h, "transaction.sync", json!({ "conversation": conv })).await;

    let params_for = |extension: &str| {
        let mut terms = sample_quote_terms();
        terms["commitments"][0]["extension"] = json!({ "id": extension, "version": 1 });
        terms["commitments"][0]["details"] = json!({
            "extension": extension,
            "schema": format!("{extension}/order@1"),
            "data": {},
        });
        json!({ "enquiry_record_id": req_rec_id, "expires_in_secs": 3600, "terms": terms })
    };

    // A one-shot commitment is signed on both builds.
    let (w, n) = both_rpc(&h, "quote.set", params_for("one-shot")).await;
    assert!(w["error"].is_null(), "{w}");
    assert_eq!(w["result"]["quote_id"], n["result"]["quote_id"]);
    let (gw, gn) = both_rpc(&h, "quote.get", json!({ "quote_id": w["result"]["quote_id"] })).await;
    for res in [&gw, &gn] {
        let commitment = &res["result"]["terms"]["commitments"][0];
        assert_eq!(commitment["extension"], json!({ "id": "one-shot", "version": 1 }), "{res}");
    }

    // An extension this build does not ship is refused the same way on both.
    let (w, n) = both_rpc(&h, "quote.set", params_for("future")).await;
    assert_eq!(w, n);
    assert_eq!(w["error"]["code"], -32602, "{w}");
    assert_eq!(w["error"]["data"]["code"], "extension-unknown", "{w}");

    // `details.data` that the schema refuses is refused the same way on both.
    let mut bad = params_for("one-shot");
    bad["terms"]["commitments"][0]["details"]["data"] = json!({ "stray": 1 });
    let (w, n) = both_rpc(&h, "quote.set", bad).await;
    assert_eq!(w, n);
    assert_eq!(w["error"]["code"], -32602, "{w}");
    assert_eq!(w["error"]["data"]["code"], "details-invalid", "{w}");
}

#[tokio::test]
async fn scenario_146_peer_replaying_older_request_or_quote_refused_parity() {
    let h = harness().await;
    enrol_signing(&h, "conversation").await;
    enrol_signing(&h, "transaction").await;
    let conv = open_conv(&h, &peer_did()).await;

    // 1. Peer sends Request version 2 (newer timestamp 2_000)
    let (req_v2_rec_id, req_v2_env) = peer_signed_request_with(&conv, 1, 2_000, None, None);
    let card_msg_v2 = inbound_card(
        "m-req-146-v2",
        &conv,
        &peer_did(),
        2_000,
        transaction::RECORD_ENQUIRY,
        transaction::ENQUIRY_VERSION,
        &req_v2_env,
    );
    h.deliver(true, card_msg_v2.clone()).await;
    h.deliver(false, card_msg_v2).await;
    let (sw1, sn1) = both_rpc(&h, "transaction.sync", json!({ "conversation": conv })).await;
    assert_eq!(sw1, sn1);
    assert_eq!(sw1["result"]["filed"], 1);
    assert_eq!(sw1["result"]["refused"], 0);

    // Peer replaying older Request version 1 (older timestamp 1_000, not
    // superseding) is refused
    let (req_v1_rec_id, req_v1_env) = peer_signed_request_with(&conv, 1, 1_000, None, None);
    assert_ne!(req_v1_rec_id, req_v2_rec_id);
    let card_msg_v1 = inbound_card(
        "m-req-146-v1",
        &conv,
        &peer_did(),
        2_100,
        transaction::RECORD_ENQUIRY,
        transaction::ENQUIRY_VERSION,
        &req_v1_env,
    );
    h.deliver(true, card_msg_v1.clone()).await;
    h.deliver(false, card_msg_v1).await;
    let (sw2, sn2) = both_rpc(&h, "transaction.sync", json!({ "conversation": conv })).await;
    assert_eq!(sw2, sn2);
    assert_eq!(sw2["result"]["filed"], 1);
    assert_eq!(sw2["result"]["refused"], 1);

    let (tw, tn) = both_rpc(&h, "transaction.thread", json!({ "conversation": conv })).await;
    assert_eq!(stripped(&tw), stripped(&tn));
    let cards = tw["result"]["cards"].as_array().unwrap();
    let refused_card = cards.iter().find(|c| c["message_id"] == "m-req-146-v1").unwrap();
    assert_eq!(refused_card["verified"], false);
    assert!(refused_card["reason"].as_str().unwrap().contains("newer or equal version"));

    // 2. Quote replay check
    assert_quote_replay_refused(&h, &conv).await;
}

async fn assert_quote_replay_refused(h: &Harness, conv: &str) {
    // Node creates an enquiry, then peer sends quotes answering it
    let (rw, _) = both_rpc(
        h,
        "enquiry.set",
        json!({
            "conversation": conv,
            "description": { "lang": "en", "text": "Replay quote test" },
            "data_use_notice": transaction::DEFAULT_DATA_USE_NOTICE,
        }),
    )
    .await;
    let own_req_rec_id = rw["result"]["record_id"].as_str().unwrap();

    let (q_v2_rec_id, q_v2_env, q_v2_disc) =
        peer_signed_quote_with(conv, 1, own_req_rec_id, &owner_did(), Some(10_000), 2_000, None);
    let card_q_v2 = inbound_card_with_disclosures(
        "m-quote-146-v2",
        conv,
        &peer_did(),
        2_000,
        transaction::RECORD_QUOTE,
        transaction::QUOTE_VERSION,
        &q_v2_env,
        &q_v2_disc,
    );
    h.deliver(true, card_q_v2.clone()).await;
    h.deliver(false, card_q_v2).await;
    let (sw3, sn3) = both_rpc(h, "transaction.sync", json!({ "conversation": conv })).await;
    assert_eq!(sw3, sn3);
    assert_eq!(sw3["result"]["filed"], 1);
    assert_eq!(sw3["result"]["refused"], 0);

    // Peer replaying older Quote version 1 (issued_at 1_000) is refused
    let (q_v1_rec_id, q_v1_env, q_v1_disc) =
        peer_signed_quote_with(conv, 1, own_req_rec_id, &owner_did(), Some(10_000), 1_000, None);
    assert_ne!(q_v1_rec_id, q_v2_rec_id);
    let card_q_v1 = inbound_card_with_disclosures(
        "m-quote-146-v1",
        conv,
        &peer_did(),
        2_200,
        transaction::RECORD_QUOTE,
        transaction::QUOTE_VERSION,
        &q_v1_env,
        &q_v1_disc,
    );
    h.deliver(true, card_q_v1.clone()).await;
    h.deliver(false, card_q_v1).await;
    let (sw4, sn4) = both_rpc(h, "transaction.sync", json!({ "conversation": conv })).await;
    assert_eq!(sw4, sn4);
    assert_eq!(sw4["result"]["filed"], 1);
    assert_eq!(sw4["result"]["refused"], 1);

    let (mut tw2, mut tn2) =
        both_rpc(h, "transaction.thread", json!({ "conversation": conv })).await;
    let cards2 = tw2["result"]["cards"].as_array().unwrap();
    let refused_quote_card = cards2.iter().find(|c| c["message_id"] == "m-quote-146-v1").unwrap();
    assert_eq!(refused_quote_card["verified"], false);
    assert!(refused_quote_card["reason"].as_str().unwrap().contains("newer or equal version"));

    strip_volatile(&mut tw2);
    strip_volatile(&mut tn2);
    normalize_message_ids(&mut tw2);
    normalize_message_ids(&mut tn2);
    assert_eq!(tw2, tn2);
}

#[tokio::test]
async fn scenario_147_replaying_declined_quote_preserves_decline_parity() {
    let h = harness().await;
    enrol_signing(&h, "conversation").await;
    enrol_signing(&h, "transaction").await;
    let conv = open_conv(&h, &peer_did()).await;

    let (rw, _) = both_rpc(
        &h,
        "enquiry.set",
        json!({
            "conversation": conv,
            "description": { "lang": "en", "text": "Decline replay job" },
            "data_use_notice": transaction::DEFAULT_DATA_USE_NOTICE,
        }),
    )
    .await;
    let req_rec_id = rw["result"]["record_id"].as_str().unwrap();

    let (q_rec_id, q_env, q_disc) =
        peer_signed_quote(&conv, 1, req_rec_id, &owner_did(), None, 1_000);
    let card_msg = inbound_card_with_disclosures(
        "m-quote-147",
        &conv,
        &peer_did(),
        1_000,
        transaction::RECORD_QUOTE,
        transaction::QUOTE_VERSION,
        &q_env,
        &q_disc,
    );
    h.deliver(true, card_msg.clone()).await;
    h.deliver(false, card_msg).await;
    both_rpc(&h, "transaction.sync", json!({ "conversation": conv })).await;

    let (gw, gn) = both_rpc(&h, "quote.list", json!({ "conversation": conv })).await;
    assert_eq!(stripped(&gw), stripped(&gn));
    let quote_id = gw["result"]["quotes"][0]["quote_id"].as_str().unwrap();

    // Node declines the quote using quote_record_id
    let (dw, dn) = both_rpc(
        &h,
        "deal.decline",
        json!({
            "declines": q_rec_id,
            "note": "Price is too high",
        }),
    )
    .await;
    assert_eq!(stripped(&dw), stripped(&dn));
    assert!(dw["result"]["record_id"].is_string());

    // In thread, quote shows declined: Some(true)
    let (mut tw1, mut tn1) =
        both_rpc(&h, "transaction.thread", json!({ "conversation": conv })).await;
    let cards1 = tw1["result"]["cards"].as_array().unwrap();
    let q_card1 = cards1.iter().find(|c| c["card_type"] == "quote").unwrap();
    assert_eq!(q_card1["declined"], true);

    strip_volatile(&mut tw1);
    strip_volatile(&mut tn1);
    normalize_message_ids(&mut tw1);
    normalize_message_ids(&mut tn1);
    assert_eq!(tw1, tn1);

    // Peer replays the exact same quote card in a new message
    let card_msg_replay = inbound_card(
        "m-quote-147-replay",
        &conv,
        &peer_did(),
        1_100,
        transaction::RECORD_QUOTE,
        transaction::QUOTE_VERSION,
        &q_env,
    );
    h.deliver(true, card_msg_replay.clone()).await;
    h.deliver(false, card_msg_replay).await;
    let (sw, sn) = both_rpc(&h, "transaction.sync", json!({ "conversation": conv })).await;
    assert_eq!(sw, sn);

    // Quote pointer row still has declined_at_secs and note. quote.get and
    // quote.list both carry the pointer row's own updated_at_secs (see
    // strip_volatile), so this is a stripped comparison, not a raw one.
    let (qg_w, qg_n) = both_rpc(&h, "quote.get", json!({ "quote_id": quote_id })).await;
    assert_eq!(stripped(&qg_w), stripped(&qg_n));
    assert!(qg_w["result"]["declined_at_secs"].is_number());
    assert_eq!(qg_w["result"]["decline_note"], "Price is too high");

    // Thread still shows declined: Some(true) on the quote
    let (mut tw2, mut tn2) =
        both_rpc(&h, "transaction.thread", json!({ "conversation": conv })).await;
    let cards2 = tw2["result"]["cards"].as_array().unwrap();
    let q_cards: Vec<_> = cards2.iter().filter(|c| c["card_type"] == "quote").collect();
    for qc in q_cards {
        assert_eq!(qc["declined"], true);
    }

    strip_volatile(&mut tw2);
    strip_volatile(&mut tn2);
    normalize_message_ids(&mut tw2);
    normalize_message_ids(&mut tn2);
    assert_eq!(tw2, tn2);
}

#[expect(clippy::too_many_lines, reason = "linear transaction cards expiry scenario")]
#[tokio::test]
async fn scenario_148_request_or_receipt_with_expiry_is_refused_parity() {
    let h = harness().await;
    enrol_signing(&h, "conversation").await;
    enrol_signing(&h, "transaction").await;
    let conv = open_conv(&h, &peer_did()).await;

    // 1. Peer sends Request with expires_at_secs: Some(...)
    let (_, req_env) = peer_signed_request_with(&conv, 1, 1_000, Some(5_000), None);
    let card_req = inbound_card(
        "m-req-148",
        &conv,
        &peer_did(),
        1_000,
        transaction::RECORD_ENQUIRY,
        transaction::ENQUIRY_VERSION,
        &req_env,
    );
    h.deliver(true, card_req.clone()).await;
    h.deliver(false, card_req).await;
    let (sw1, sn1) = both_rpc(&h, "transaction.sync", json!({ "conversation": conv })).await;
    assert_eq!(sw1, sn1);
    assert_eq!(sw1["result"]["filed"], 1);
    assert_eq!(sw1["result"]["refused"], 1);

    let (mut tw1, mut tn1) =
        both_rpc(&h, "transaction.thread", json!({ "conversation": conv })).await;
    let cards1 = tw1["result"]["cards"].as_array().unwrap();
    let req_card = cards1.iter().find(|c| c["message_id"] == "m-req-148").unwrap();
    assert_eq!(req_card["verified"], false);
    assert!(req_card["reason"].as_str().unwrap().contains("may not declare an expiry"));

    strip_volatile(&mut tw1);
    strip_volatile(&mut tn1);
    normalize_message_ids(&mut tw1);
    normalize_message_ids(&mut tn1);
    assert_eq!(tw1, tn1);

    // 2. Setup a valid enquiry and quote so we can test peer sending receipt with
    //    expiry
    let (rw, _) = both_rpc(
        &h,
        "enquiry.set",
        json!({
            "conversation": conv,
            "description": { "lang": "en", "text": "Receipt expiry test" },
            "data_use_notice": transaction::DEFAULT_DATA_USE_NOTICE,
        }),
    )
    .await;
    let valid_req_id = rw["result"]["record_id"].as_str().unwrap();

    let (q_rec_id, q_env, q_disc) =
        peer_signed_quote(&conv, 2, valid_req_id, &owner_did(), None, 1_000);
    let card_q = inbound_card_with_disclosures(
        "m-quote-148",
        &conv,
        &peer_did(),
        1_000,
        transaction::RECORD_QUOTE,
        transaction::QUOTE_VERSION,
        &q_env,
        &q_disc,
    );
    h.deliver(true, card_q.clone()).await;
    h.deliver(false, card_q).await;
    both_rpc(&h, "transaction.sync", json!({ "conversation": conv })).await;

    // Peer sends agreement-receipt with expires_at_secs set
    let qg = both_rpc(&h, "quote.list", json!({ "conversation": conv })).await.0;
    let env_json = qg["result"]["quotes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|q| q["record_id"] == q_rec_id)
        .unwrap()["envelope"]
        .as_str()
        .unwrap();
    let quote_envelope = Envelope::from_json(env_json).unwrap();
    let terms = quote_envelope.payload["terms"].clone();

    let (_, peer_receipt_env) = peer_counterparty_receipt_with_expiry(
        &conv,
        &q_rec_id,
        &peer_did(),
        &owner_did(),
        terms,
        1_050,
        Some(10_000),
    );
    let card_receipt = inbound_card(
        "m-receipt-148",
        &conv,
        &peer_did(),
        1_050,
        transaction::RECORD_AGREEMENT_RECEIPT,
        transaction::AGREEMENT_RECEIPT_VERSION,
        &peer_receipt_env,
    );
    h.deliver(true, card_receipt.clone()).await;
    h.deliver(false, card_receipt).await;
    let (sw2, sn2) = both_rpc(&h, "transaction.sync", json!({ "conversation": conv })).await;
    assert_eq!(sw2, sn2);
    assert_eq!(sw2["result"]["filed"], 1);
    assert_eq!(sw2["result"]["refused"], 1);

    let (mut tw2, mut tn2) =
        both_rpc(&h, "transaction.thread", json!({ "conversation": conv })).await;
    let cards2 = tw2["result"]["cards"].as_array().unwrap();
    let rec_card = cards2.iter().find(|c| c["message_id"] == "m-receipt-148").unwrap();
    assert_eq!(rec_card["verified"], false);
    assert!(rec_card["reason"].as_str().unwrap().contains("may not declare an expiry"));

    strip_volatile(&mut tw2);
    strip_volatile(&mut tn2);
    normalize_message_ids(&mut tw2);
    normalize_message_ids(&mut tn2);
    assert_eq!(tw2, tn2);

    let (gw, gn) = both_rpc(&h, "agreement.get", json!({ "quote_record_id": q_rec_id })).await;
    assert_eq!(gw, gn);
    assert!(gw["result"].is_null());
}

#[tokio::test]
async fn scenario_149_quote_naming_wrong_counterparty_did_refused_parity() {
    let h = harness().await;
    enrol_signing(&h, "conversation").await;
    enrol_signing(&h, "transaction").await;
    let conv = open_conv(&h, &peer_did()).await;

    let (rw, _) = both_rpc(
        &h,
        "enquiry.set",
        json!({
            "conversation": conv,
            "description": { "lang": "en", "text": "Wrong counterparty DID test" },
            "data_use_notice": transaction::DEFAULT_DATA_USE_NOTICE,
        }),
    )
    .await;
    let req_rec_id = rw["result"]["record_id"].as_str().unwrap();

    // Peer creates quote for req_rec_id, but sets counterparty_did to a stranger
    // DID
    let stranger_did = "did:key:z6MkhaXgBZDvotDkL5257faiztiGiC2QtKLGpbnnEGta2doK";
    let (q_rec_id, q_env, q_disc) =
        peer_signed_quote(&conv, 1, req_rec_id, stranger_did, None, 1_000);
    let card_msg = inbound_card_with_disclosures(
        "m-quote-149",
        &conv,
        &peer_did(),
        1_000,
        transaction::RECORD_QUOTE,
        transaction::QUOTE_VERSION,
        &q_env,
        &q_disc,
    );
    h.deliver(true, card_msg.clone()).await;
    h.deliver(false, card_msg).await;
    let (sw, sn) = both_rpc(&h, "transaction.sync", json!({ "conversation": conv })).await;
    assert_eq!(sw, sn);
    assert_eq!(sw["result"]["filed"], 1);
    assert_eq!(sw["result"]["refused"], 1);

    let (mut tw, mut tn) =
        both_rpc(&h, "transaction.thread", json!({ "conversation": conv })).await;
    let cards = tw["result"]["cards"].as_array().unwrap();
    let q_card = cards.iter().find(|c| c["message_id"] == "m-quote-149").unwrap();
    assert_eq!(q_card["verified"], false);
    assert!(
        q_card["reason"]
            .as_str()
            .unwrap()
            .contains("counterparty_did does not match enquiry issuer")
    );

    strip_volatile(&mut tw);
    strip_volatile(&mut tn);
    normalize_message_ids(&mut tw);
    normalize_message_ids(&mut tn);
    assert_eq!(tw, tn);

    // Attempting to accept the quote fails with -32602
    let (aw, an) = both_rpc(&h, "agreement.accept", json!({ "quote_record_id": q_rec_id })).await;
    assert_eq!(aw, an);
    assert_eq!(aw["error"]["code"], -32602);
}
