//! Split and holdings end-to-end in both builds: holder requests, issuer
//! responses, and stored bundle rows match across WASM and native.

use serde_json::{Value, json};
use syneroym_roym_core::{
    eep::{self, requests},
    record::{self, Envelope},
    services,
};

use super::{
    fixtures::{both_rpc, enrol_signing, env, peer_did, sign_as_peer, wall_now},
    helpers::harness,
};

fn issued_version(holder: &str) -> Value {
    json!({
        "agreement": "rec_parity_split_agreement",
        "commitment_id": "c1",
        "holder_did": holder,
        "currency": "INR",
        "face_value_minor": 20_000,
        "expires_in_secs": eep::MIN_EEP_LIFE_SECS,
        "transferable": true,
    })
}

fn held_version(holder: &str) -> (String, String) {
    let at = wall_now();
    let eep_id = eep::eep_id(
        &peer_did(),
        &eep::Origin::Issued { agreement: "rec_parity_split_held", commitment_id: "c1" },
    )
    .unwrap();
    let expires_at = at + eep::MIN_EEP_LIFE_SECS;
    let env = sign_as_peer(
        record::RECORD_EEP,
        eep::EEP_VERSION,
        &eep_id,
        json!({
            "eep_id": eep_id,
            "version": 1,
            "prior": null,
            "status": "live",
            "issuer_did": peer_did(),
            "holder_did": holder,
            "issuer_address": "did:key:zPeerObligation",
            "currency": "INR",
            "face_value_minor": 20_000,
            "expires_at_secs": expires_at,
            "transferable": true,
            "cause": { "kind": "issued", "agreement": "rec_parity_split_held", "commitment_id": "c1" },
        }),
        Some(expires_at),
        at,
    );
    (eep_id, env)
}

fn peer_split_request(issuer: &str, version_env: &str, holder: &str) -> String {
    let at = wall_now();
    let env = Envelope::from_json(version_env).expect("version envelope");
    let eep_record = env.record_id().expect("version record id");
    let eep_id = env.payload["eep_id"].as_str().expect("eep_id");
    sign_as_peer(
        record::RECORD_EEP_SPLIT_REQUEST,
        requests::EEP_SPLIT_REQUEST_VERSION,
        eep_id,
        json!({
            "eep_id": eep_id,
            "version": 1,
            "eep_record": eep_record,
            "issuer_did": issuer,
            "parts": [
                { "face_value_minor": 8_000, "holder_did": null },
                { "face_value_minor": 12_000, "holder_did": null },
            ],
            "endorsement": null,
            "reply_to": holder,
        }),
        None,
        at,
    )
}

fn peer_holdings_request(issuer: &str, holder: &str) -> String {
    let at = wall_now();
    sign_as_peer(
        record::RECORD_EEP_HOLDINGS_REQUEST,
        requests::EEP_HOLDINGS_REQUEST_VERSION,
        issuer,
        json!({
            "issuer_did": issuer,
            "reply_to": holder,
        }),
        None,
        at,
    )
}

fn payload_of(text: &str) -> Value {
    Envelope::from_json(text).expect("an envelope").payload
}

fn rows_with_prefix<'a>(section: &'a Value, prefix: &str) -> Vec<&'a Value> {
    section
        .as_array()
        .expect("a section array")
        .iter()
        .filter(|row| row["id"].as_str().is_some_and(|id| id.starts_with(prefix)))
        .collect()
}

#[tokio::test]
async fn both_builds_split_and_answer_holdings_with_identical_payloads() {
    let h = harness().await;
    enrol_signing(&h, "obligation").await;

    // 1. Issuer issues an EEP to peer and shares it across both builds via bundle.
    let (wasm_issue, _) = h
        .local_invoke(services::OBLIGATION, &env("obligation.issue", issued_version(&peer_did())))
        .await;
    let issued = wasm_issue["result"]["envelope"].as_str().unwrap().to_string();
    let (wasm_export, _) =
        h.local_invoke(services::OBLIGATION, &env("obligation.export", json!({}))).await;
    let import = env("obligation.import", json!({ "bundle": wasm_export["result"].clone() }));
    let (wasm_import, native_import) = h.local_invoke(services::OBLIGATION, &import).await;
    assert_eq!(wasm_import, native_import);

    // 2. Peer requests a split: both builds sign closing v2 + 2 part v1s
    //    identically.
    let split_req = peer_split_request(&h.owner_did, &issued, "did:key:zPeerObligation");
    let split_call = env("obligation.split", json!({ "request": split_req, "version": issued }));
    let (w_split, n_split) = h.local_invoke(services::OBLIGATION, &split_call).await;
    assert_eq!(w_split, n_split, "split: {w_split} / {n_split}");
    assert_eq!(w_split["result"], json!({}));

    let (w_drive, n_drive) =
        h.local_invoke(services::OBLIGATION, &env("obligation.drive", json!({}))).await;
    assert_eq!(w_drive, n_drive, "drive: {w_drive} / {n_drive}");
    assert!(w_drive["result"].is_object(), "drive failed: {w_drive}");

    let (w_exp, n_exp) = both_rpc(&h, "obligation.export", json!({})).await;
    assert_eq!(
        rows_with_prefix(&w_exp["result"]["sections"]["eeps"], "ver:").len(),
        4,
        "v1 + closing v2 + 2 part v1s"
    );
    assert_eq!(rows_with_prefix(&n_exp["result"]["sections"]["eeps"], "ver:").len(), 4);
    for (w_row, n_row) in rows_with_prefix(&w_exp["result"]["sections"]["eeps"], "ver:")
        .iter()
        .zip(rows_with_prefix(&n_exp["result"]["sections"]["eeps"], "ver:"))
    {
        assert_eq!(w_row["id"], n_row["id"]);
        assert_eq!(
            payload_of(w_row["payload"]["envelope"].as_str().unwrap()),
            payload_of(n_row["payload"]["envelope"].as_str().unwrap())
        );
    }

    // 3. Holder side: receive peer EEP, then call split.request & holdings.request.
    let (held_eep, held_env) = held_version(&h.owner_did);
    let (w_rec, n_rec) = h
        .local_invoke(
            services::OBLIGATION,
            &env("obligation.receive", json!({ "envelope": held_env })),
        )
        .await;
    assert_eq!(w_rec, n_rec);

    let (w_sreq, n_sreq) = h
        .local_invoke(
            services::OBLIGATION,
            &env(
                "split.request",
                json!({ "eep_id": held_eep, "version": 1, "parts": [5_000, 15_000] }),
            ),
        )
        .await;
    assert!(w_sreq["result"]["record_id"].is_string(), "{w_sreq}");
    assert!(n_sreq["result"]["record_id"].is_string(), "{n_sreq}");

    let (w_hreq, n_hreq) = h
        .local_invoke(
            services::OBLIGATION,
            &env(
                "holdings.request",
                json!({ "issuer_did": peer_did(), "issuer_address": "did:key:zPeerObligation" }),
            ),
        )
        .await;
    assert!(w_hreq["result"]["record_id"].is_string(), "{w_hreq}");
    assert!(n_hreq["result"]["record_id"].is_string(), "{n_hreq}");

    // 4. Issuer handles obligation.holdings for peer: both builds answer
    //    identically and queue deliveries of the 2 live split parts.
    let holdings_req = peer_holdings_request(&h.owner_did, "did:key:zPeerObligation");
    let (w_hold, n_hold) = h
        .local_invoke(
            services::OBLIGATION,
            &env("obligation.holdings", json!({ "request": holdings_req })),
        )
        .await;
    assert_eq!(w_hold, n_hold, "holdings: {w_hold} / {n_hold}");
    assert_eq!(w_hold["result"], json!({}));

    let (w_list, n_list) = both_rpc(&h, "eep.list", json!({})).await;
    assert_eq!(w_list["result"]["issued"].as_array().unwrap().len(), 3);
    assert_eq!(n_list["result"]["issued"].as_array().unwrap().len(), 3);
}
