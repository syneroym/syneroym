use std::collections::BTreeMap;

use serde_json::{Value, json};
use syneroym_identity::Identity;
use syneroym_roym_core::{backup::Bundle, transaction};

use super::{deal_fixtures::setup_peer_request, fixtures::*, helpers::*};

#[tokio::test]
async fn scenario_150_superseded_request_card_verifies_after_import_parity() {
    let h = harness().await;
    enrol_signing(&h, "conversation").await;
    enrol_signing(&h, "transaction").await;
    let conv = open_conv(&h, &peer_did()).await;

    // Create v1 of an enquiry
    let (r1w, _) = both_rpc(
        &h,
        "enquiry.set",
        json!({
            "conversation": conv,
            "description": { "lang": "en", "text": "Initial request" },
            "data_use_notice": transaction::DEFAULT_DATA_USE_NOTICE,
        }),
    )
    .await;
    let req_id = r1w["result"]["enquiry_id"].as_str().unwrap().to_string();
    let rec_id_v1 = r1w["result"]["record_id"].as_str().unwrap().to_string();

    // Revise to v2 (superseding v1)
    let (r2w, _) = both_rpc(
        &h,
        "enquiry.set",
        json!({
            "conversation": conv,
            "enquiry_id": req_id,
            "description": { "lang": "en", "text": "Revised request" },
            "data_use_notice": transaction::DEFAULT_DATA_USE_NOTICE,
        }),
    )
    .await;
    let rec_id_v2 = r2w["result"]["record_id"].as_str().unwrap().to_string();
    assert_ne!(rec_id_v1, rec_id_v2);

    // Verify both cards are present and verified in the thread before export
    let (mut tw_before, mut tn_before) =
        both_rpc(&h, "transaction.thread", json!({ "conversation": conv })).await;
    strip_volatile(&mut tw_before);
    strip_volatile(&mut tn_before);
    normalize_message_ids(&mut tw_before);
    normalize_message_ids(&mut tn_before);
    assert_eq!(tw_before, tn_before);
    let cards_before = tw_before["result"]["cards"].as_array().unwrap();
    let card_v1_before = cards_before
        .iter()
        .find(|c| c["record_id"].as_str() == Some(&rec_id_v1))
        .expect("card v1 exists before export");
    assert_eq!(card_v1_before["verified"], true);

    // Export and import the transaction bundle
    let (exp_w, exp_n) = both_rpc(&h, "transaction.export", json!({})).await;
    let imp_w = one_rpc(&h, true, "transaction.import", json!({ "bundle": exp_w["result"] })).await;
    let imp_n =
        one_rpc(&h, false, "transaction.import", json!({ "bundle": exp_n["result"] })).await;
    assert!(!is_err(&imp_w, -32602), "import failed on wasm: {imp_w}");
    assert!(!is_err(&imp_n, -32602), "import failed on native: {imp_n}");
    assert_eq!(imp_w["result"]["imported"], imp_n["result"]["imported"]);

    let (mut tw_after, mut tn_after) =
        both_rpc(&h, "transaction.thread", json!({ "conversation": conv })).await;
    strip_volatile(&mut tw_after);
    strip_volatile(&mut tn_after);
    normalize_message_ids(&mut tw_after);
    normalize_message_ids(&mut tn_after);
    assert_eq!(tw_after, tn_after);
    let cards_after = tw_after["result"]["cards"].as_array().unwrap();
    let card_v1_after = cards_after
        .iter()
        .find(|c| c["record_id"].as_str() == Some(&rec_id_v1))
        .expect("card v1 exists after import");
    assert_eq!(
        card_v1_after["verified"], true,
        "superseded request version card must be verified after import"
    );
}

#[tokio::test]
async fn scenario_167_every_new_verb_refused_over_wire_parity() {
    let h = harness().await;
    for method in [
        "agreement.accept",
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
        "step.add",
        "step.list",
        "step.verify",
        "step.ping",
        "deal.decline",
        "deal.ping",
    ] {
        let (w, n) =
            h.wire_invoke(syneroym_roym_core::services::TRANSACTION, &env(method, json!({}))).await;
        assert_eq!(w, n, "{method}");
        assert_eq!(w["error"]["code"], -32013, "{method}: {w}");
    }
}

#[tokio::test]
async fn scenario_168_transaction_export_import_full_vertical_parity() {
    let h = harness().await;
    enrol_signing(&h, "conversation").await;
    enrol_signing(&h, "transaction").await;
    let conv = open_conv(&h, &peer_did()).await;

    // Create request, quote, and agreement
    let (req_id, _req_env) = setup_peer_request(&h, &conv).await;

    let q_params = valid_quote_params(&conv, &req_id);
    let (qw, _) = both_rpc(&h, "quote.set", q_params).await;
    let quote_rec_id = qw["result"]["record_id"].as_str().unwrap().to_string();
    let quote_id = qw["result"]["quote_id"].as_str().unwrap().to_string();

    let (gq, _) = both_rpc(&h, "quote.get", json!({ "quote_id": quote_id })).await;
    let env: syneroym_signed_record::Envelope =
        serde_json::from_str(gq["result"]["envelope"].as_str().unwrap()).unwrap();
    let terms = env.payload["terms"].clone();

    let (agr_id, agr_env) = peer_counterparty_receipt(
        &conv,
        &quote_rec_id,
        &peer_did(),
        &owner_did(),
        terms.clone(),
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
    both_rpc(&h, "transaction.sync", json!({ "conversation": conv, "full": true })).await;

    // Payment ack + correction. `observed_at_secs` is given explicitly so
    // both builds sign an identical payload -- left to default, each
    // build's own `clock::now_secs()` read could straddle a second and
    // sign a different one.
    let (p1w, p1n) = both_rpc(
        &h,
        "payment.acknowledge",
        json!({
            "agreement": quote_rec_id, "commitment_id": "c2", "method": "cash", "reference": "tx-1",
            "observed_at_secs": 1_002_000,
        }),
    )
    .await;
    let p1_rec_w = p1w["result"]["record_id"].as_str().unwrap().to_string();
    let p1_rec_n = p1n["result"]["record_id"].as_str().unwrap().to_string();
    assert_eq!(p1_rec_w, p1_rec_n);
    both_rpc(
        &h,
        "payment.acknowledge",
        json!({
            "agreement": quote_rec_id, "commitment_id": "c2", "method": "cash", "reference": "tx-1-corr",
            "observed_at_secs": 1_002_100, "supersedes": p1_rec_w,
        }),
    )
    .await;

    // Fulfilment
    both_rpc(&h, "fulfilment.sign", json!({ "agreement": quote_rec_id, "commitment_id": "c1" }))
        .await;

    // Snapshot before export
    let (mut bw_before, mut bn_before) =
        both_rpc(&h, "agreement.get", json!({ "agreement": quote_rec_id })).await;
    strip_volatile(&mut bw_before);
    strip_volatile(&mut bn_before);
    assert_eq!(bw_before, bn_before);

    let (mut pw_before, mut pn_before) =
        both_rpc(&h, "payment.get", json!({ "agreement": quote_rec_id, "commitment_id": "c2" }))
            .await;
    strip_volatile(&mut pw_before);
    strip_volatile(&mut pn_before);
    assert_eq!(pw_before, pn_before);

    // Export and import
    let (exp_w, exp_n) = both_rpc(&h, "transaction.export", json!({})).await;
    let imp_w = one_rpc(&h, true, "transaction.import", json!({ "bundle": exp_w["result"] })).await;
    let imp_n =
        one_rpc(&h, false, "transaction.import", json!({ "bundle": exp_n["result"] })).await;
    assert!(!is_err(&imp_w, -32602));
    assert!(!is_err(&imp_n, -32602));

    // Assert states after import match before
    let (mut bw_after, mut bn_after) =
        both_rpc(&h, "agreement.get", json!({ "agreement": quote_rec_id })).await;
    strip_volatile(&mut bw_after);
    strip_volatile(&mut bn_after);
    assert_eq!(bw_after, bw_before);
    assert_eq!(bn_after, bn_before);

    let (mut pw_after, mut pn_after) =
        both_rpc(&h, "payment.get", json!({ "agreement": quote_rec_id, "commitment_id": "c2" }))
            .await;
    strip_volatile(&mut pw_after);
    strip_volatile(&mut pn_after);
    assert_eq!(pw_after, pw_before);
    assert_eq!(pn_after, pn_before);
}

#[tokio::test]
async fn scenario_169_signed_export_manifest_tampering_refused_parity() {
    let h = harness().await;
    enrol_signing(&h, "conversation").await;
    enrol_signing(&h, "transaction").await;

    let (exp_w, exp_n) = both_rpc(&h, "transaction.export", json!({})).await;
    let bundle_w = exp_w["result"].clone();
    let bundle_n = exp_n["result"].clone();

    // Must carry manifest_signature from owner_did
    assert!(bundle_w["manifest_signature"].is_string());
    assert!(bundle_n["manifest_signature"].is_string());
    let sig_env_w: syneroym_signed_record::Envelope =
        serde_json::from_str(bundle_w["manifest_signature"].as_str().unwrap()).unwrap();
    assert_eq!(sig_env_w.issuer, owner_did());

    // 1. Unsigned bundle is refused
    let mut unsigned_bundle = bundle_w.clone();
    unsigned_bundle.as_object_mut().unwrap().remove("manifest_signature");
    let bad1_w =
        one_rpc(&h, true, "transaction.import", json!({ "bundle": unsigned_bundle })).await;
    let bad1_n =
        one_rpc(&h, false, "transaction.import", json!({ "bundle": unsigned_bundle })).await;
    assert!(is_err(&bad1_w, -32602));
    assert!(is_err(&bad1_n, -32602));

    // 2. Flipped digest in manifest is refused
    let mut bad_digest_bundle = bundle_w.clone();
    let sections = bad_digest_bundle["manifest"]["sections"].as_object_mut().unwrap();
    let first_key = sections.keys().next().cloned().unwrap();
    let sec = sections.get_mut(&first_key).unwrap();
    let digest_str = sec["digest"].as_str().unwrap();
    let mut d_chars: Vec<char> = digest_str.chars().collect();
    d_chars[10] = if d_chars[10] == 'a' { 'b' } else { 'a' };
    sec["digest"] = json!(d_chars.into_iter().collect::<String>());
    let bad2_w =
        one_rpc(&h, true, "transaction.import", json!({ "bundle": bad_digest_bundle })).await;
    let bad2_n =
        one_rpc(&h, false, "transaction.import", json!({ "bundle": bad_digest_bundle })).await;
    assert!(is_err(&bad2_w, -32602));
    assert!(is_err(&bad2_n, -32602));

    // 3. Re-signed manifest from another identity is refused
    let other_key = Identity::generate().unwrap();
    let other_did = syneroym_identity::substrate::derive_did_key(&other_key.public_key());
    let mut forged_bundle = bundle_w.clone();
    let draft = syneroym_signed_record::RecordDraft {
        version: syneroym_roym_core::backup::BUNDLE_MANIFEST_VERSION,
        record_type: syneroym_roym_core::record::RECORD_BUNDLE_MANIFEST.to_string(),
        subject: other_did.clone(),
        payload: forged_bundle["manifest"].clone(),
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut f_env, f_bytes) =
        syneroym_signed_record::Envelope::unsigned(draft, other_did, None, 1_000_000).unwrap();
    f_env.attach_signature(z32::encode(&other_key.sign(&f_bytes).to_bytes())).unwrap();
    forged_bundle["manifest_signature"] = json!(f_env.to_json().unwrap());
    let bad3_w = one_rpc(&h, true, "transaction.import", json!({ "bundle": forged_bundle })).await;
    let bad3_n = one_rpc(&h, false, "transaction.import", json!({ "bundle": forged_bundle })).await;
    assert!(is_err(&bad3_w, -32602));
    assert!(is_err(&bad3_n, -32602));
}

#[tokio::test]
async fn scenario_170_exchange_export_is_signed_and_imports_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;

    let (exp_w, exp_n) = both_rpc(&h, "exchange.export", json!({})).await;
    let bundle_w = exp_w["result"].clone();
    let bundle_n = exp_n["result"].clone();

    // Must carry manifest_signature from owner_did, and verify.
    assert!(bundle_w["manifest_signature"].is_string(), "wasm: {bundle_w}");
    assert!(bundle_n["manifest_signature"].is_string(), "native: {bundle_n}");
    let sig_env_w: syneroym_signed_record::Envelope =
        serde_json::from_str(bundle_w["manifest_signature"].as_str().unwrap()).unwrap();
    assert_eq!(sig_env_w.issuer, owner_did());

    let imp_w = one_rpc(&h, true, "exchange.import", json!({ "bundle": bundle_w.clone() })).await;
    let imp_n = one_rpc(&h, false, "exchange.import", json!({ "bundle": bundle_n })).await;
    assert!(!is_err(&imp_w, -32602), "wasm: {imp_w}");
    assert!(!is_err(&imp_n, -32602), "native: {imp_n}");

    // An unsigned copy is refused.
    let mut unsigned_bundle = bundle_w;
    unsigned_bundle.as_object_mut().unwrap().remove("manifest_signature");
    let bad_w = one_rpc(&h, true, "exchange.import", json!({ "bundle": unsigned_bundle })).await;
    assert!(is_err(&bad_w, -32602), "wasm: {bad_w}");
}

fn section_names(bundle: &Value) -> Vec<String> {
    bundle["manifest"]["sections"]
        .as_object()
        .expect("bundle manifest sections")
        .keys()
        .cloned()
        .collect()
}

#[tokio::test]
async fn membership_and_exchange_bundles_carry_their_own_sections_and_restore_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    publish_offering_to_primary(&h, "hedge-restore-bundle", "Hedge trimming").await;

    let reader = "did:key:zBundleReader";
    let (add_w, add_n) = both_rpc(
        &h,
        "membership.add-reader",
        json!({ "address": reader, "label": "Bundle reader" }),
    )
    .await;
    assert_eq!(stripped(&add_w), stripped(&add_n));
    let (mw, mn) = both_rpc(&h, "membership.export", json!({})).await;
    let (dw, dn) = both_rpc(&h, "exchange.export", json!({})).await;
    assert_eq!(stripped(&mw), stripped(&mn));
    assert_eq!(stripped(&dw), stripped(&dn));
    assert_eq!(
        section_names(&mw["result"]),
        [
            "authority_decisions",
            "authority_settings",
            "credentials",
            "members",
            "readers",
            "revocations"
        ]
    );
    assert_eq!(
        section_names(&dw["result"]),
        [
            "exchange_settings",
            "held_memberships",
            "hide_decisions",
            "publication_log",
            "publications",
            "published_to",
            "publishers",
            "removed_signers",
            "sources",
            "trusted_authorities",
            "withdrawals"
        ]
    );

    let h2 = harness().await;
    let (imw, imn) = both_rpc(&h2, "membership.import", json!({ "bundle": mw["result"] })).await;
    assert_eq!(stripped(&imw), stripped(&imn));
    assert!(imw["result"].is_object(), "membership import wasm: {imw}");
    let (readers_w, readers_n) = both_rpc(&h2, "membership.readers", json!({})).await;
    assert_eq!(stripped(&readers_w), stripped(&readers_n));
    assert_eq!(readers_w["result"]["readers"][0]["address"], reader, "{readers_w}");
    let (idw, idn) = both_rpc(&h2, "exchange.import", json!({ "bundle": dw["result"] })).await;
    assert_eq!(stripped(&idw), stripped(&idn));
    assert!(idw["result"]["reindexed"].as_u64().unwrap() >= 1, "{idw}");
    let (browse, _) = wire_invoke(
        &h2,
        syneroym_roym_core::services::EXCHANGE,
        &env("exchange.search", json!({ "query": json!({}) })),
    )
    .await;
    assert_eq!(browse["result"]["results"].as_array().unwrap().len(), 1, "{browse}");
}

#[tokio::test]
async fn wrong_service_bundles_are_refused_before_writing_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;

    let (mw, _) = both_rpc(&h, "membership.export", json!({})).await;
    let (dw, _) = both_rpc(&h, "exchange.export", json!({})).await;
    let before_membership =
        both_rpc(&h, "membership.settings", json!({})).await.0["result"].clone();
    let before_exchange = both_rpc(&h, "exchange.settings", json!({})).await.0["result"].clone();

    let (wb, wb_n) = both_rpc(&h, "exchange.import", json!({ "bundle": mw["result"] })).await;
    assert_eq!(stripped(&wb), stripped(&wb_n));
    assert_eq!(wb["error"]["code"], -32602, "{wb}");
    assert!(wb["error"]["message"].as_str().unwrap().contains("unknown section"), "{wb}");

    let (mb, mb_n) = both_rpc(&h, "membership.import", json!({ "bundle": dw["result"] })).await;
    assert_eq!(stripped(&mb), stripped(&mb_n));
    assert_eq!(mb["error"]["code"], -32602, "{mb}");
    assert!(mb["error"]["message"].as_str().unwrap().contains("unknown section"), "{mb}");

    let exchange_sections: BTreeMap<String, Vec<Value>> =
        serde_json::from_value(dw["result"]["sections"].clone()).unwrap();
    let mut old_sections = exchange_sections;
    if let Some(settings) = old_sections.remove("exchange_settings") {
        old_sections.insert("synorg".to_string(), settings);
    }
    if let Some(hides) = old_sections.remove("hide_decisions") {
        old_sections.insert("moderation_decisions".to_string(), hides);
    }
    let mut old_bundle = Bundle::new(owner_did(), 11, old_sections).unwrap();
    resign_bundle(&mut old_bundle, &h.owner, wall_now());
    let old_value = serde_json::to_value(&old_bundle).unwrap();

    for method in ["exchange.import", "membership.import"] {
        let (w, n) = both_rpc(&h, method, json!({ "bundle": old_value })).await;
        assert_eq!(stripped(&w), stripped(&n), "{method}");
        assert_eq!(w["error"]["code"], -32602, "{method}: {w}");
        assert!(
            w["error"]["message"].as_str().unwrap().contains("unknown section"),
            "{method}: {w}"
        );
    }

    let after_membership = both_rpc(&h, "membership.settings", json!({})).await.0["result"].clone();
    let after_exchange = both_rpc(&h, "exchange.settings", json!({})).await.0["result"].clone();
    assert_eq!(after_membership, before_membership);
    assert_eq!(after_exchange, before_exchange);

    // A version-1 membership bundle is refused before any row is written.
    let (mw, _) = both_rpc(&h, "membership.export", json!({})).await;
    let membership_sections: BTreeMap<String, Vec<Value>> =
        serde_json::from_value(mw["result"]["sections"].clone()).unwrap();
    let mut old_sections = membership_sections;
    old_sections.insert(
        "readers".to_string(),
        vec![json!({
            "id": "did:key:zOldReader",
            "payload": { "address": "did:key:zOldReader", "label": "Old", "added_at_secs": 1 }
        })],
    );
    let mut old_bundle = Bundle::new(owner_did(), 1, old_sections).unwrap();
    resign_bundle(&mut old_bundle, &h.owner, wall_now());
    let old_value = serde_json::to_value(&old_bundle).unwrap();
    let (refused_w, refused_n) =
        both_rpc(&h, "membership.import", json!({ "bundle": old_value })).await;
    assert_eq!(stripped(&refused_w), stripped(&refused_n));
    assert_eq!(refused_w["error"]["code"], -32602, "{refused_w}");
    let (after_readers, _) = both_rpc(&h, "membership.readers", json!({})).await;
    assert!(after_readers["result"]["readers"].is_array(), "{after_readers}");
    assert!(
        !after_readers["result"]["readers"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["address"] == "did:key:zOldReader"),
        "{after_readers}"
    );
}

#[tokio::test]
async fn published_to_and_withdrawal_marks_are_backed_up_and_bounded_parity() {
    use super::fixtures_status::seed_service_rows;

    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    let now = wall_now();
    let mut params = want_params("published-to-want", "Rice", now);
    params["categories"] = json!(["gardening"]);
    let (want_id, _gw, _) = set_and_get(&h, params).await;

    // Publish to one exchange through the client half.
    let source = "did:key:hForeignWire";
    let (pw, pn) = both_rpc(
        &h,
        "exchange.publish-to-source",
        json!({ "source": source, "intent_id": want_id }),
    )
    .await;
    assert!(pw["result"]["intent_id"].is_string(), "wasm: {pw}");
    assert!(pn["result"]["intent_id"].is_string(), "native: {pn}");
    let (rows_w, rows_n) =
        both_rpc(&h, "exchange.published-to", json!({ "intent_id": want_id })).await;
    assert_eq!(stripped(&rows_w), stripped(&rows_n));
    let rows = rows_w["result"]["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 1, "{rows_w}");
    assert_eq!(rows[0]["address"], json!(source));
    assert_eq!(rows[0]["withdrawn"], json!(false));

    // Withdraw it: the same publish-to-source sends the withdrawn version and
    // marks the row withdrawn.
    both_rpc(&h, "intent.withdraw", json!({ "intent_id": want_id })).await;
    let (gw, _) = both_rpc(&h, "intent.get", json!({ "intent_id": want_id })).await;
    assert!(gw["result"]["envelope"].is_string(), "{gw}");
    let (pw, pn) = both_rpc(
        &h,
        "exchange.publish-to-source",
        json!({ "source": source, "intent_id": want_id }),
    )
    .await;
    assert!(pw.get("error").is_none(), "withdrawn publish wasm: {pw}");
    assert!(pn.get("error").is_none(), "withdrawn publish native: {pn}");
    let (rows_w, _) = both_rpc(&h, "exchange.published-to", json!({ "intent_id": want_id })).await;
    assert_eq!(rows_w["result"]["rows"][0]["withdrawn"], json!(true), "{rows_w}");

    // A 17th new address is refused before the remote call.
    let (cap_id, _, _) = set_and_get(&h, want_params("cap-want", "Cap", now)).await;
    let seeded: Vec<(String, Vec<u8>)> = (0..16)
        .map(|i| {
            let address = format!("did:key:zCapExchange{i}");
            let row = json!({
                "intent_id": cap_id,
                "address": address,
                "kind": "want",
                "closes_at_secs": now + 86_400,
                "record_id": "rec_cap",
                "published_at_secs": now,
                "checked_at_secs": 0,
                "withdrawn": false,
                "done": false
            });
            (format!("{cap_id}|{address}"), serde_json::to_vec(&row).unwrap())
        })
        .collect();
    for wasm in [true, false] {
        seed_service_rows(&h, wasm, "exchange", "published_to", &seeded).await;
    }
    let (limit_w, limit_n) = both_rpc(
        &h,
        "exchange.publish-to-source",
        json!({ "source": "did:key:zCapNewExchange", "intent_id": cap_id }),
    )
    .await;
    assert_eq!(stripped(&limit_w), stripped(&limit_n));
    assert_eq!(limit_w["error"]["data"]["code"], "published-to-limit", "{limit_w}");

    // The backup carries both sections and a version-11 bundle is refused.
    let (dw, _dn) = both_rpc(&h, "exchange.export", json!({})).await;
    let names = section_names(&dw["result"]);
    assert!(names.contains(&"published_to".to_string()), "{names:?}");
    assert!(names.contains(&"withdrawals".to_string()), "{names:?}");
    let sections: BTreeMap<String, Vec<Value>> =
        serde_json::from_value(dw["result"]["sections"].clone()).unwrap();
    let mut old_bundle = Bundle::new(owner_did(), 11, sections).unwrap();
    resign_bundle(&mut old_bundle, &h.owner, now);
    let old_value = serde_json::to_value(&old_bundle).unwrap();
    let (refused_w, refused_n) =
        both_rpc(&h, "exchange.import", json!({ "bundle": old_value })).await;
    assert_eq!(stripped(&refused_w), stripped(&refused_n));
    assert_eq!(refused_w["error"]["code"], -32602, "{refused_w}");
    assert!(
        refused_w["error"]["message"].as_str().unwrap().contains("schema version"),
        "{refused_w}"
    );
}
