//! A deal with an `eep-issue` forms, issues and moves to `issued` in both
//! builds.

use serde_json::{Value, json};
use syneroym_roym_core::{record::Envelope, transaction};

use super::{
    deal_fixtures::setup_peer_request,
    fixtures::{
        both_rpc, deliver_peer_card, enrol_signing, full_offering_params, open_conv,
        peer_counterparty_receipt, peer_did,
    },
    helpers::{Harness, harness, owner_did},
};

fn eep_quote_terms() -> Value {
    json!({
        "currency": "EUR",
        "commitments": [
            {
                "giver": "quote-author", "resource_kind": "eep", "kind": "eep-issue",
                "after": [], "description": { "lang": "en", "text": "EEP" },
                "declared_value_minor": 50000,
                "eep": {
                    "face_value_minor": 50000,
                    "expires_in_secs": 365 * 24 * 60 * 60,
                    "transferable": true
                }
            }
        ],
        "scope": { "lang": "en", "text": "Lesson paid with an EEP" },
        "cancellation_terms": { "lang": "en", "text": "Cancel 24h prior for full refund" },
        "refund_terms": { "lang": "en", "text": "Full refund if unsatisfactory" },
        "dispute_path": { "lang": "en", "text": "Contact disputes@example.com" }
    })
}

async fn seed_an_active_offering(h: &Harness) {
    enrol_signing(h, "catalog").await;
    let mut params = full_offering_params("eep-lessons", "Guitar lessons");
    params["status"] = json!("active");
    let (w, n) = both_rpc(h, "intent.set", params).await;
    assert!(w["result"]["intent_id"].is_string(), "offering wasm: {w}");
    assert!(n["result"]["intent_id"].is_string(), "offering native: {n}");
}

#[tokio::test]
async fn a_deal_with_an_eep_issue_issues_in_both_builds() {
    let h = harness().await;
    enrol_signing(&h, "transaction").await;
    enrol_signing(&h, "obligation").await;
    seed_an_active_offering(&h).await;

    let conv = open_conv(&h, &peer_did()).await;
    let (req_rec_id, _) = setup_peer_request(&h, &conv).await;

    let q_params = json!({
        "enquiry_record_id": req_rec_id,
        "expires_in_secs": 3600,
        "terms": eep_quote_terms(),
    });
    let (qw, qn) = both_rpc(&h, "quote.set", q_params).await;
    assert!(qw["result"]["record_id"].is_string(), "wasm quote.set: {qw}");
    assert!(qn["result"]["record_id"].is_string(), "native quote.set: {qn}");
    assert_eq!(qw["result"]["record_id"], qn["result"]["record_id"]);
    let quote_rec_id = qw["result"]["record_id"].as_str().unwrap().to_string();
    let quote_id = qw["result"]["quote_id"].as_str().unwrap().to_string();

    let (get_q, _) = both_rpc(&h, "quote.get", json!({ "quote_id": quote_id })).await;
    let quote_env = Envelope::from_json(get_q["result"]["envelope"].as_str().unwrap()).unwrap();
    let terms = quote_env.payload["terms"].clone();
    let (agr_id, agr_env) = peer_counterparty_receipt(
        &conv,
        &quote_rec_id,
        &peer_did(),
        &owner_did(),
        terms,
        1_001_000,
    );
    deliver_peer_card(
        &h,
        &format!("m-agr-{agr_id}"),
        &conv,
        &peer_did(),
        transaction::RECORD_AGREEMENT_RECEIPT,
        transaction::AGREEMENT_RECEIPT_VERSION,
        &agr_env,
    )
    .await;
    let (sync_w, sync_n) =
        both_rpc(&h, "transaction.sync", json!({ "conversation": conv, "full": true })).await;
    assert!(sync_w["result"].is_object(), "wasm sync: {sync_w}");
    assert!(sync_n["result"].is_object(), "native sync: {sync_n}");

    let (aw, an) = both_rpc(&h, "agreement.get", json!({ "quote_record_id": quote_rec_id })).await;
    for build in [&aw, &an] {
        assert_eq!(build["result"]["commitments"][0]["state"], "issued", "{build}");
    }

    let (w, n) = both_rpc(&h, "eep.list", json!({})).await;
    for build in [&w, &n] {
        let item = &build["result"]["issued"][0];
        assert_eq!(item["state"], "live", "{build}");
        assert_eq!(item["face_value_minor"], 50000);
        assert_eq!(item["issuer_did"], owner_did());
    }
    // Each build signs with its own service key, so the record ids differ;
    // the derived EEP id is the same.
    assert_eq!(w["result"]["issued"][0]["eep_id"], n["result"]["issued"][0]["eep_id"]);
}
