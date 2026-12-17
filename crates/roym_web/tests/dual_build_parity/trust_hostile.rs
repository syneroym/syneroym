//! A canned source with many distinct members and two full trusted pairs
//! per member, for the client's worst-case find bound: 70 envelopes and 70
//! full-evidence checks on the WASM build.

use std::sync::OnceLock;

use serde_json::{Value, json};
use syneroym_identity::{Identity, substrate::derive_did_key};
use syneroym_roym_core::{
    intent::{self, IntentKind},
    record,
};
use syneroym_signed_record::{Envelope, RecordDraft};

use super::{
    trust_ceiling::build_ceiling_evidence,
    trust_harness::{
        CANNED_EXPIRED_AT_SECS, CANNED_ISSUED_AT_SECS, CANNED_VALID_UNTIL_SECS,
        FORGED_ENVELOPE_SHAPES, browse_page, inner_method,
    },
};

const HOSTILE_PAIR_RESULTS: usize = 50;
const HOSTILE_FORGED_RESULTS: usize = 20;
const HOSTILE_TWO_PAIR_MEMBERS: usize = 35;
const HOSTILE_TRUSTED_ISSUERS: usize = 16;
const HOSTILE_REASON_LEN: usize = 1;
static HOSTILE_PAIRS_RESPONSE: OnceLock<String> = OnceLock::new();

fn hostile_issuer_identity(idx: usize) -> Identity {
    Identity::from_bytes(&[(120 + idx) as u8; 32])
}

pub(crate) fn hostile_issuer_did(idx: usize) -> String {
    derive_did_key(&hostile_issuer_identity(idx).public_key())
}

fn hostile_member_identity(idx: usize) -> Identity {
    Identity::from_bytes(&[(140 + idx) as u8; 32])
}

fn forged_result(r: usize) -> Value {
    json!({
        "intent_id": format!("forged-full-{r}"),
        "record_id": format!("forged-full-rec-{r}"),
        "envelope": FORGED_ENVELOPE_SHAPES[r % FORGED_ENVELOPE_SHAPES.len()],
        "issued_at_secs": CANNED_ISSUED_AT_SECS,
        "variant_ids": [],
        "area_match": { "kind": "not-queried" },
    })
}

fn hostile_member_result(r: usize) -> (String, String, Value) {
    let member_key = hostile_member_identity(r);
    let member_did = derive_did_key(&member_key.public_key());
    let slug = format!("hostile-pair-{r}");
    let lid = intent::derive_intent_id(&member_did, IntentKind::Offer, &slug).unwrap();
    let payload = json!({
        "intent_id": lid,
        "kind": "offer",
        "slug": slug,
        "title": format!("Hostile Result {r}"),
        "summary": "Neat hedges, fortnightly.",
        "lang": "en",
        "categories": ["gardening"],
        "conversation_address": "did:key:zConv",
        "status": "active",
    });
    let (mut env, bytes) = Envelope::unsigned(
        RecordDraft {
            version: intent::INTENT_VERSION,
            record_type: record::RECORD_INTENT.to_string(),
            subject: member_did.clone(),
            payload,
            expires_at_secs: None,
            supersedes: None,
        },
        member_did.clone(),
        None,
        CANNED_ISSUED_AT_SECS,
    )
    .unwrap();
    env.attach_signature(z32::encode(&member_key.sign(&bytes).to_bytes())).unwrap();
    let rec_id = env.record_id().unwrap();
    let result = json!({
        "intent_id": lid,
        "record_id": rec_id,
        "envelope": env.to_json().unwrap(),
        "issued_at_secs": CANNED_ISSUED_AT_SECS,
        "variant_ids": [],
        "area_match": { "kind": "not-queried" },
    });
    (member_did, lid, result)
}

fn hostile_member_memberships(
    r: usize,
    member_did: &str,
    lid: &str,
    expired_issuer: &(Identity, String),
    valid_issuer: &(Identity, String),
) -> Vec<Value> {
    if r >= HOSTILE_TWO_PAIR_MEMBERS {
        // The pair cap is already spent after 35 members, so these pairs are
        // never verified; their empty evidence keeps the canned page within
        // the 800 KiB reply cap.
        return [&expired_issuer.1, &valid_issuer.1]
            .into_iter()
            .map(|issuer| {
                json!({
                    "member_did": member_did,
                    "issuer_did": issuer,
                    "evidence": { "credentials": [], "revocations": [], "decisions": [] },
                })
            })
            .collect();
    }
    let expired = build_ceiling_evidence(
        &expired_issuer.0,
        &expired_issuer.1,
        member_did,
        lid,
        (0, r),
        CANNED_EXPIRED_AT_SECS,
        HOSTILE_REASON_LEN,
    );
    let valid = build_ceiling_evidence(
        &valid_issuer.0,
        &valid_issuer.1,
        member_did,
        lid,
        (1, r),
        CANNED_VALID_UNTIL_SECS,
        HOSTILE_REASON_LEN,
    );
    vec![
        json!({ "member_did": member_did, "issuer_did": expired_issuer.1, "evidence": expired }),
        json!({ "member_did": member_did, "issuer_did": valid_issuer.1, "evidence": valid }),
    ]
}

fn hostile_pairs_response() -> String {
    HOSTILE_PAIRS_RESPONSE
        .get_or_init(|| {
            let mut results: Vec<Value> = (0..HOSTILE_FORGED_RESULTS).map(forged_result).collect();
            let mut memberships = Vec::new();
            let expired_issuer = (hostile_issuer_identity(0), hostile_issuer_did(0));
            let valid_issuer = (hostile_issuer_identity(1), hostile_issuer_did(1));
            for r in 0..HOSTILE_PAIR_RESULTS {
                let (member_did, lid, result) = hostile_member_result(r);
                results.push(result);
                memberships.extend(hostile_member_memberships(
                    r,
                    &member_did,
                    &lid,
                    &expired_issuer,
                    &valid_issuer,
                ));
            }
            json!({ "result": browse_page(results, memberships, false) }).to_string()
        })
        .clone()
}

pub(crate) fn hostile_target_response(target: &str, params: &Value) -> Option<Value> {
    for idx in 0..HOSTILE_TRUSTED_ISSUERS {
        if target == hostile_issuer_did(idx) {
            let method = inner_method(params)?;
            if method == "directory.info" {
                return Some(Value::String(
                    json!({
                        "result": {
                            "name": format!("Hostile Guild {}", idx),
                            "retention_secs": 2_592_000u64,
                            "policy": { "mode": "open", "authorities": [] },
                            "member_count": 1u64,
                            "issuer_did": hostile_issuer_did(idx),
                        }
                    })
                    .to_string(),
                ));
            }
            if method == "membership.info" {
                return Some(Value::String(
                    json!({
                        "result": {
                            "name": format!("Hostile Guild {}", idx),
                            "rules": "r",
                            "area": [],
                            "categories": [],
                            "support_contact": "",
                            "dispute_path": "",
                            "member_count": 1u64,
                            "issuer_did": hostile_issuer_did(idx),
                            "address": target,
                        }
                    })
                    .to_string(),
                ));
            }
            return Some(Value::String(
                json!({ "error": { "code": -32601, "message": format!("no such method: {method}") } })
                    .to_string(),
            ));
        }
    }
    if target == "did:key:hHostilePairs" {
        let method = inner_method(params)?;
        if method == "directory.browse" {
            return Some(Value::String(hostile_pairs_response()));
        }
        return Some(Value::String(
            json!({
                "result": {
                    "name": "Hostile Pairs Guild",
                    "retention_secs": 2_592_000u64,
                    "member_count": 1u64,
                    "issuer_did": hostile_issuer_did(0),
                }
            })
            .to_string(),
        ));
    }
    None
}
