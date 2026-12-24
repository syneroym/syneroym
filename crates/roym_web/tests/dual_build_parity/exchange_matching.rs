//! Scenario 341: the real SQLite reverse sieve and the two match jobs queue
//! the same notification rows on both builds.

use serde_json::{Value, json};
use syneroym_data_db::host_store::QueryOptions;
use syneroym_identity::Identity;
use syneroym_roym_core::{
    intent::{IntentKind, derive_intent_id},
    services,
};
use syneroym_signed_record::{Envelope, RecordDraft};

use super::{
    fixtures::{
        both_rpc, drive_exchange, env, peer_did, peer_identity, publish_signed_offering, wall_now,
    },
    fixtures_filters::ensure_filter_exchange,
    helpers::{Harness, did_for_service, harness, owner_did, owner_identity, stripped},
};

pub(super) fn signed_intent(key: &Identity, issuer: &str, mut payload: Value, now: u64) -> String {
    let slug = payload["slug"].as_str().unwrap().to_string();
    let kind: IntentKind = serde_json::from_value(payload["kind"].clone()).unwrap();
    let intent_id = derive_intent_id(issuer, kind, &slug).unwrap();
    payload["intent_id"] = json!(intent_id);
    let draft = RecordDraft {
        version: 1,
        record_type: "intent".to_string(),
        subject: intent_id,
        payload,
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut env, bytes) = Envelope::unsigned(draft, issuer.to_string(), None, now).unwrap();
    env.attach_signature(z32::encode(&key.sign(&bytes).to_bytes())).unwrap();
    env.to_json().unwrap()
}

pub(super) fn offering_payload(slug: &str, inbox: Option<&str>) -> Value {
    let mut payload = json!({
        "kind": "offer",
        "slug": slug,
        "title": "Carpentry work",
        "summary": "Fixes doors",
        "lang": "en",
        "categories": ["carpentry"],
        "conversation_address": "did:key:zConv",
        "status": "active",
        "accepts": [{ "kind": "eep" }],
        "location": { "where": "remote", "address_disclosure": "on-agreement" }
    });
    if let Some(inbox) = inbox {
        payload["inbox_address"] = json!(inbox);
    }
    payload
}

pub(super) fn want_payload(slug: &str, category: &str, inbox: Option<&str>, now: u64) -> Value {
    let mut payload = json!({
        "kind": "want",
        "slug": slug,
        "title": "Carpentry needed",
        "summary": "Fix doors",
        "lang": "en",
        "categories": [category],
        "conversation_address": "did:key:zConv",
        "status": "active",
        "want": {
            "description": { "lang": "en", "text": "Fix two doors" },
            "area": { "kind": "named", "label": "Kothrud" },
            "window": { "earliest_secs": 0, "latest_secs": now + 7_200 },
            "closes_at_secs": now + 3_600,
            "gives": [{ "kind": "eep" }]
        }
    });
    if let Some(inbox) = inbox {
        payload["inbox_address"] = json!(inbox);
    }
    payload
}

pub(super) async fn publish_intent(h: &Harness, envelope: &str) -> String {
    let (w, n) = publish_signed_offering(h, envelope).await;
    assert_eq!(stripped(&w), stripped(&n), "publish parity");
    assert!(w["result"]["intent_id"].is_string(), "publish failed: {w}");
    w["result"]["intent_id"].as_str().unwrap().to_string()
}

async fn queue_rows(h: &Harness, wasm: bool) -> Vec<Value> {
    let (storage, ks) =
        if wasm { (&h.wasm_storage, &h.wasm_ks) } else { (&h.native_storage, &h.native_ks) };
    let db = storage.open_service_db(&did_for_service("exchange"), ks).await.unwrap();
    let page = db
        .query("notify_queue", &QueryOptions { filter: None, limit: Some(100), cursor: None }, None)
        .await
        .unwrap();
    let mut rows: Vec<Value> = page
        .value
        .records
        .iter()
        .filter_map(|row| serde_json::from_slice::<Value>(&row.payload).ok())
        .map(|row| {
            json!({
                "key": row["key"],
                "role": row["role"],
                "own_intent_id": row["own_intent_id"],
                "own_record_id": row["own_record_id"],
                "own_issuer": row["own_issuer"],
                "match_intent_id": row["match_intent_id"],
                "matched_record_id": row["matched_record_id"],
                "inbox_address": row["inbox_address"],
                "state": row["state"],
                "stopped": row["stopped"],
            })
        })
        .collect();
    rows.sort_by_key(|row| row["key"].as_str().unwrap_or_default().to_string());
    rows
}

#[tokio::test]
async fn scenario_341_reverse_sieve_and_match_jobs_queue_the_same_rows_parity() {
    let h = harness().await;
    ensure_filter_exchange(&h).await;
    let now = wall_now();
    let seller = owner_identity();
    let seller_did = owner_did();
    let buyer = peer_identity();
    let buyer_did = peer_did();

    let offer_env = signed_intent(
        &seller,
        &seller_did,
        offering_payload("match-offer", Some("did:key:hSellerInbox")),
        now,
    );
    let offer_id = publish_intent(&h, &offer_env).await;
    let want_env = signed_intent(
        &buyer,
        &buyer_did,
        want_payload("match-want", "home-repair", Some("did:key:hBuyerInbox"), now),
        now,
    );
    let want_id = publish_intent(&h, &want_env).await;
    let other_env = signed_intent(
        &buyer,
        &buyer_did,
        want_payload("other-want", "cleaning", Some("did:key:hBuyerInbox"), now),
        now,
    );
    let other_id = publish_intent(&h, &other_env).await;

    // Two drives work the three jobs (two per drive) on both builds.
    drive_exchange(&h).await;
    drive_exchange(&h).await;

    let wasm_rows = queue_rows(&h, true).await;
    let native_rows = queue_rows(&h, false).await;
    assert_eq!(wasm_rows, native_rows, "notify_queue rows must match across builds");
    assert_eq!(wasm_rows.len(), 2, "one wanter row and one offerer row: {wasm_rows:?}");
    let roles: Vec<&str> = wasm_rows.iter().map(|row| row["role"].as_str().unwrap()).collect();
    assert!(roles.contains(&"wanter"));
    assert!(roles.contains(&"offerer"));
    let wanter = wasm_rows.iter().find(|row| row["role"] == "wanter").unwrap();
    assert_eq!(wanter["own_intent_id"], json!(want_id));
    assert_eq!(wanter["match_intent_id"], json!(offer_id));
    assert_eq!(wanter["inbox_address"], json!("did:key:hBuyerInbox"));
    let offerer = wasm_rows.iter().find(|row| row["role"] == "offerer").unwrap();
    assert_eq!(offerer["own_intent_id"], json!(offer_id));
    assert_eq!(offerer["match_intent_id"], json!(want_id));
    assert_eq!(offerer["inbox_address"], json!("did:key:hSellerInbox"));
    assert!(
        !wasm_rows.iter().any(|row| row["own_intent_id"] == json!(other_id)
            || row["match_intent_id"] == json!(other_id)),
        "the unmatched want must not be queued: {wasm_rows:?}"
    );
}

#[tokio::test]
async fn same_node_muted_notification_stops_and_does_not_repeat_parity() {
    let h = harness().await;
    ensure_filter_exchange(&h).await;
    let now = wall_now();
    let owner = owner_identity();
    let owner_did = owner_did();
    let seller = peer_identity();
    let seller_did = peer_did();
    let inbox_address = did_for_service("inbox");
    let want_env = signed_intent(
        &owner,
        &owner_did,
        want_payload("muted-want", "carpentry", Some(&inbox_address), now),
        now,
    );
    let want_id = publish_intent(&h, &want_env).await;
    let offer_env = signed_intent(&seller, &seller_did, offering_payload("muted-offer", None), now);
    let _offer_id = publish_intent(&h, &offer_env).await;
    let (mw, mn) = both_rpc(&h, "inbox.mute", json!({ "intent_id": want_id })).await;
    assert_eq!(stripped(&mw), stripped(&mn));
    assert!(mw["result"].is_object(), "mute wasm: {mw}");

    let drive = env("exchange.drive", json!({}));
    let (w1, n1) = h.local_invoke(services::EXCHANGE, &drive).await;
    let (w2, n2) = h.local_invoke(services::EXCHANGE, &drive).await;
    assert_eq!(stripped(&w1), stripped(&n1));
    assert_eq!(stripped(&w2), stripped(&n2));
    assert_eq!(w2["result"]["again"], json!(false), "a stopped row does not set again: {w2}");

    let wasm_rows = queue_rows(&h, true).await;
    let native_rows = queue_rows(&h, false).await;
    assert_eq!(wasm_rows, native_rows);
    let row = wasm_rows
        .iter()
        .find(|row| row["own_intent_id"] == json!(want_id))
        .unwrap_or_else(|| panic!("the wanter row is stored: {wasm_rows:?}"));
    assert_eq!(row["state"], json!("sent"));
    assert_eq!(row["stopped"], json!(true));
}
