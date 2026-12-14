//! A deal with an `eep-issue` forms, issues and moves to `issued` in both
//! builds.

use serde_json::{Value, json};
use syneroym_roym_core::{
    eep::{self, Origin},
    record::{Envelope, RECORD_EEP},
    transaction,
};

use super::{
    deal_fixtures::{peer_signed_quote_with_terms, setup_peer_request},
    fixtures::{
        both_rpc, deliver_peer_card, deliver_peer_card_with_disclosures, enrol_signing,
        full_offering_params, open_conv, peer_counterparty_receipt, peer_did, sign_as_peer,
        wall_now,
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

/// Forms an `eep-issue` deal where the owner is the issuer. Answers
/// `(conversation, quote record id, eep id, version 1 record id)`.
pub(super) async fn issued_eep_deal(h: &Harness) -> (String, String, String, String) {
    enrol_signing(h, "transaction").await;
    enrol_signing(h, "obligation").await;
    seed_an_active_offering(h).await;

    let conv = open_conv(h, &peer_did()).await;
    let (req_rec_id, _) = setup_peer_request(h, &conv).await;

    let q_params = json!({
        "enquiry_record_id": req_rec_id,
        "expires_in_secs": 3600,
        "terms": eep_quote_terms(),
    });
    let (qw, qn) = both_rpc(h, "quote.set", q_params).await;
    assert!(qw["result"]["record_id"].is_string(), "wasm quote.set: {qw}");
    assert!(qn["result"]["record_id"].is_string(), "native quote.set: {qn}");
    assert_eq!(qw["result"]["record_id"], qn["result"]["record_id"]);
    let quote_rec_id = qw["result"]["record_id"].as_str().unwrap().to_string();
    let quote_id = qw["result"]["quote_id"].as_str().unwrap().to_string();

    let (get_q, _) = both_rpc(h, "quote.get", json!({ "quote_id": quote_id })).await;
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
        h,
        &format!("m-agr-{agr_id}"),
        &conv,
        &peer_did(),
        transaction::RECORD_AGREEMENT_RECEIPT,
        transaction::AGREEMENT_RECEIPT_VERSION,
        &agr_env,
    )
    .await;
    let (sync_w, sync_n) =
        both_rpc(h, "transaction.sync", json!({ "conversation": conv, "full": true })).await;
    assert!(sync_w["result"].is_object(), "wasm sync: {sync_w}");
    assert!(sync_n["result"].is_object(), "native sync: {sync_n}");

    let (w, n) = both_rpc(h, "eep.list", json!({})).await;
    for build in [&w, &n] {
        let item = &build["result"]["issued"][0];
        assert_eq!(item["state"], "live", "{build}");
        assert_eq!(item["face_value_minor"], 50000);
        assert_eq!(item["issuer_did"], owner_did());
    }
    // Each build signs with its own service key, so the record ids differ;
    // the derived EEP id is the same.
    assert_eq!(w["result"]["issued"][0]["eep_id"], n["result"]["issued"][0]["eep_id"]);
    (
        conv,
        quote_rec_id,
        w["result"]["issued"][0]["eep_id"].as_str().unwrap().to_string(),
        w["result"]["issued"][0]["record_id"].as_str().unwrap().to_string(),
    )
}

#[tokio::test]
async fn a_deal_with_an_eep_issue_issues_in_both_builds() {
    let h = harness().await;
    let (_conv, quote_rec_id, _eep_id, _record_id) = issued_eep_deal(&h).await;
    let (aw, an) = both_rpc(&h, "agreement.get", json!({ "quote_record_id": quote_rec_id })).await;
    for build in [&aw, &an] {
        assert_eq!(build["result"]["commitments"][0]["state"], "issued", "{build}");
    }
}

/// The peer authors a quote that gives an EEP, so the owner is the holder.
/// Returns the quote's record id, its signed terms and its issue time.
pub(super) async fn a_peer_eep_quote(h: &Harness, conv: &str) -> (String, Value, u64) {
    let (enquiry, _) = both_rpc(
        h,
        "enquiry.set",
        json!({
            "conversation": conv,
            "description": { "lang": "en", "text": "Guitar lessons paid with an EEP" },
            "data_use_notice": transaction::DEFAULT_DATA_USE_NOTICE,
        }),
    )
    .await;
    let enquiry_id = enquiry["result"]["record_id"].as_str().unwrap().to_string();

    let at = wall_now();
    let (quote_record_id, quote_env, disclosures) =
        peer_signed_quote_with_terms(conv, 1, &enquiry_id, &owner_did(), at, eep_quote_terms());
    deliver_peer_card_with_disclosures(
        h,
        "m-peer-eep-quote",
        conv,
        &peer_did(),
        transaction::RECORD_QUOTE,
        transaction::QUOTE_VERSION,
        &quote_env,
        &disclosures,
    )
    .await;
    both_rpc(h, "transaction.sync", json!({ "conversation": conv })).await;
    let terms = Envelope::from_json(&quote_env).unwrap().payload["terms"].clone();
    (quote_record_id, terms, at)
}

/// The owner accepts the peer's quote and the peer sends the other half.
pub(super) async fn form_an_agreement_as_holder(
    h: &Harness,
    conv: &str,
    quote_record_id: &str,
    terms: &Value,
    at: u64,
) {
    let (aw, an) =
        both_rpc(h, "agreement.accept", json!({ "quote_record_id": quote_record_id })).await;
    for build in [&aw, &an] {
        assert_eq!(build["result"]["role"], "counterparty", "{build}");
    }

    let receipt = sign_as_peer(
        transaction::RECORD_AGREEMENT_RECEIPT,
        transaction::AGREEMENT_RECEIPT_VERSION,
        quote_record_id,
        json!({
            "quote_record_id": quote_record_id,
            "counterparty_did": owner_did(),
            "quote_author_did": peer_did(),
            "role": "quote-author",
            "terms": terms,
            "viewed_lang": "en",
            "viewed_via_mt": false,
        }),
        None,
        at + 1,
    );
    deliver_peer_card(
        h,
        "m-peer-eep-receipt",
        conv,
        &peer_did(),
        transaction::RECORD_AGREEMENT_RECEIPT,
        transaction::AGREEMENT_RECEIPT_VERSION,
        &receipt,
    )
    .await;
    both_rpc(h, "transaction.sync", json!({ "conversation": conv })).await;
    let (gw, gn) =
        both_rpc(h, "agreement.get", json!({ "quote_record_id": quote_record_id })).await;
    for build in [&gw, &gn] {
        assert_eq!(build["result"]["pair"]["state"], "complete", "{build}");
    }
}

/// Version 1 of the EEP the peer promised in `quote_record_id`, signed by
/// the peer and naming the owner as holder.
pub(super) fn peer_eep_version(quote_record_id: &str, at: u64) -> String {
    let eep_id = eep::eep_id(
        &peer_did(),
        &Origin::Issued { agreement: quote_record_id, commitment_id: "c1" },
    )
    .unwrap();
    let expires_at = at + 365 * 24 * 60 * 60;
    sign_as_peer(
        RECORD_EEP,
        eep::EEP_VERSION,
        &eep_id,
        json!({
            "eep_id": eep_id,
            "version": 1,
            "prior": null,
            "status": "live",
            "issuer_did": peer_did(),
            "holder_did": owner_did(),
            "issuer_address": "did:key:zPeerEepIssuer",
            "currency": "EUR",
            "face_value_minor": 50000,
            "expires_at_secs": expires_at,
            "transferable": true,
            "cause": { "kind": "issued", "agreement": quote_record_id, "commitment_id": "c1" },
        }),
        Some(expires_at),
        at,
    )
}

/// The other seat: both builds file the peer's `eep` card through the
/// holder's arm and call `obligation.receive` for it.
#[tokio::test]
async fn a_holder_receives_a_peer_eep_card_in_both_builds() {
    let h = harness().await;
    enrol_signing(&h, "transaction").await;
    enrol_signing(&h, "obligation").await;

    let conv = open_conv(&h, &peer_did()).await;
    let (quote_record_id, terms, at) = a_peer_eep_quote(&h, &conv).await;
    form_an_agreement_as_holder(&h, &conv, &quote_record_id, &terms, at).await;
    let version = peer_eep_version(&quote_record_id, at);
    deliver_peer_card(
        &h,
        "m-peer-eep-version",
        &conv,
        &peer_did(),
        RECORD_EEP,
        eep::EEP_VERSION,
        &version,
    )
    .await;

    let (sw, sn) = both_rpc(&h, "transaction.sync", json!({ "conversation": conv })).await;
    for build in [&sw, &sn] {
        assert_eq!(build["result"]["filed"], 1, "{build}");
    }

    let (w, n) = both_rpc(&h, "eep.list", json!({})).await;
    assert_eq!(w, n);
    for build in [&w, &n] {
        let item = &build["result"]["held"][0];
        assert_eq!(item["state"], "live", "{build}");
        assert_eq!(item["issuer_did"], peer_did());
        assert_eq!(item["holder_did"], owner_did());
        assert_eq!(item["face_value_minor"], 50000);
    }
}
