//! Canned ceiling and limited-result source pages for the find fan-out tests.

use std::{array, sync::OnceLock};

use serde_json::{Value, json};
use syneroym_identity::{
    Identity,
    substrate::{self, derive_did_key},
};
use syneroym_roym_core::{
    browse::MAX_ANSWER_BYTES,
    intent::{self, IntentKind},
    membership::{
        MAX_REASON_LEN, MEMBERSHIP_CREDENTIAL_VERSION, MODERATION_DECISION_VERSION,
        MembershipCredentialPayload, MembershipScope, ModerationAction, ModerationDecisionPayload,
        ModerationScope, REVOCATION_VERSION, RevocationPayload,
    },
    record,
};
use syneroym_signed_record::{Envelope, RecordDraft};

use super::trust_harness::{
    CANNED_ISSUED_AT_SECS, CANNED_VALID_UNTIL_SECS, browse_page, offering_owner_did,
    offering_owner_identity, sign_claiming,
};

/// Returns the 0-based index for `did:key:hCeiling1` .. `did:key:hCeiling8`.
pub(crate) fn ceiling_source_index(target: &str) -> Option<usize> {
    let suffix = target.strip_prefix("did:key:hCeiling")?;
    let num: usize = suffix.parse().ok()?;
    if (1..=8).contains(&num) { Some(num - 1) } else { None }
}

pub(crate) fn ceiling_issuer_identity(idx: usize) -> Identity {
    Identity::from_bytes(&[81 + idx as u8; 32])
}

pub(crate) fn ceiling_issuer_did(idx: usize) -> String {
    derive_did_key(&ceiling_issuer_identity(idx).public_key())
}

const LARGEST_PAYLOAD_BYTES: usize = 65_000;

static CEILING_RESPONSES: OnceLock<[String; 8]> = OnceLock::new();
static FIFTY_HITS_RESPONSE: OnceLock<String> = OnceLock::new();

pub(crate) fn warm_ceiling_responses() {
    let _ = get_ceiling_response(0);
    let _ = fifty_hits_search_response();
}

pub(crate) fn get_ceiling_response(idx: usize) -> String {
    let responses = CEILING_RESPONSES.get_or_init(build_all_ceiling_responses);
    responses[idx].clone()
}

pub(crate) fn fifty_hits_search_response() -> String {
    FIFTY_HITS_RESPONSE
        .get_or_init(|| {
            let member_did = offering_owner_did();
            let ceiling_summary = "text \"quoted\" \\n ".repeat(2000 / 18);
            let issuer_key = ceiling_issuer_identity(0);
            let issuer_did = ceiling_issuer_did(0);

            let results: Vec<Value> = (0..50)
                .map(|h| {
                    let slug = format!("fifty-offering-{h}");
                    let lid =
                        intent::derive_intent_id(&member_did, IntentKind::Offer, &slug).unwrap();
                    let (rec_id, env_json) = signed_canned_offering(
                        &slug,
                        &format!("Fifty Title {h}"),
                        &ceiling_summary,
                        CANNED_ISSUED_AT_SECS,
                        None,
                        Some(LARGEST_PAYLOAD_BYTES),
                    );
                    json!({
                        "intent_id": lid,
                        "record_id": rec_id,
                        "envelope": env_json,
                        "issued_at_secs": CANNED_ISSUED_AT_SECS,
                        "variant_ids": [],
                        "area_match": { "kind": "not-queried" },
                    })
                })
                .collect();
            let evidence = build_ceiling_evidence(
                &issuer_key,
                &issuer_did,
                &member_did,
                "int_x",
                (0, 0),
                CANNED_VALID_UNTIL_SECS,
                MAX_REASON_LEN,
            );
            let memberships = vec![json!({
                "member_did": member_did,
                "issuer_did": issuer_did,
                "evidence": evidence,
            })];
            json!({ "result": browse_page(results, memberships, true) }).to_string()
        })
        .clone()
}

pub(crate) fn build_ceiling_evidence(
    issuer_key: &Identity,
    issuer_did: &str,
    member_did: &str,
    intent_id: &str,
    (src_idx, hit_idx): (usize, usize),
    expires_at_secs: u64,
    reason_len: usize,
) -> Value {
    let mut credentials = Vec::with_capacity(4);
    for c in 0..4 {
        let payload = MembershipCredentialPayload {
            synorg_name: "Ceiling Guild".to_string(),
            member_did: member_did.to_string(),
            scope: MembershipScope {
                categories: vec!["gardening".to_string(), format!("extra-{c}")],
                area: vec![],
            },
        };
        credentials.push(sign_claiming(
            issuer_key,
            issuer_did,
            RecordDraft {
                version: MEMBERSHIP_CREDENTIAL_VERSION,
                record_type: record::RECORD_MEMBERSHIP_CREDENTIAL.to_string(),
                subject: member_did.to_string(),
                payload: serde_json::to_value(&payload).unwrap(),
                expires_at_secs: Some(expires_at_secs),
                supersedes: None,
            },
        ));
    }

    let mut revocations = Vec::with_capacity(4);
    for r in 0..4 {
        let other_id = format!("r{src_idx}-{hit_idx}-{r}");
        let payload = RevocationPayload {
            credential_record_id: other_id.clone(),
            member_did: member_did.to_string(),
            reason: "x".repeat(reason_len),
        };
        revocations.push(sign_claiming(
            issuer_key,
            issuer_did,
            RecordDraft {
                version: REVOCATION_VERSION,
                record_type: record::RECORD_REVOCATION.to_string(),
                subject: other_id,
                payload: serde_json::to_value(&payload).unwrap(),
                expires_at_secs: None,
                supersedes: None,
            },
        ));
    }

    let mut decisions = Vec::with_capacity(8);
    for d in 0..8 {
        let mut fake_bytes = [0u8; 32];
        fake_bytes[0] = 0xfe;
        fake_bytes[1] = src_idx as u8;
        fake_bytes[2] = hit_idx as u8;
        fake_bytes[3] = d as u8;
        let fake_rec_id = format!("rec_{}", z32::encode(&fake_bytes));
        let payload = ModerationDecisionPayload {
            action: ModerationAction::Lift,
            member_did: member_did.to_string(),
            scope: ModerationScope::Intent { intent_id: intent_id.to_string() },
            rule: String::new(),
            reason: "m".repeat(reason_len),
            until_secs: None,
        };
        decisions.push(sign_claiming(
            issuer_key,
            issuer_did,
            RecordDraft {
                version: MODERATION_DECISION_VERSION,
                record_type: record::RECORD_MODERATION_DECISION.to_string(),
                subject: member_did.to_string(),
                payload: serde_json::to_value(&payload).unwrap(),
                expires_at_secs: None,
                supersedes: Some(fake_rec_id),
            },
        ));
    }

    json!({
        "credentials": credentials,
        "revocations": revocations,
        "decisions": decisions,
    })
}

fn signed_canned_offering(
    slug: &str,
    title: &str,
    summary: &str,
    issued_at: u64,
    supersedes: Option<String>,
    padded_to: Option<usize>,
) -> (String, String) {
    let member_key = offering_owner_identity();
    let member_did = offering_owner_did();
    let lid = intent::derive_intent_id(&member_did, IntentKind::Offer, slug).unwrap();
    let mut payload = json!({
        "intent_id": lid,
        "kind": "offer",
        "slug": slug,
        "title": title,
        "summary": summary,
        "lang": "en",
        "categories": ["gardening"],
        "conversation_address": "did:key:zConv",
        "status": "active",
        "booking": {
            "lead_time_secs": 0,
            "cancellation_window_secs": 0,
            "max_per_booking": 1,
        },
    });
    if let Some(wanted_bytes) = padded_to {
        // Quotes, because every layer of JSON around the envelope escapes
        // them again.
        payload["description"] = json!("");
        let base_bytes = substrate::canonicalize_json_value(&payload).to_string().len();
        let quotes_count = wanted_bytes.saturating_sub(base_bytes) / 2;
        payload["description"] = json!("\"".repeat(quotes_count));
        let canonical_len = substrate::canonicalize_json_value(&payload).to_string().len();
        assert!(
            canonical_len + 1_000 > wanted_bytes && canonical_len <= 65_536,
            "canonical payload length must be near {wanted_bytes} bytes, got {canonical_len}"
        );
    }
    let (mut env, bytes) = Envelope::unsigned(
        RecordDraft {
            version: intent::INTENT_VERSION,
            record_type: record::RECORD_INTENT.to_string(),
            subject: member_did.clone(),
            payload,
            expires_at_secs: None,
            supersedes,
        },
        member_did,
        None,
        issued_at,
    )
    .unwrap();
    env.attach_signature(z32::encode(&member_key.sign(&bytes).to_bytes())).unwrap();
    let rec_id = env.record_id().unwrap();
    let env_json = env.to_json().unwrap();
    (rec_id, env_json)
}

/// The friend exchanges each ceiling source asks, and what each part holds.
const CEILING_FRIENDS: usize = 4;
const CEILING_FRIEND_RESULTS: usize = 10;
/// Few, large own results, so that most of the checks fall on friend results,
/// each under its own set of evidence.
const CEILING_OWN_RESULTS: usize = 3;
const CEILING_OWN_PAYLOAD_BYTES: usize = 52_000;
const CEILING_FRIEND_PAYLOAD_BYTES: usize = 2_700;
/// The byte limits a real answer keeps: its own page, and one friend's part.
const OWN_PAGE_BYTES: usize = 352 * 1024;
const FRIEND_PART_BYTES: usize = 96 * 1024;

fn build_all_ceiling_responses() -> [String; 8] {
    array::from_fn(ceiling_response)
}

fn ceiling_friend_did(idx: usize, friend: usize) -> String {
    let seed = 120 + (idx * CEILING_FRIENDS + friend) as u8;
    derive_did_key(&Identity::from_bytes(&[seed; 32]).public_key())
}

fn ceiling_results(slug: &str, count: usize, payload_bytes: usize) -> Vec<Value> {
    let member_did = offering_owner_did();
    (0..count)
        .map(|h| {
            let slug = format!("{slug}-{h}");
            let lid = intent::derive_intent_id(&member_did, IntentKind::Offer, &slug).unwrap();
            let (rec_id, env_json) = signed_canned_offering(
                &slug,
                &format!("Title {slug}"),
                "Neat hedges, fortnightly.",
                CANNED_ISSUED_AT_SECS,
                None,
                Some(payload_bytes),
            );
            json!({
                "intent_id": lid,
                "record_id": rec_id,
                "envelope": env_json,
                "issued_at_secs": CANNED_ISSUED_AT_SECS,
                "variant_ids": [],
                "area_match": { "kind": "not-queried" },
            })
        })
        .collect()
}

fn ceiling_memberships(idx: usize, set: usize) -> Vec<Value> {
    let member_did = offering_owner_did();
    let issuer_did = ceiling_issuer_did(idx);
    let evidence = build_ceiling_evidence(
        &ceiling_issuer_identity(idx),
        &issuer_did,
        &member_did,
        "int_x",
        (idx, set),
        CANNED_VALID_UNTIL_SECS,
        MAX_REASON_LEN,
    );
    vec![json!({ "member_did": member_did, "issuer_did": issuer_did, "evidence": evidence })]
}

/// The largest answer one exchange gives: its own page, then the results of
/// four friends, each part near its byte limit and with its own evidence.
fn ceiling_response(idx: usize) -> String {
    let mut results = ceiling_results(
        &format!("ceiling-offering-{idx}"),
        CEILING_OWN_RESULTS,
        CEILING_OWN_PAYLOAD_BYTES,
    );
    let memberships = ceiling_memberships(idx, 0);
    assert_fits(&json!([results, memberships]), OWN_PAGE_BYTES);

    let mut friends = Vec::with_capacity(CEILING_FRIENDS);
    let mut parts = Vec::with_capacity(CEILING_FRIENDS);
    for f in 0..CEILING_FRIENDS {
        let address = ceiling_friend_did(idx, f);
        let mut theirs = ceiling_results(
            &format!("ceiling-friend-{idx}-{f}"),
            CEILING_FRIEND_RESULTS,
            CEILING_FRIEND_PAYLOAD_BYTES,
        );
        let evidence = ceiling_memberships(idx, f + 1);
        assert_fits(&json!([theirs, evidence]), FRIEND_PART_BYTES);
        for result in &mut theirs {
            result["sources"] = json!([address]);
        }
        results.append(&mut theirs);
        friends.push(json!({ "address": address, "label": format!("Friend {f}") }));
        parts.push(json!({ "source": address, "outcome": "ok", "memberships": evidence }));
    }

    let mut page = browse_page(results, memberships, false);
    page["friends"] = json!(friends);
    page["parts"] = json!(parts);
    let answer = json!({ "result": page }).to_string();
    assert!(
        (700 * 1024..=MAX_ANSWER_BYTES).contains(&answer.len()),
        "a ceiling answer must be near the answer limit, got {}",
        answer.len()
    );
    answer
}

fn assert_fits(value: &Value, limit: usize) {
    let bytes = value.to_string().len();
    assert!(bytes <= limit, "{bytes} bytes is over the limit of {limit}");
}

pub(crate) fn two_versions_search_response() -> String {
    let slug = "two-versions-hedge";
    let lid = intent::derive_intent_id(&offering_owner_did(), IntentKind::Offer, slug).unwrap();

    let (rec1, env1_json) = signed_canned_offering(
        slug,
        "Hedge trimming v1",
        "Neat hedges, fortnightly.",
        CANNED_ISSUED_AT_SECS,
        None,
        None,
    );

    let (rec2, env2_json) = signed_canned_offering(
        slug,
        "Hedge trimming v2",
        "Neat hedges, fortnightly.",
        CANNED_ISSUED_AT_SECS + 10,
        Some(rec1.clone()),
        None,
    );

    let hit1 = json!({
        "intent_id": lid,
        "record_id": rec1,
        "envelope": env1_json,
        "issued_at_secs": CANNED_ISSUED_AT_SECS,
        "variant_ids": [],
        "area_match": { "kind": "not-queried" },
    });
    let hit2 = json!({
        "intent_id": lid,
        "record_id": rec2,
        "envelope": env2_json,
        "issued_at_secs": CANNED_ISSUED_AT_SECS + 10,
        "variant_ids": [],
        "area_match": { "kind": "not-queried" },
    });
    json!({ "result": browse_page(vec![hit1, hit2], Vec::new(), false) }).to_string()
}
