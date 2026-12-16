//! A canned source with many distinct members and many trusted pairs per
//! member, for the client's find-wide pair-check bound.

use std::sync::OnceLock;

use serde_json::{Value, json};
use syneroym_identity::{Identity, substrate::derive_did_key};
use syneroym_roym_core::{
    intent,
    membership::{MEMBERSHIP_CREDENTIAL_VERSION, MembershipCredentialPayload, MembershipScope},
    record,
};
use syneroym_signed_record::{Envelope, RecordDraft};

use super::trust_harness::{
    CANNED_EXPIRED_AT_SECS, CANNED_ISSUED_AT_SECS, browse_page, inner_method, sign_claiming,
};

const HOSTILE_PAIR_RESULTS: usize = 36;
const HOSTILE_TRUSTED_ISSUERS: usize = 16;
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

fn expired_credential_evidence(issuer_key: &Identity, issuer_did: &str, member_did: &str) -> Value {
    let payload = MembershipCredentialPayload {
        synorg_name: "Hostile Guild".to_string(),
        member_did: member_did.to_string(),
        scope: MembershipScope { categories: vec!["gardening".to_string()], area: vec![] },
    };
    let credential = sign_claiming(
        issuer_key,
        issuer_did,
        RecordDraft {
            version: MEMBERSHIP_CREDENTIAL_VERSION,
            record_type: record::RECORD_MEMBERSHIP_CREDENTIAL.to_string(),
            subject: member_did.to_string(),
            payload: serde_json::to_value(&payload).unwrap(),
            expires_at_secs: Some(CANNED_EXPIRED_AT_SECS),
            supersedes: None,
        },
    );
    json!({ "credentials": [credential], "revocations": [], "decisions": [] })
}

fn hostile_pairs_response() -> String {
    HOSTILE_PAIRS_RESPONSE
        .get_or_init(|| {
            let mut results = Vec::new();
            let mut memberships = Vec::new();
            let issuers: Vec<(Identity, String)> = (0..HOSTILE_TRUSTED_ISSUERS)
                .map(|idx| (hostile_issuer_identity(idx), hostile_issuer_did(idx)))
                .collect();
            for r in 0..HOSTILE_PAIR_RESULTS {
                let member_key = hostile_member_identity(r);
                let member_did = derive_did_key(&member_key.public_key());
                let slug = format!("hostile-pair-{r}");
                let lid =
                    intent::derive_intent_id(&member_did, intent::IntentKind::Offer, &slug).unwrap();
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
                results.push(json!({
                    "intent_id": lid,
                    "record_id": rec_id,
                    "envelope": env.to_json().unwrap(),
                    "issued_at_secs": CANNED_ISSUED_AT_SECS,
                    "variant_ids": [],
                    "area_match": { "kind": "not-queried" },
                }));
                for (issuer_key, issuer_did) in &issuers {
                    memberships.push(json!({
                        "member_did": member_did,
                        "issuer_did": issuer_did,
                        "evidence": expired_credential_evidence(issuer_key, issuer_did, &member_did),
                    }));
                }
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
                            "member_count": 1u64,
                            "issuer_did": hostile_issuer_did(idx),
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
