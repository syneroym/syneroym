//! Dual-build parity for offerings with attribute values and variants, and for
//! a tap that names one variant.

use serde_json::{Value, json};
use syneroym_identity::{Identity, substrate::derive_did_key};
use syneroym_roym_core::transaction;
use syneroym_signed_record::Envelope;

use super::{
    fixtures::{both_rpc, enrol_signing, one_rpc, open_conv, peer_did, wall_now},
    fixtures_variants::{hold_variant_tap, peer_offering_envelope, variant_offering_params},
    helpers::harness,
};

#[tokio::test]
async fn scenario_306_an_offering_with_attributes_and_variants_reads_back_parity() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let peer_did = peer_did();
    let (set, _) = both_rpc(
        &h,
        "intent.set",
        variant_offering_params("variant-read-back", "instant", &peer_did),
    )
    .await;
    assert!(set["result"]["intent_id"].is_string(), "{set}");
    let intent_id = set["result"]["intent_id"].as_str().unwrap().to_string();

    let (gw, gn) = both_rpc(&h, "intent.get", json!({ "intent_id": intent_id })).await;
    let wasm = Envelope::from_json(gw["result"]["envelope"].as_str().unwrap()).unwrap();
    let native = Envelope::from_json(gn["result"]["envelope"].as_str().unwrap()).unwrap();
    assert_eq!(wasm.payload["attributes"], native.payload["attributes"]);
    assert_eq!(wasm.payload["variants"], native.payload["variants"]);
    assert_eq!(wasm.payload["attributes"], json!([{ "code": "fabric", "value": "cotton" }]));
    assert_eq!(wasm.payload["variants"][1]["variant_id"], "l");
    assert_eq!(wasm.payload["price"]["amount_minor"], 3500);
}

#[tokio::test]
async fn scenario_307_attribute_and_variant_refusals_agree_parity() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    enrol_signing(&h, "conversation").await;
    enrol_signing(&h, "transaction").await;
    let peer_did = peer_did();
    let base = variant_offering_params("variant-refusals", "instant", &peer_did);

    let mut duplicate = base.clone();
    duplicate["attributes"] =
        json!([{ "code": "fabric", "value": "cotton" }, { "code": "fabric", "value": "silk" }]);
    duplicate["variants"] = json!([]);

    let mut wrong_type = base.clone();
    wrong_type["attributes"] = json!([{ "code": "fabric", "value": 42 }]);
    wrong_type["variants"] = json!([]);

    let mut bad_variant = base.clone();
    bad_variant["variants"] = json!([{
        "variant_id": "Bad Id",
        "label": { "lang": "en", "text": "Size" },
        "amount_minor": 3500
    }]);

    let mut not_lowest = base.clone();
    not_lowest["price"]["amount_minor"] = json!(3600);

    let mut rows: Vec<(&str, Value)> = vec![
        ("attribute-duplicate", duplicate),
        ("attribute-value", wrong_type),
        ("variant-id", bad_variant),
        ("variant-price", not_lowest),
    ];
    let too_many: Vec<Value> = (0..33)
        .map(|i| {
            json!({
                "variant_id": format!("v{i}"),
                "label": { "lang": "en", "text": "Size" },
                "amount_minor": 3500
            })
        })
        .collect();
    let mut many = base.clone();
    many["variants"] = json!(too_many);
    rows.push(("variants-too-many", many));

    for (expected, params) in rows {
        let (w, n) = both_rpc(&h, "intent.set", params).await;
        assert_eq!(w, n, "{expected}: the builds disagree");
        assert_eq!(w["error"]["data"]["code"], expected, "{w}");
    }

    let conv = open_conv(&h, &peer_did).await;
    let reasons = [
        ("variant-required", peer_offering_envelope("peer-required", true), None),
        ("variant-unknown", peer_offering_envelope("peer-unknown", true), Some("xl")),
        ("variant-unknown", peer_offering_envelope("peer-malformed", true), Some("Bad Id")),
        ("variant-not-offered", peer_offering_envelope("peer-not-offered", false), Some("m")),
    ];
    for (expected, envelope, variant) in reasons {
        let mut as_listed = json!({
            "envelope": envelope,
            "valid_for_secs": 3600,
            "viewed_lang": "en",
            "viewed_via_mt": false,
        });
        if let Some(variant) = variant {
            as_listed["variant"] = json!(variant);
        }
        let params = json!({
            "conversation": conv,
            "as_listed": as_listed,
            "data_use_notice": transaction::DEFAULT_DATA_USE_NOTICE,
        });
        let (w, n) = both_rpc(&h, "enquiry.set", params).await;
        assert_eq!(w, n, "{expected}: the builds disagree");
        assert_eq!(w["error"]["data"]["code"], "as-listed-not-complete", "{w}");
        assert_eq!(w["error"]["data"]["reason"], expected, "{w}");
    }
}

#[tokio::test]
async fn scenario_308_quote_from_offering_takes_the_variant_amount_parity() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    enrol_signing(&h, "conversation").await;
    enrol_signing(&h, "transaction").await;

    let peer = Identity::from_bytes(&[48; 32]);
    let peer_did = derive_did_key(&peer.public_key());
    let conv = open_conv(&h, &peer_did).await;
    let now = wall_now();
    let (set, _) = both_rpc(
        &h,
        "intent.set",
        variant_offering_params("variant-quote", "confirm-first", &peer_did),
    )
    .await;
    let intent_id = set["result"]["intent_id"].as_str().unwrap().to_string();
    let (wasm_enquiry, native_enquiry) =
        hold_variant_tap(&h, &peer, &conv, &intent_id, "l", now).await;

    one_rpc(&h, true, "transaction.drive", json!({})).await;
    one_rpc(&h, false, "transaction.drive", json!({})).await;

    let qw = one_rpc(&h, true, "quote.from-offering", json!({ "enquiry_record_id": wasm_enquiry }))
        .await;
    let qn =
        one_rpc(&h, false, "quote.from-offering", json!({ "enquiry_record_id": native_enquiry }))
            .await;
    assert!(qw["result"]["quote_id"].is_string(), "{qw}");
    assert!(qn["result"]["quote_id"].is_string(), "{qn}");
    assert_eq!(qw["result"]["quote_id"], qn["result"]["quote_id"]);

    let quote_id = qw["result"]["quote_id"].as_str().unwrap().to_string();
    let (gw, gn) = both_rpc(&h, "quote.get", json!({ "quote_id": quote_id })).await;
    // Each build stamps the quote expiry from its own wall clock when the quote
    // is made, so the two calls can land on either side of a second boundary.
    let (expiry_w, expiry_n) = (
        gw["result"]["terms"]["quote_expires_at_secs"].as_u64().unwrap(),
        gn["result"]["terms"]["quote_expires_at_secs"].as_u64().unwrap(),
    );
    assert!(expiry_w.abs_diff(expiry_n) <= 1, "{expiry_w} vs {expiry_n}");
    let (mut terms_w, mut terms_n) = (gw["result"]["terms"].clone(), gn["result"]["terms"].clone());
    terms_w["quote_expires_at_secs"] = json!(0);
    terms_n["quote_expires_at_secs"] = json!(0);
    assert_eq!(terms_w, terms_n);
    let amounts: Vec<i64> = gw["result"]["terms"]["commitments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["declared_value_minor"].as_i64().unwrap())
        .collect();
    assert_eq!(amounts, vec![3_600, 3_600]);
    assert_eq!(gw["result"]["terms"]["scope"]["text"], "Cotton kurta — Size L");
}
