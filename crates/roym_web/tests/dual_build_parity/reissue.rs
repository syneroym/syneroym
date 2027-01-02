//! EEP transfer parity: one whole transfer, one partial transfer and one
//! refusal produce identical record payloads in the WASM and native builds.

use std::sync::Arc;

use serde_json::{Value, json};
use syneroym_core::dht_registry::{MasterAnchorPayload, MasterAnchorResolver, RevocationReader};
use syneroym_identity::{Identity, substrate};
use syneroym_roym_core::{
    eep::{
        self,
        transfer::{EepEndorsementPayload, EepReissueRequestPayload, MAX_ENDORSEMENT_LIFE_SECS},
    },
    record::{Envelope, RECORD_EEP_ENDORSEMENT, RECORD_EEP_REISSUE_REQUEST, RecordDraft},
    services,
};

use super::{
    fixtures::{env, peer_did, sign_as_peer, wall_now},
    helpers::harness,
};

fn sign_with(
    id: &Identity,
    did: &str,
    record_type: &str,
    subject: &str,
    payload: Value,
    issued_at: u64,
    expires_at: Option<u64>,
) -> String {
    let draft = RecordDraft {
        version: 1,
        record_type: record_type.to_string(),
        subject: subject.to_string(),
        payload,
        expires_at_secs: expires_at,
        supersedes: None,
    };
    let (mut env, bytes) = Envelope::unsigned(draft, did.to_string(), None, issued_at).unwrap();
    env.attach_signature(z32::encode(&id.sign(&bytes).to_bytes())).unwrap();
    env.to_json().unwrap()
}

fn new_identity() -> (Identity, String) {
    let id = Identity::generate().unwrap();
    let did = substrate::derive_did_key(&id.public_key());
    (id, did)
}

fn issue_params(holder: &str, agreement: &str, transferable: bool) -> Value {
    json!({
        "agreement": agreement,
        "commitment_id": "c1",
        "holder_did": holder,
        "currency": "INR",
        "face_value_minor": 20_000,
        "expires_in_secs": 40 * 24 * 60 * 60,
        "transferable": transferable,
    })
}

fn endorsement(
    holder_did: &str,
    issuer_did: &str,
    to_did: &str,
    version_env: &str,
    part_minor: Option<i64>,
    agreement: &str,
    issued_at: u64,
) -> String {
    let env = Envelope::from_json(version_env).unwrap();
    let payload: Value = env.payload.clone();
    let eep_id = payload["eep_id"].as_str().unwrap();
    let version = payload["version"].as_u64().unwrap() as u32;
    let valid_until = issued_at + MAX_ENDORSEMENT_LIFE_SECS.min(29 * 24 * 60 * 60);
    let expires_at = payload["expires_at_secs"].as_u64().unwrap().max(valid_until);
    let payload = EepEndorsementPayload {
        eep_id: eep_id.to_string(),
        version,
        eep_record: env.record_id().unwrap(),
        issuer_did: issuer_did.to_string(),
        from_did: holder_did.to_string(),
        to_did: to_did.to_string(),
        part_minor,
        agreement: agreement.to_string(),
        commitment_id: "c1".to_string(),
        valid_until_secs: valid_until,
        after_refusals: Vec::new(),
        reply_to: "did:key:zAliceObl".to_string(),
    };
    sign_as_peer(
        RECORD_EEP_ENDORSEMENT,
        1,
        eep_id,
        serde_json::to_value(&payload).unwrap(),
        Some(expires_at),
        issued_at,
    )
}

fn request(signer: &Identity, signer_did: &str, endorsement_env: &str, issued_at: u64) -> String {
    let end = Envelope::from_json(endorsement_env).unwrap();
    let end_payload = &end.payload;
    let payload = EepReissueRequestPayload {
        eep_id: end_payload["eep_id"].as_str().unwrap().to_string(),
        version: end_payload["version"].as_u64().unwrap() as u32,
        eep_record: end_payload["eep_record"].as_str().unwrap().to_string(),
        endorsement: end.record_id().unwrap(),
        reply_to: "did:key:zBobObl".to_string(),
    };
    sign_with(
        signer,
        signer_did,
        RECORD_EEP_REISSUE_REQUEST,
        &payload.eep_id,
        serde_json::to_value(&payload).unwrap(),
        issued_at,
        None,
    )
}

fn payload_of_env(row: &Value) -> Value {
    let text = row["payload"]["envelope"].as_str().unwrap();
    Envelope::from_json(text).unwrap().payload
}

fn ver_payloads(section: &Value) -> Vec<Value> {
    let mut out: Vec<Value> = section
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["id"].as_str().is_some_and(|id| id.starts_with("ver:")))
        .map(payload_of_env)
        .collect();
    out.sort_by_key(|p| {
        (p["eep_id"].as_str().unwrap_or("").to_string(), p["version"].as_u64().unwrap_or(0))
    });
    out
}

fn refsig_payloads(section: &Value) -> Vec<Value> {
    let mut out: Vec<Value> = section
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["id"].as_str().is_some_and(|id| id.starts_with("refsig:")))
        .map(payload_of_env)
        .collect();
    out.sort_by_key(|p| {
        (p["eep_id"].as_str().unwrap_or("").to_string(), p["version"].as_u64().unwrap_or(0))
    });
    out
}

fn build_calls(
    issued: &[String],
    owner: &str,
    alice: &str,
    bob_id: &Identity,
    bob_did: &str,
    now: u64,
) -> Vec<Value> {
    let mut calls = Vec::new();
    for (idx, (agreement, part)) in
        [("rec_parity_reissue_whole", None), ("rec_parity_reissue_part", Some(8_000))]
            .into_iter()
            .enumerate()
    {
        let version = &issued[idx];
        let end = endorsement(alice, owner, bob_did, version, part, agreement, now);
        let req = request(bob_id, bob_did, &end, now);
        calls.push(json!({
            "request": req,
            "version": version,
            "endorsement": end,
            "refusals": [],
            "first_deposit": null,
        }));
    }
    let nt_end = endorsement(alice, owner, bob_did, &issued[2], None, "rec_parity_reissue_nt", now);
    let nt_req = request(bob_id, bob_did, &nt_end, now);
    calls.push(json!({
        "request": nt_req,
        "version": issued[2],
        "endorsement": nt_end,
        "refusals": [],
        "first_deposit": null,
    }));
    calls
}

async fn export_both(h: &super::helpers::Harness) -> (Value, Value) {
    let (w, _) = h.local_invoke(services::OBLIGATION, &env("obligation.export", json!({}))).await;
    let (_, n) = h.local_invoke(services::OBLIGATION, &env("obligation.export", json!({}))).await;
    (w, n)
}

#[derive(Debug)]
struct EmptyAnchors;

#[async_trait::async_trait]
impl MasterAnchorResolver for EmptyAnchors {
    async fn resolve_master_anchor(
        &self,
        master_id: &str,
    ) -> Result<MasterAnchorPayload, anyhow::Error> {
        self.resolve_master_anchor_any_age(master_id).await
    }

    async fn resolve_master_anchor_any_age(
        &self,
        _master_id: &str,
    ) -> Result<MasterAnchorPayload, anyhow::Error> {
        Ok(MasterAnchorPayload {
            revoked_keys: Vec::new(),
            timestamp: wall_now() * 1_000_000,
            ..Default::default()
        })
    }
}

fn install_anchor_readers(h: &super::helpers::Harness) {
    let resolver = Arc::new(EmptyAnchors);
    if let Some(signer) = h.wasm.engine.record_signer.get() {
        signer.set_revocation_reader(Arc::new(RevocationReader::new(resolver.clone())));
    }
    for factory in &h.native_factories {
        if let Some(signer) = factory.record_signer() {
            signer.set_revocation_reader(Arc::new(RevocationReader::new(resolver.clone())));
        }
    }
}

#[tokio::test]
async fn both_builds_reissue_whole_and_partial_transfers_and_refuse_alike() {
    let h = harness().await;
    install_anchor_readers(&h);
    super::fixtures::enrol_signing(&h, "obligation").await;
    let alice = peer_did();
    let (bob_id, bob_did) = new_identity();
    let now = wall_now();

    // Issue three EEPs on the WASM build and import the same versions into
    // both stores.
    let mut issued = Vec::new();
    for (agreement, transferable) in [
        ("rec_parity_reissue_whole", true),
        ("rec_parity_reissue_part", true),
        ("rec_parity_reissue_nt", false),
    ] {
        let (w, _) = h
            .local_invoke(
                services::OBLIGATION,
                &env("obligation.issue", issue_params(&alice, agreement, transferable)),
            )
            .await;
        issued.push(w["result"]["envelope"].as_str().unwrap().to_string());
    }
    let (w_export, _) =
        h.local_invoke(services::OBLIGATION, &env("obligation.export", json!({}))).await;
    let bundle = w_export["result"].clone();
    for _ in 0..2 {
        let (w_imp, n_imp) = h
            .local_invoke(
                services::OBLIGATION,
                &env("obligation.import", json!({ "bundle": bundle.clone() })),
            )
            .await;
        assert_eq!(w_imp, n_imp);
        assert!(w_imp["result"].is_object(), "import: {w_imp}");
    }

    let owner = h.owner_did.clone();
    let calls = build_calls(&issued, &owner, &alice, &bob_id, &bob_did, now);
    for params in &calls {
        let (w, n) =
            h.local_invoke(services::OBLIGATION, &env("obligation.reissue", params.clone())).await;
        assert_eq!(w, n, "reissue: {w} / {n}");
        assert_eq!(w["result"], json!({}), "reissue: {w}");
    }
    for _ in 0..4 {
        let (w, n) =
            h.local_invoke(services::OBLIGATION, &env("obligation.drive", json!({}))).await;
        assert_eq!(w, n, "drive: {w} / {n}");
        assert!(w["result"].is_object(), "drive: {w}");
    }
    let (w_exp, n_exp) = export_both(&h).await;
    let w_vers = ver_payloads(&w_exp["result"]["sections"]["eeps"]);
    let n_vers = ver_payloads(&n_exp["result"]["sections"]["eeps"]);
    assert_eq!(w_vers, n_vers, "version payloads match");
    assert_eq!(w_vers.iter().filter(|p| p["cause"]["kind"] == "transferred").count(), 1);
    assert_eq!(w_vers.iter().filter(|p| p["cause"]["kind"] == "split").count(), 1);
    let w_refs = refsig_payloads(&w_exp["result"]["sections"]["eeps"]);
    let n_refs = refsig_payloads(&n_exp["result"]["sections"]["eeps"]);
    assert_eq!(w_refs, n_refs, "refusal payloads match");
    assert_eq!(w_refs.len(), 1);
    assert_eq!(w_refs[0]["reason"], "eep-not-transferable");
    let _ = eep::EEP_VERSION;
}
