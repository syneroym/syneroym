//! Canned fake exchanges the searcher's fan-out talks to instead of a real
//! second exchange: hostile sources that serve forgeries, and a trust
//! source that serves a validly signed offering with membership evidence of
//! a chosen defect. A real exchange cannot serve either -- its own
//! `exchange.publish` verifies every envelope at the door.

use std::time::Duration;

use serde_json::{Value, json};
use syneroym_identity::{Identity, substrate::derive_did_key};
use syneroym_roym_core::{
    intent::{self, IntentKind},
    membership::{self, MembershipCredentialPayload, MembershipScope},
    record,
};
use syneroym_signed_record::{Envelope, RecordDraft};
use tokio::time;

pub(crate) use super::trust_ceiling::{ceiling_issuer_did, warm_ceiling_responses};
use super::{
    canned_friend,
    fixtures::peer_identity,
    helpers::{owner_did, owner_identity},
    slow_friend,
    trust_ceiling::{
        ceiling_source_index, fifty_hits_search_response, get_ceiling_response,
        two_versions_search_response,
    },
    trust_fixtures::dir2_owner_did,
    trust_hostile,
};

/// How many forged hits a hostile fake source returns per query.
pub(crate) const HOSTILE_SOURCE_FORGERIES: usize = 15;

/// A few shapes a forged envelope can take, cycled across a hostile
/// source's hits so the searcher's verification is exercised past its
/// outermost JSON parse: not-an-object, an object with no signature, an
/// object with an unusable signature, a wrong record type, and an
/// issued-at far in the future.
pub(crate) const FORGED_ENVELOPE_SHAPES: &[&str] = &[
    "{\"not\":\"a signed offering envelope\"}",
    "\"just a string\"",
    "{\"payload\":{\"record_type\":\"offering\"},\"delegation\":null}",
    "{\"payload\":{\"record_type\":\"offering\"},\"signature\":\"!!not-base64!!\"}",
    "{\"payload\":{\"record_type\":\"profile\"},\"signature\":\"AAAA\"}",
    "{\"payload\":{\"record_type\":\"offering\",\"issued_at_secs\":9999999999},\"signature\":\"\
     AAAA\"}",
];

/// Canned response for the hostile fake sources `did:key:hForge1` /
/// `did:key:hForge2`, and the `did:key:hTrunc` source that answers with
/// no hits but `truncated: true`. A real second exchange cannot serve
/// forgeries -- its own `exchange.publish` verifies every envelope at
/// the door -- so a canned page is the only way to drive "a source that
/// returns nothing but forgeries" or "a source that had more matches
/// The searcher's own verification in `exchange.find`, not the source, is
/// what must reject a forgery. Returned as the `Value::String` shape both
/// real exchange calls produce, so the two builds see byte-identical input.
pub(crate) fn browse_page(results: Vec<Value>, memberships: Vec<Value>, truncated: bool) -> Value {
    json!({
        "results": results,
        "facets": { "categories": [], "attributes": [] },
        "memberships": memberships,
        "truncated": { "results": truncated, "facets": false },
        "skipped_currency": { "count": 0, "at_least": false },
        "answered_at_secs": CANNED_ISSUED_AT_SECS,
    })
}

pub(crate) fn hostile_source_response(target: &str) -> Option<Value> {
    if target == "did:key:hTrunc" {
        return Some(Value::String(
            json!({ "result": browse_page(Vec::new(), Vec::new(), true) }).to_string(),
        ));
    }
    let tag = match target {
        "did:key:hForge1" => "a",
        "did:key:hForge2" => "b",
        _ => return None,
    };
    let results: Vec<Value> = (0..HOSTILE_SOURCE_FORGERIES)
        .map(|i| {
            json!({
                "intent_id": format!("forged-{tag}-{i}"),
                "record_id": format!("forged-rec-{tag}-{i}"),
                "envelope": FORGED_ENVELOPE_SHAPES[i % FORGED_ENVELOPE_SHAPES.len()],
                "issued_at_secs": 4_000_000_000u64,
                "variant_ids": [],
                "area_match": { "kind": "not-queried" }
            })
        })
        .collect();
    Some(Value::String(json!({ "result": browse_page(results, Vec::new(), false) }).to_string()))
}

/// The five canned trust sources. A trust source differs from a hostile
/// one in that its offering is genuine: it verifies on the searcher's node,
/// so the hit reaches the membership check, which is where these sources
/// differ. `hTrustValid` is the control: without it, every other target
/// could be "refused" for a reason in the fixture instead of the evidence.
pub(crate) const TRUST_SOURCES: &[&str] = &[
    "did:key:hTrustValid",
    "did:key:hTrustForged",
    "did:key:hTrustExpired",
    "did:key:hTrustOutOfScope",
    "did:key:hTrustWrongSynOrg",
];

/// A time that is already past when the tests run, so an offering or a
/// credential issued "then" is never from the future.
pub(crate) const CANNED_ISSUED_AT_SECS: u64 = 1_700_000_000;
/// A credential that outlives any test run and is not near the
/// two-year lifetime cap a real `credential.issue` enforces.
pub(crate) const CANNED_VALID_UNTIL_SECS: u64 = 4_000_000_000;
pub(crate) const CANNED_EXPIRED_AT_SECS: u64 = CANNED_ISSUED_AT_SECS + 100;

/// The person a trust source lists. Not `owner_did()` or `peer_did()`:
/// nothing about this member is known to any real exchange in the run.
pub(crate) fn offering_owner_identity() -> Identity {
    Identity::from_bytes(&[61; 32])
}

pub(crate) fn offering_owner_did() -> String {
    derive_did_key(&offering_owner_identity().public_key())
}

/// The key each trust source's own `info` names as its issuer. One
/// distinct fixed key per source, so no source's evidence is valid for
/// another's pin.
pub(crate) fn trust_issuer_identity(target: &str) -> Identity {
    let seed = match target {
        "did:key:hTrustValid" => 71,
        "did:key:hTrustForged" => 72,
        "did:key:hTrustExpired" => 73,
        "did:key:hTrustOutOfScope" => 74,
        _ => 75,
    };
    Identity::from_bytes(&[seed; 32])
}

pub(crate) fn trust_issuer_did(target: &str) -> String {
    derive_did_key(&trust_issuer_identity(target).public_key())
}

/// The issuer a trust source's `exchange.info` and `membership.status`
/// claim: its own key, except the wrong-SynOrg source, which claims the
/// second exchange's owner.
pub(crate) fn claimed_issuer_did(target: &str) -> String {
    if target == "did:key:hTrustWrongSynOrg" { dir2_owner_did() } else { trust_issuer_did(target) }
}

/// Who actually signs the credential a trust source serves. Equal to the
/// claimed issuer for the honest defects (expired, out of scope), and a
/// different key for the two where the source lies about whose credential
/// this is.
fn credential_signer(target: &str) -> Identity {
    match target {
        "did:key:hTrustForged" => peer_identity(),
        "did:key:hTrustWrongSynOrg" => owner_identity(),
        _ => trust_issuer_identity(target),
    }
}

/// The issuer named inside the credential. The forged source names the
/// pinned issuer while signing with another key, so only the signature check
/// can refuse it; every other source names its own signer.
fn credential_claimed_issuer(target: &str) -> String {
    if target == "did:key:hTrustForged" {
        claimed_issuer_did(target)
    } else {
        derive_did_key(&credential_signer(target).public_key())
    }
}

fn sign_directly(identity: &Identity, draft: RecordDraft) -> String {
    sign_claiming(identity, &derive_did_key(&identity.public_key()), draft)
}

/// Signs with `identity` but names `issuer` in the envelope: honest only when
/// they are the same key.
pub(crate) fn sign_claiming(identity: &Identity, issuer: &str, draft: RecordDraft) -> String {
    let (mut env, bytes) =
        Envelope::unsigned(draft, issuer.to_string(), None, CANNED_ISSUED_AT_SECS).unwrap();
    env.attach_signature(z32::encode(&identity.sign(&bytes).to_bytes())).unwrap();
    env.to_json().unwrap()
}

/// The one offering every trust source serves, signed by
/// `offering_owner_did()`. Category `gardening`: what `hTrustOutOfScope`'s
/// credential leaves out.
pub(crate) fn canned_offering_envelope() -> String {
    let issuer = offering_owner_did();
    let slug = "trust-hedges";
    let payload = json!({
        "intent_id": intent::derive_intent_id(&issuer, IntentKind::Offer, slug).unwrap(),
        "kind": "offer",
        "slug": slug,
        "title": "Hedge trimming",
        "summary": "Neat hedges, fortnightly.",
        "lang": "en",
        "categories": ["gardening"],
        "conversation_address": "did:key:zListingOwnerConv",
        "status": "active",
        "booking": {
            "lead_time_secs": 0,
            "cancellation_window_secs": 0,
            "max_per_booking": 1
        },
    });
    sign_directly(
        &offering_owner_identity(),
        RecordDraft {
            version: intent::INTENT_VERSION,
            record_type: record::RECORD_INTENT.to_string(),
            subject: issuer,
            payload,
            expires_at_secs: None,
            supersedes: None,
        },
    )
}

/// One browse page whose only offering is signed by `offering_owner_did()`,
/// not by this node's owner: the shop answer names its issuer.
fn another_owner_shop_response() -> String {
    let issuer = offering_owner_did();
    let intent_id = intent::derive_intent_id(&issuer, IntentKind::Offer, "trust-hedges").unwrap();
    let page = json!({
        "results": [{
            "intent_id": intent_id,
            "record_id": "rec_trust_hedges",
            "envelope": canned_offering_envelope(),
            "issued_at_secs": CANNED_ISSUED_AT_SECS,
            "area_match": { "kind": "no-area-stated" },
        }],
        "facets": { "categories": [], "attributes": [] },
        "truncated": { "results": false, "facets": false },
        "skipped_currency": { "count": 0, "at_least": false },
        "answered_at_secs": CANNED_ISSUED_AT_SECS,
    });
    json!({ "result": page }).to_string()
}

/// Two results for a page that asks for one.
fn greedy_shop_response() -> String {
    let result = |number: u32| {
        json!({
            "intent_id": format!("int_{number}"),
            "record_id": format!("rec_{number}"),
            "envelope": "",
            "issued_at_secs": CANNED_ISSUED_AT_SECS,
            "area_match": { "kind": "no-area-stated" },
        })
    };
    let page = json!({
        "results": [result(1), result(2)],
        "facets": { "categories": [], "attributes": [] },
        "truncated": { "results": false, "facets": false },
        "skipped_currency": { "count": 0, "at_least": false },
        "answered_at_secs": CANNED_ISSUED_AT_SECS,
    });
    json!({ "result": page }).to_string()
}

/// The membership credential a trust source serves for `offering_owner_did()`.
fn canned_credential_envelope(target: &str) -> String {
    let categories =
        if target == "did:key:hTrustOutOfScope" { vec!["plumbing"] } else { vec!["gardening"] };
    let expires_at_secs = if target == "did:key:hTrustExpired" {
        CANNED_EXPIRED_AT_SECS
    } else {
        CANNED_VALID_UNTIL_SECS
    };
    let member = offering_owner_did();
    let payload = MembershipCredentialPayload {
        synorg_name: "Canned Guild".to_string(),
        member_did: member.clone(),
        scope: MembershipScope {
            categories: categories.into_iter().map(String::from).collect(),
            area: vec![],
        },
    };
    sign_claiming(
        &credential_signer(target),
        &credential_claimed_issuer(target),
        RecordDraft {
            version: membership::MEMBERSHIP_CREDENTIAL_VERSION,
            record_type: record::RECORD_MEMBERSHIP_CREDENTIAL.to_string(),
            subject: member,
            payload: serde_json::to_value(&payload).unwrap(),
            expires_at_secs: Some(expires_at_secs),
            supersedes: None,
        },
    )
}

fn canned_evidence(target: &str) -> Value {
    json!({
        "credentials": [canned_credential_envelope(target)],
        "revocations": [],
        "decisions": [],
    })
}

fn canned_result() -> Value {
    let envelope = canned_offering_envelope();
    let parsed = Envelope::from_json(&envelope).unwrap();
    json!({
        "intent_id": intent::derive_intent_id(&offering_owner_did(), IntentKind::Offer, "trust-hedges").unwrap(),
        "record_id": parsed.record_id().unwrap(),
        "envelope": envelope,
        "issued_at_secs": CANNED_ISSUED_AT_SECS,
        "variant_ids": [],
        "area_match": { "kind": "not-queried" },
    })
}

fn canned_authority(target: &str) -> Value {
    json!({
        "address": target,
        "issuer_did": claimed_issuer_did(target),
        "label": "Canned Guild",
    })
}

fn canned_policy(target: &str) -> Value {
    json!({ "mode": "members", "authorities": [canned_authority(target)] })
}

fn canned_membership_info(target: &str) -> Value {
    json!({
        "name": "Canned Guild",
        "rules": "r",
        "area": [],
        "categories": [],
        "support_contact": "",
        "dispute_path": "",
        "member_count": 1u64,
        "issuer_did": claimed_issuer_did(target),
        "address": target,
    })
}

fn canned_standing(target: &str) -> Value {
    json!({
        "issuer_did": claimed_issuer_did(target),
        "member_did": offering_owner_did(),
        "evidence": canned_evidence(target),
        "answered_at_secs": CANNED_ISSUED_AT_SECS,
    })
}

fn canned_membership(target: &str) -> Value {
    json!({
        "member_did": offering_owner_did(),
        "issuer_did": claimed_issuer_did(target),
        "evidence": canned_evidence(target),
    })
}

fn canned_browse_page(target: &str) -> Value {
    browse_page(vec![canned_result()], vec![canned_membership(target)], false)
}

/// The JSON-RPC frame a `exchange.*` proxy call carries: `params` is
/// `[ "<json>" ]` (possibly still a JSON string of that array), and the
/// element inside is the JSON-RPC request frame.
pub(crate) fn inner_frame(params: &Value) -> Option<Value> {
    let parsed;
    let array = match params {
        Value::String(s) => {
            parsed = serde_json::from_str::<Value>(s).ok()?;
            &parsed
        }
        other => other,
    };
    serde_json::from_str(array.get(0)?.as_str()?).ok()
}

pub(crate) fn inner_method(params: &Value) -> Option<String> {
    let frame = inner_frame(params)?;
    frame.get("method")?.as_str().map(str::to_string)
}

fn published_ids(params: &Value) -> Option<(String, String)> {
    let frame = inner_frame(params)?;
    let env_str = frame.get("params")?.get("envelope")?.as_str()?;
    let env = Envelope::from_json(env_str).ok()?;
    let lid = env.payload.get("intent_id")?.as_str()?.to_string();
    let rid = env.record_id().ok()?;
    Some((lid, rid))
}

fn newer_source_response(params: &Value) -> Option<Value> {
    let method = inner_method(params)?;
    let result = match method.as_str() {
        "exchange.info" => {
            let mut policy = canned_policy("did:key:hTrustValid");
            policy["future_policy_field"] = json!(true);
            policy["authorities"][0]["future_authority_field"] = json!(1);
            json!({
                "name": "Newer Guild",
                "retention_secs": 2_592_000u64,
                "policy": policy,
                "status_cache_secs": 900u64,
                "issuer_did": claimed_issuer_did("did:key:hTrustValid"),
                "extra": 1,
            })
        }
        "exchange.search" => {
            let mut page = canned_browse_page("did:key:hTrustValid");
            page["results"][0]["extra_hit_field"] = json!("newer-hit-v2");
            page["ranking"] = json!("v2");
            page
        }
        "membership.info" => canned_membership_info("did:key:hTrustValid"),
        "membership.status" => json!({
            "issuer_did": claimed_issuer_did("did:key:hTrustValid"),
            "member_did": offering_owner_did(),
            "evidence": canned_evidence("did:key:hTrustValid"),
            "answered_at_secs": CANNED_ISSUED_AT_SECS,
            "extra": 1,
        }),
        "exchange.publish" => match published_ids(params) {
            Some((intent_id, record_id)) => json!({
                "intent_id": intent_id,
                "record_id": record_id,
                "receipt": "x",
            }),
            None => {
                let error = json!({ "code": -32602, "message": "invalid publish envelope" });
                return Some(Value::String(json!({ "error": error }).to_string()));
            }
        },
        other => {
            let error = json!({ "code": -32601, "message": format!("no such method: {other}") });
            return Some(Value::String(json!({ "error": error }).to_string()));
        }
    };
    Some(Value::String(json!({ "result": result }).to_string()))
}

/// Canned replies for `TRUST_SOURCES`, as the `Value::String` shape a real
/// exchange call produces (so both builds see identical bytes):
/// `exchange.info` names the claimed issuer, `exchange.search` serves one
/// genuine offering with this source's evidence, `membership.status`
/// serves the same evidence. Anything else answers method-not-found.
pub(crate) fn trust_source_response(target: &str, params: &Value) -> Option<Value> {
    if !TRUST_SOURCES.contains(&target) {
        return None;
    }
    let method = inner_method(params)?;
    let result = match method.as_str() {
        "exchange.info" => {
            json!({
                "name": "Canned Guild",
                "retention_secs": 2_592_000u64,
                "policy": canned_policy(target),
                "status_cache_secs": 900u64,
                "issuer_did": claimed_issuer_did(target),
            })
        }
        "membership.info" => canned_membership_info(target),
        "exchange.search" => canned_browse_page(target),
        "membership.status" => canned_standing(target),
        other => {
            let error = json!({ "code": -32601, "message": format!("no such method: {other}") });
            return Some(Value::String(json!({ "error": error }).to_string()));
        }
    };
    Some(Value::String(json!({ "result": result }).to_string()))
}

fn browse_or_info(params: &Value, browse: impl FnOnce() -> String, info: Value) -> Option<Value> {
    if inner_method(params).as_deref() == Some("exchange.search") {
        return Some(Value::String(browse()));
    }
    Some(Value::String(json!({ "result": info }).to_string()))
}

fn stale_authority_page() -> Value {
    let issuer = owner_did();
    let member = issuer.clone();
    let key = owner_identity();
    let slug = "stale-authority-offering";
    let lid = intent::derive_intent_id(&issuer, IntentKind::Offer, slug).unwrap();
    let payload = json!({
        "intent_id": lid,
        "kind": "offer",
        "slug": slug,
        "title": "Stale Source Offering",
        "summary": "Neat hedges, fortnightly.",
        "lang": "en",
        "categories": ["gardening"],
        "conversation_address": "did:key:zConv",
        "status": "active",
    });
    let envelope = sign_claiming(
        &key,
        &issuer,
        RecordDraft {
            version: intent::INTENT_VERSION,
            record_type: record::RECORD_INTENT.to_string(),
            subject: member.clone(),
            payload,
            expires_at_secs: None,
            supersedes: None,
        },
    );
    let record_id = Envelope::from_json(&envelope).unwrap().record_id().unwrap();
    let cred_payload = MembershipCredentialPayload {
        synorg_name: "Guild".to_string(),
        member_did: member.clone(),
        scope: MembershipScope { categories: vec!["gardening".to_string()], area: vec![] },
    };
    let credential = sign_claiming(
        &key,
        &issuer,
        RecordDraft {
            version: membership::MEMBERSHIP_CREDENTIAL_VERSION,
            record_type: record::RECORD_MEMBERSHIP_CREDENTIAL.to_string(),
            subject: member.clone(),
            payload: serde_json::to_value(&cred_payload).unwrap(),
            expires_at_secs: Some(CANNED_VALID_UNTIL_SECS),
            supersedes: None,
        },
    );
    let evidence = json!({
        "credentials": [credential],
        "revocations": [],
        "decisions": [],
    });
    browse_page(
        vec![json!({
            "intent_id": lid,
            "record_id": record_id,
            "envelope": envelope,
            "issued_at_secs": CANNED_ISSUED_AT_SECS,
            "variant_ids": [],
            "area_match": { "kind": "not-queried" },
        })],
        vec![json!({
            "member_did": member,
            "issuer_did": issuer,
            "evidence": evidence,
        })],
        false,
    )
}

fn stale_authority_response(target: &str, params: &Value) -> Option<Value> {
    if target != "did:key:hStaleAuthority" {
        return None;
    }
    let method = inner_method(params)?;
    let result = match method.as_str() {
        "exchange.info" => json!({
            "name": "Stale Guild",
            "retention_secs": 2_592_000u64,
            "policy": { "mode": "members", "authorities": [
                { "address": owner_did(), "issuer_did": owner_did(), "label": "Guild" }
            ] },
            "status_cache_secs": 900u64,
            "issuer_did": owner_did(),
        }),
        "exchange.search" => stale_authority_page(),
        other => {
            let error = json!({ "code": -32601, "message": format!("no such method: {other}") });
            return Some(Value::String(json!({ "error": error }).to_string()));
        }
    };
    Some(Value::String(json!({ "result": result }).to_string()))
}

async fn slow_or_oversized_response(target: &str, params: &Value) -> Option<Value> {
    if target == "did:key:hSlow" {
        if inner_method(params).as_deref() == Some("exchange.search") {
            time::sleep(Duration::from_secs(5)).await;
            return Some(Value::String(
                json!({ "result": browse_page(Vec::new(), Vec::new(), false) }).to_string(),
            ));
        }
        return Some(Value::String(
            json!({ "result": {
                "name": "Slow Guild",
                "retention_secs": 2_592_000u64,
                "policy": { "mode": "open", "authorities": [] },
            } })
            .to_string(),
        ));
    }
    if target == "did:key:hOversizedShop" {
        // A shop answer just over the 768 KiB cap `shop.image` allows.
        let padding = "x".repeat(800 * 1024);
        return Some(Value::String(
            json!({ "result": { "hash": "a".repeat(64), "data": padding, "done": true } })
                .to_string(),
        ));
    }
    if target == "did:key:hOversized" {
        if inner_method(params).as_deref() == Some("exchange.search") {
            let padding = "x".repeat(2 * 1024 * 1024 + 1024);
            return Some(Value::String(
                json!({ "result": { "results": [], "padding": padding } }).to_string(),
            ));
        }
        return Some(Value::String(
            json!({ "result": {
                "name": "Oversized Guild",
                "retention_secs": 2_592_000u64,
                "policy": { "mode": "open", "authorities": [] },
            } })
            .to_string(),
        ));
    }
    None
}

/// What both stacks' service proxies try before any real routing: the
/// hostile forgers first, the `hNewer` source, then the trust sources.
pub(crate) async fn canned_source_response(target: &str, params: &Value) -> Option<Value> {
    if target == slow_friend::address() {
        return Some(slow_friend::hold_the_call(params).await);
    }
    if let Some(answer) = canned_friend::answer(target) {
        return Some(answer);
    }
    if let Some(resp) = trust_hostile::hostile_target_response(target, params) {
        return Some(resp);
    }
    if let Some(resp) = stale_authority_response(target, params) {
        return Some(resp);
    }
    if target == "did:key:hSameAuthority" {
        if inner_method(params).as_deref() == Some("membership.info") {
            let mut info = canned_membership_info(target);
            info["issuer_did"] = json!(owner_did());
            info["name"] = json!("Same Guild");
            return Some(Value::String(json!({ "result": info }).to_string()));
        }
        return None;
    }
    if let Some(resp) = slow_or_oversized_response(target, params).await {
        return Some(resp);
    }
    if target == "did:key:hFiftyHits" {
        return browse_or_info(
            params,
            fifty_hits_search_response,
            json!({
                "name": "Fifty Hits Guild",
                "retention_secs": 2_592_000u64,
                "policy": { "mode": "open", "authorities": [] },
                "member_count": 1u64,
                "issuer_did": ceiling_issuer_did(0),
            }),
        );
    }
    if target == "did:key:hTwoVersions" {
        return browse_or_info(
            params,
            two_versions_search_response,
            json!({
                "name": "Two Versions Guild",
                "retention_secs": 2_592_000u64,
                "policy": { "mode": "open", "authorities": [] },
                "member_count": 1u64,
                "issuer_did": claimed_issuer_did("did:key:hTrustValid"),
            }),
        );
    }
    if let Some(idx) = ceiling_source_index(target) {
        let method = inner_method(params)?;
        return Some(ceiling_source_response(target, idx, &method));
    }

    if target == "did:key:hNewer" {
        return newer_source_response(params);
    }
    if target == "did:key:hLyingBrowse" {
        return super::browse_canned::lying_browse_source_response(params);
    }
    if target == "did:key:hAnotherOwnerShop" {
        if inner_method(params).as_deref() == Some("shop.browse") {
            return Some(Value::String(another_owner_shop_response()));
        }
        return Some(Value::String(json!({ "result": {} }).to_string()));
    }
    if target == "did:key:hGreedyShop" {
        if inner_method(params).as_deref() == Some("shop.browse") {
            return Some(Value::String(greedy_shop_response()));
        }
        return Some(Value::String(json!({ "result": {} }).to_string()));
    }
    hostile_source_response(target).or_else(|| trust_source_response(target, params))
}

fn ceiling_source_response(target: &str, idx: usize, method: &str) -> Value {
    let result = match method {
        "exchange.info" => json!({
            "name": format!("Ceiling Guild {}", idx + 1),
            "retention_secs": 2_592_000u64,
            "policy": { "mode": "open", "authorities": [] },
            "member_count": 1u64,
            "issuer_did": ceiling_issuer_did(idx),
        }),
        "membership.info" => json!({
            "name": format!("Ceiling Guild {}", idx + 1),
            "rules": "r",
            "area": [],
            "categories": [],
            "support_contact": "",
            "dispute_path": "",
            "member_count": 1u64,
            "issuer_did": ceiling_issuer_did(idx),
            "address": target,
        }),
        "exchange.search" => return Value::String(get_ceiling_response(idx)),
        "membership.status" => json!({
            "issuer_did": ceiling_issuer_did(idx),
            "member_did": offering_owner_did(),
            "evidence": json!({ "credentials": [], "revocations": [], "decisions": [] }),
            "answered_at_secs": CANNED_ISSUED_AT_SECS,
        }),
        other => {
            let error = json!({ "code": -32601, "message": format!("no such method: {other}") });
            return Value::String(json!({ "error": error }).to_string());
        }
    };
    Value::String(json!({ "result": result }).to_string())
}
