#![allow(
    clippy::cognitive_complexity,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    dead_code
)]
//! A real issuer node reissues an EEP for a stranger whose endorsement and
//! request were signed outside any node, and signs one refusal.

use std::time::Duration;

use serde_json::{Value, json};
use syneroym_identity::{Identity, substrate};
use syneroym_roym_core::{
    eep::transfer::{EepEndorsementPayload, EepReissueRequestPayload, MAX_ENDORSEMENT_LIFE_SECS},
    record::{Envelope, RECORD_EEP_ENDORSEMENT, RECORD_EEP_REISSUE_REQUEST, RecordDraft},
};

mod common;

use common::{
    roym::{roym_artifacts_present, wait_until},
    roym_flow::{issue_eep_to_holder, publish_offering, setup_mixed_fixture, stranger_wire_invoke},
};

const OBLIGATION_INTERFACE: &str = "syneroym-roym:obligation/api@0.1.0";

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

fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs()
}

struct Parties {
    a_id: Identity,
    a_did: String,
    b_id: Identity,
    b_did: String,
    issuer: String,
    version_env: String,
    eep_id: String,
    version: u32,
    eep_record: String,
    expiry: u64,
}

fn endorsement(p: &Parties, agreement: &str, reply_to: &str, now: u64) -> String {
    let valid_until = now + MAX_ENDORSEMENT_LIFE_SECS.min(29 * 86_400);
    let end = EepEndorsementPayload {
        eep_id: p.eep_id.clone(),
        version: p.version,
        eep_record: p.eep_record.clone(),
        issuer_did: p.issuer.clone(),
        from_did: p.a_did.clone(),
        to_did: p.b_did.clone(),
        part_minor: None,
        agreement: agreement.to_string(),
        commitment_id: "c1".to_string(),
        valid_until_secs: valid_until,
        after_refusals: Vec::new(),
        reply_to: reply_to.to_string(),
    };
    sign_with(
        &p.a_id,
        &p.a_did,
        RECORD_EEP_ENDORSEMENT,
        &p.eep_id,
        serde_json::to_value(&end).unwrap(),
        now,
        Some(p.expiry.max(valid_until)),
    )
}

fn request(p: &Parties, endorsement_env: &str, reply_to: &str, now: u64) -> (String, String) {
    let end = Envelope::from_json(endorsement_env).unwrap();
    let payload = EepReissueRequestPayload {
        eep_id: p.eep_id.clone(),
        version: p.version,
        eep_record: p.eep_record.clone(),
        endorsement: end.record_id().unwrap(),
        reply_to: reply_to.to_string(),
    };
    let env = sign_with(
        &p.b_id,
        &p.b_did,
        RECORD_EEP_REISSUE_REQUEST,
        &p.eep_id,
        serde_json::to_value(&payload).unwrap(),
        now,
        None,
    );
    let id = Envelope::from_json(&env).unwrap().record_id().unwrap();
    (env, id)
}

async fn reissue(registry: &str, p: &Parties, req: &str, endorsement_env: &str) -> Value {
    stranger_wire_invoke(
        registry,
        &p.issuer,
        OBLIGATION_INTERFACE,
        "obligation.reissue",
        json!({
            "request": req,
            "version": p.version_env,
            "endorsement": endorsement_env,
            "refusals": [],
            "first_deposit": null,
        }),
    )
    .await
}

fn eeps_section(bundle: &Value) -> Vec<Value> {
    bundle["sections"]["eeps"].as_array().cloned().unwrap_or_default()
}

fn ids_with_prefix(section: &[Value], prefix: &str) -> Vec<String> {
    section
        .iter()
        .filter_map(|r| r["id"].as_str().map(str::to_string))
        .filter(|id| id.starts_with(prefix))
        .collect()
}

struct Setup {
    f: common::roym_flow::MixedFixture,
    p: Parties,
    a_addr: String,
    b_addr: String,
    registry: String,
    eep_id: String,
    now: u64,
}

async fn setup_parties()
-> (common::roym_flow::MixedFixture, Parties, String, String, String, String, u64) {
    let f = setup_mixed_fixture().await;
    publish_offering(&f.node_y).await;
    let (eep_id, version_record) =
        issue_eep_to_holder(&f.node_y, &f.node_x, &f.req_x, &f.conv_x).await;
    let issuer_did = f.node_y.dids["obligation"].clone();
    let registry = f.node_x.registry_url.clone();
    let version_env = f.node_y.rpc_ok("eep.get", json!({ "eep_id": eep_id })).await["latest"]
        ["envelope"]
        .as_str()
        .unwrap()
        .to_string();
    let version_payload = Envelope::from_json(&version_env).unwrap().payload;
    let version = version_payload["version"].as_u64().unwrap() as u32;
    let expiry = version_payload["expires_at_secs"].as_u64().unwrap();
    let a_id = Identity::from_bytes(&f.node_x.owner.to_bytes());
    let a_did = substrate::derive_did_key(&a_id.public_key());
    let b_id = Identity::generate().unwrap();
    let b_did = substrate::derive_did_key(&b_id.public_key());
    let a_addr = f.node_x.dids["obligation"].clone();
    let b_addr = "did:key:roym-obligation-bob".to_string();
    let now = unix_now() + 2;
    let p = Parties {
        a_id,
        a_did,
        b_id,
        b_did,
        issuer: issuer_did,
        version_env,
        eep_id: eep_id.clone(),
        version,
        eep_record: version_record,
        expiry,
    };
    (f, p, a_addr, b_addr, registry, eep_id, now)
}

#[tokio::test]
async fn a_real_issuer_node_reissues_for_a_stranger_and_signs_one_refusal() {
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let (f, p, a_addr, b_addr, registry, eep_id, now) = setup_parties().await;
    let version_env_payload = Envelope::from_json(&p.version_env).unwrap();
    let _ = version_env_payload;
    let end1 = endorsement(&p, "rec_reissue_e2e", &a_addr, now);
    let (req1, _req1_id) = request(&p, &end1, &b_addr, now);
    let resp = reissue(&registry, &p, &req1, &end1).await;
    assert!(resp.get("error").is_none(), "reissue: {resp}");
    let issued = wait_until(Duration::from_secs(180), || {
        let node = &f.node_y;
        let eep_id = eep_id.clone();
        async move {
            let out = node.rpc_ok("eep.get", json!({ "eep_id": eep_id })).await;
            out["versions"].as_array().is_some_and(|v| v.len() == 2)
        }
    })
    .await;
    assert!(issued, "issuer signs version 2");

    // Two different reply_to addresses give two distinct out row keys.
    let bundle = f.node_y.rpc_ok("obligation.export", json!({})).await;
    let section = eeps_section(&bundle);
    let outs = ids_with_prefix(&section, "out:");
    assert!(outs.iter().any(|id| id.contains(":0:1")), "address 0 row: {outs:?}");
    assert!(outs.iter().any(|id| id.contains(":1:1")), "address 1 row: {outs:?}");
    let mut sorted = outs.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), outs.len(), "out row ids are unique");

    // Equal reply_to addresses produce one set of rows (address 0 only).
    let equal_now = now + 3;
    let (eq_req, eq_id) = request(&p, &end1, &a_addr, equal_now);
    let resp = reissue(&registry, &p, &eq_req, &end1).await;
    assert!(resp.get("error").is_none(), "repeat to equal address: {resp}");
    let eq_seen = wait_until(Duration::from_secs(120), || {
        let node = &f.node_y;
        let req_id = eq_id.clone();
        async move {
            let bundle = node.rpc_ok("obligation.export", json!({})).await;
            ids_with_prefix(&eeps_section(&bundle), "out:")
                .iter()
                .any(|id| id.contains(&format!("{req_id}:0:")))
        }
    })
    .await;
    assert!(eq_seen, "answer sent to the equal address");
    let bundle = f.node_y.rpc_ok("obligation.export", json!({})).await;
    let eq_outs: Vec<String> = ids_with_prefix(&eeps_section(&bundle), "out:")
        .into_iter()
        .filter(|id| id.contains(&eq_id))
        .collect();
    assert!(!eq_outs.is_empty());
    assert!(eq_outs.iter().all(|id| !id.contains(":1:")), "only address 0: {eq_outs:?}");

    // A second endorsement of the same version gets one signed refusal.
    let now2 = now + 5;
    let end2 = endorsement(&p, "rec_reissue_e2e_2", &a_addr, now2);
    let (req2, _req2_id) = request(&p, &end2, &b_addr, now2);
    let resp = reissue(&registry, &p, &req2, &end2).await;
    assert!(resp.get("error").is_none(), "loser request: {resp}");
    let refused = wait_until(Duration::from_secs(180), || {
        let node = &f.node_y;
        async move {
            let bundle = node.rpc_ok("obligation.export", json!({})).await;
            !ids_with_prefix(&eeps_section(&bundle), "refsig:").is_empty()
        }
    })
    .await;
    assert!(refused, "issuer signs the refusal");
    let bundle = f.node_y.rpc_ok("obligation.export", json!({})).await;
    let refs = ids_with_prefix(&eeps_section(&bundle), "refsig:");
    assert_eq!(refs.len(), 1, "one refusal signed");

    // The stored refusal of the version is sent again to a later loser.
    let now3 = now + 7;
    let end3 = endorsement(&p, "rec_reissue_e2e_3", &a_addr, now3);
    let (req3, req3_id) = request(&p, &end3, &b_addr, now3);
    let resp = reissue(&registry, &p, &req3, &end3).await;
    assert!(resp.get("error").is_none(), "later loser: {resp}");
    let sent = wait_until(Duration::from_secs(120), || {
        let node = &f.node_y;
        let req_id = req3_id.clone();
        async move {
            let bundle = node.rpc_ok("obligation.export", json!({})).await;
            ids_with_prefix(&eeps_section(&bundle), "out:").iter().any(|id| id.contains(&req_id))
        }
    })
    .await;
    assert!(sent, "stored refusal sent to the later loser");
}
