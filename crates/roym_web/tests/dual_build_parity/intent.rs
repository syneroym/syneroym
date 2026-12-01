//! Parity tests for saving and listing offerings and wants.

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use syneroym_identity::{Identity, substrate::derive_did_key};

use super::{fixtures::*, helpers::*};

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).expect("clock").as_secs()
}

#[tokio::test]
async fn scenario_293_a_saved_want_reads_back_on_both_builds() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let now = now_secs();

    let (w, n) = both_rpc(&h, "intent.set", want_params("parity-want", "Rice", now)).await;
    assert_eq!(w, n, "both builds save the same want");
    assert!(w["result"]["intent_id"].is_string(), "{w}");
    let intent_id = w["result"]["intent_id"].as_str().unwrap().to_string();

    let (gw, gn) = both_rpc(&h, "intent.get", json!({ "intent_id": intent_id })).await;
    assert_eq!(gw, gn);
    assert_eq!(gw["result"]["kind"], "want");
    assert_eq!(
        gw["result"]["envelope"], gn["result"]["envelope"],
        "the signed want envelope must be byte-identical"
    );
}

#[tokio::test]
async fn scenario_294_intent_list_lists_offerings_unless_asked() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let now = now_secs();

    let (offer, _) = both_rpc(&h, "intent.set", full_offering_params("list-offer", "Offer")).await;
    let offer_id = offer["result"]["intent_id"].as_str().unwrap().to_string();
    let (want, _) = both_rpc(&h, "intent.set", want_params("list-want", "Rice", now)).await;
    let want_id = want["result"]["intent_id"].as_str().unwrap().to_string();

    let (dw, dn) = both_rpc(&h, "intent.list", json!({})).await;
    assert_eq!(dw, dn);
    let ids: Vec<&str> = dw["result"]["intents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["intent_id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, vec![offer_id.as_str()]);

    let (ww, wn) = both_rpc(&h, "intent.list", json!({ "kind": "want" })).await;
    assert_eq!(ww, wn);
    let ids: Vec<&str> = ww["result"]["intents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["intent_id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, vec![want_id.as_str()]);
}

#[tokio::test]
async fn scenario_295_intent_set_refusals_agree_on_both_builds() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let now = now_secs();

    let mut no_price = full_offering_params("refuse-1", "Refuse");
    no_price.as_object_mut().unwrap().remove("price");
    let mut four_accepts = full_offering_params("refuse-2", "Refuse");
    four_accepts["accepts"] = json!([
        { "kind": "currency", "payee": "A" },
        { "kind": "eep" },
        { "kind": "currency", "payee": "B" },
        { "kind": "eep" }
    ]);
    let mut price_on_a_want = want_params("refuse-3", "Rice", now);
    price_on_a_want["price"] =
        json!({ "currency": "INR", "model": "fixed", "amount_minor": 1, "tax_included": true });
    let mut no_want = want_params("refuse-4", "Rice", now);
    no_want.as_object_mut().unwrap().remove("want");

    for (code, params) in [
        ("price-required", no_price),
        ("accepts-too-many", four_accepts),
        ("field-not-for-kind", price_on_a_want),
        ("want-required", no_want),
    ] {
        let (w, n) = both_rpc(&h, "intent.set", params).await;
        assert_eq!(w, n, "{code}: both builds refuse the same way");
        assert_eq!(w["error"]["data"]["code"], code, "{w}");
    }
}

#[tokio::test]
async fn scenario_296_quote_from_offering_holds_only_the_currency_commitment() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    enrol_signing(&h, "conversation").await;
    enrol_signing(&h, "transaction").await;

    let peer = Identity::from_bytes(&[45; 32]);
    let peer_did = derive_did_key(&peer.public_key());
    let conv = open_conv(&h, &peer_did).await;
    let now = wall_now();

    let mut params =
        super::as_listed::as_listed_offering_params("accepts-296", "confirm-first", &peer_did);
    params["accepts"] = json!([
        { "kind": "currency", "methods": ["cash"], "payee": "A. Gardener" },
        { "kind": "eep" },
        { "kind": "goods-or-service", "categories": ["gardening"] }
    ]);
    let (set, _) = both_rpc(&h, "intent.set", params).await;
    let intent_id = set["result"]["intent_id"].as_str().expect("intent id").to_string();

    let (wasm_enquiry, native_enquiry) =
        super::as_listed::hold_as_listed_tap(&h, &peer, &conv, &intent_id, now).await;
    one_rpc(&h, true, "transaction.drive", json!({})).await;
    one_rpc(&h, false, "transaction.drive", json!({})).await;

    let mut aw =
        one_rpc(&h, true, "quote.from-offering", json!({ "enquiry_record_id": wasm_enquiry }))
            .await;
    let mut an =
        one_rpc(&h, false, "quote.from-offering", json!({ "enquiry_record_id": native_enquiry }))
            .await;
    strip_volatile(&mut aw);
    strip_volatile(&mut an);
    aw["result"].as_object_mut().unwrap().remove("message_id");
    an["result"].as_object_mut().unwrap().remove("message_id");
    assert_eq!(aw, an);
    let quote_id = aw["result"]["quote_id"].as_str().expect("quote id").to_string();

    let (mut gw, mut gn) = both_rpc(&h, "quote.get", json!({ "quote_id": quote_id })).await;
    strip_volatile(&mut gw);
    strip_volatile(&mut gn);
    assert_eq!(gw, gn);
    let envelope: Value =
        serde_json::from_str(gw["result"]["envelope"].as_str().expect("envelope")).expect("json");
    let commitments = envelope["payload"]["terms"]["commitments"].as_array().expect("commitments");
    assert_eq!(commitments.len(), 2, "one fulfilment and one currency commitment: {envelope}");
    assert_eq!(commitments[1]["resource_kind"], "currency");
}
