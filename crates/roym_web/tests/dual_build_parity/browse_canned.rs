//! Canned `directory.browse` response for testing `directory.browse-source`'s
//! per-result verification against a lying remote directory.

use serde_json::{Value, json};
use syneroym_identity::{Identity, substrate::derive_did_key};
use syneroym_roym_core::{
    disclosure::encode_base64url,
    image,
    intent::{self, INTENT_VERSION, IntentKind},
    membership::{
        MEMBERSHIP_CREDENTIAL_VERSION, MembershipCredentialPayload, MembershipEvidence,
        MembershipScope,
    },
    record,
};
use syneroym_signed_record::{Envelope, RecordDraft};

use super::image_fixtures::jpeg;

const CANNED_AT: u64 = 1_700_000_000;
const EXPIRED_AT: u64 = 1_600_000_000;
const VALID_UNTIL: u64 = 4_000_000_000;

fn guild_identity() -> Identity {
    Identity::from_bytes(&[81; 32])
}

pub(crate) fn lying_browse_issuer_did() -> String {
    derive_did_key(&guild_identity().public_key())
}

fn sign_record(key: &Identity, draft: RecordDraft, issued_at: u64) -> (String, String) {
    let issuer = derive_did_key(&key.public_key());
    let (mut env, bytes) = Envelope::unsigned(draft, issuer, None, issued_at).unwrap();
    env.attach_signature(z32::encode(&key.sign(&bytes).to_bytes())).unwrap();
    let rec_id = env.record_id().unwrap();
    (rec_id, env.to_json().unwrap())
}

fn signed_offering(key: &Identity, slug: &str, payload: Value) -> (String, String, String) {
    let issuer = derive_did_key(&key.public_key());
    let intent_id = intent::derive_intent_id(&issuer, IntentKind::Offer, slug).unwrap();
    let mut full = payload;
    full["intent_id"] = json!(intent_id);
    full["kind"] = json!("offer");
    full["slug"] = json!(slug);
    full["lang"] = json!("en");
    full["conversation_address"] = json!("did:key:zConv");
    full["status"] = json!("active");
    let (rec_id, env_json) = sign_record(
        key,
        RecordDraft {
            version: INTENT_VERSION,
            record_type: record::RECORD_INTENT.to_string(),
            subject: intent_id.clone(),
            payload: full,
            expires_at_secs: None,
            supersedes: None,
        },
        CANNED_AT,
    );
    (intent_id, rec_id, env_json)
}

fn credential_for(member_did: &str, expires_at_secs: u64, issued_at: u64) -> String {
    let payload = MembershipCredentialPayload {
        synorg_name: "Lying Browse Guild".to_string(),
        member_did: member_did.to_string(),
        scope: MembershipScope {
            categories: vec!["clothing".to_string(), "tools".to_string()],
            area: vec![],
        },
    };
    let (_, env_json) = sign_record(
        &guild_identity(),
        RecordDraft {
            version: MEMBERSHIP_CREDENTIAL_VERSION,
            record_type: record::RECORD_MEMBERSHIP_CREDENTIAL.to_string(),
            subject: member_did.to_string(),
            payload: serde_json::to_value(&payload).unwrap(),
            expires_at_secs: Some(expires_at_secs),
            supersedes: None,
        },
        issued_at,
    );
    env_json
}

pub(crate) fn lying_browse_source_response(params: &Value) -> Option<Value> {
    let raw = params.as_array()?.first()?.as_str()?;
    let frame: Value = serde_json::from_str(raw).ok()?;
    let method = frame.get("method").and_then(Value::as_str)?;
    let result = match method {
        "directory.info" => json!({
            "name": "Lying Browse Guild",
            "retention_secs": 2_592_000u64,
            "policy": { "mode": "open", "authorities": [] },
            "member_count": 2u64,
            "issuer_did": lying_browse_issuer_did(),
        }),
        "membership.info" => json!({
            "name": "Lying Browse Guild",
            "rules": "r",
            "area": [],
            "categories": ["clothing", "tools"],
            "support_contact": "s@example.org",
            "dispute_path": "d",
            "member_count": 2u64,
            "issuer_did": lying_browse_issuer_did(),
            "address": "did:key:hLyingBrowse",
        }),
        "directory.browse" => lying_browse_page(),
        other => {
            return Some(Value::String(
                json!({ "error": { "code": -32601, "message": format!("no such method: {other}") } })
                    .to_string(),
            ));
        }
    };
    Some(Value::String(json!({ "result": result }).to_string()))
}

fn lying_browse_memberships(active_did: &str, lapsed_did: &str) -> Vec<serde_json::Value> {
    let issuer_did = lying_browse_issuer_did();
    let active = MembershipEvidence {
        credentials: vec![credential_for(active_did, VALID_UNTIL, CANNED_AT)],
        revocations: vec![],
        decisions: vec![],
    };
    let lapsed = MembershipEvidence {
        credentials: vec![credential_for(lapsed_did, EXPIRED_AT, EXPIRED_AT - 100)],
        revocations: vec![],
        decisions: vec![],
    };
    vec![
        json!({ "member_did": active_did, "issuer_did": issuer_did, "evidence": active }),
        json!({ "member_did": lapsed_did, "issuer_did": issuer_did, "evidence": lapsed }),
    ]
}

fn lying_browse_page() -> Value {
    let active_member = Identity::from_bytes(&[82; 32]);
    let lapsed_member = Identity::from_bytes(&[83; 32]);
    let active_did = derive_did_key(&active_member.public_key());
    let lapsed_did = derive_did_key(&lapsed_member.public_key());

    let full = jpeg(3, 2);
    let expected_thumb = jpeg(2, 2);
    let wrong_thumb = jpeg(4, 4);
    let thumb_hash = image::sha256_hex(&expected_thumb);

    let (id_bad_thumb, rec_bad_thumb, env_bad_thumb) = signed_offering(
        &active_member,
        "lying-thumb",
        json!({
            "title": "Bad thumb kurta",
            "summary": "Thumb mismatch.",
            "categories": ["clothing"],
            "images": [{
                "hash": image::sha256_hex(&full),
                "media_type": "image/jpeg",
                "width": 3,
                "height": 2,
                "bytes": full.len(),
                "thumb_hash": thumb_hash,
            }],
        }),
    );

    let (id_wrong_cat, rec_wrong_cat, env_wrong_cat) = signed_offering(
        &active_member,
        "lying-category",
        json!({
            "title": "Hammer",
            "summary": "Wrong category.",
            "categories": ["tools"],
        }),
    );

    let (id_lapsed, rec_lapsed, env_lapsed) = signed_offering(
        &lapsed_member,
        "lapsed-kurta",
        json!({
            "title": "Lapsed kurta",
            "summary": "Expired credential.",
            "categories": ["clothing"],
        }),
    );

    let memberships = lying_browse_memberships(&active_did, &lapsed_did);

    json!({
        "results": [
            {
                "intent_id": "int_forged",
                "record_id": "rec_forged",
                "envelope": "{\"not\":\"signed\"}",
                "issued_at_secs": CANNED_AT,
                "variant_ids": [],
                "area_match": { "kind": "not-queried" },
            },
            {
                "intent_id": id_bad_thumb,
                "record_id": rec_bad_thumb,
                "envelope": env_bad_thumb,
                "issued_at_secs": CANNED_AT,
                "variant_ids": [],
                "area_match": { "kind": "not-queried" },
                "thumb": {
                    "hash": thumb_hash,
                    "source": "directory",
                    "data": encode_base64url(&wrong_thumb),
                },
            },
            {
                "intent_id": id_wrong_cat,
                "record_id": rec_wrong_cat,
                "envelope": env_wrong_cat,
                "issued_at_secs": CANNED_AT,
                "variant_ids": [],
                "area_match": { "kind": "not-queried" },
            },
            {
                "intent_id": id_lapsed,
                "record_id": rec_lapsed,
                "envelope": env_lapsed,
                "issued_at_secs": CANNED_AT,
                "variant_ids": [],
                "area_match": { "kind": "not-queried" },
            }
        ],
        "facets": { "categories": [], "attributes": [] },
        "memberships": memberships,
        "truncated": { "results": false, "facets": false },
        "skipped_currency": { "count": 0, "at_least": false },
        "answered_at_secs": CANNED_AT,
    })
}
