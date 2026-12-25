//! A want passed on between friend exchanges, and the match sent back: the
//! same stored rows and the same refusals on both builds.

use serde_json::{Value, json};
use syneroym_data_db::host_store::QueryOptions;
use syneroym_identity::{Identity, substrate};
use syneroym_roym_core::services;

use super::{
    exchange_matching::{offering_payload, publish_intent, signed_intent, want_payload},
    fixtures::*,
    fixtures_filters::ensure_filter_exchange,
    fixtures_status::{seed_service_rows, service_row_count},
    helpers::*,
};

const FIRST_FRIEND: &str = "did:key:hFriendOne";
const SECOND_FRIEND: &str = "did:key:hFriendTwo";

/// Writes this exchange's settings again, now with these friends.
async fn set_friends(h: &Harness, friends: &[&str]) {
    let (current, _) = both_rpc(h, "exchange.settings", json!({})).await;
    let mut settings = current["result"].clone();
    let refs: Vec<Value> =
        friends.iter().map(|address| json!({ "address": address, "label": "Friend" })).collect();
    settings["friends"] = json!(refs);
    let (w, n) = both_rpc(h, "exchange.set-settings", settings).await;
    assert!(w["result"].is_object(), "set-settings wasm: {w}");
    assert!(n["result"].is_object(), "set-settings native: {n}");
}

/// The rows of one exchange collection, reduced to the fields that are the
/// same on both builds.
async fn rows(h: &Harness, wasm: bool, collection: &str, fields: &[&str]) -> Vec<String> {
    let (storage, ks) =
        if wasm { (&h.wasm_storage, &h.wasm_ks) } else { (&h.native_storage, &h.native_ks) };
    let db = storage.open_service_db(&did_for_service("exchange"), ks).await.unwrap();
    let opts = QueryOptions { filter: None, limit: Some(100), cursor: None };
    let page = db.query(collection, &opts, None).await.unwrap();
    let mut found: Vec<String> = page
        .value
        .records
        .iter()
        .map(|record| serde_json::from_slice::<Value>(&record.payload).unwrap())
        .map(|row| {
            let kept: Vec<String> = fields.iter().map(|f| format!("{f}={}", row[f])).collect();
            kept.join(" ")
        })
        .collect();
    found.sort();
    found
}

async fn same_rows(h: &Harness, collection: &str, fields: &[&str]) -> Vec<String> {
    let wasm = rows(h, true, collection, fields).await;
    let native = rows(h, false, collection, fields).await;
    assert_eq!(wasm, native, "{collection} must match across builds");
    wasm
}

/// Calls one method from the wire as `caller_did` on both builds.
async fn from_friend(h: &Harness, caller_did: &str, method: &str, params: Value) -> (Value, Value) {
    let envelope = env(method, params);
    wire_invoke_with(h, services::EXCHANGE, &envelope, custom_caller(caller_did)).await
}

async fn both_accept(h: &Harness, caller_did: &str, method: &str, params: Value) {
    let (w, n) = from_friend(h, caller_did, method, params).await;
    assert!(w["result"].is_object(), "{method} wasm: {w}");
    assert_eq!(stripped(&w), stripped(&n), "{method}");
}

async fn both_refuse(h: &Harness, caller_did: &str, method: &str, params: Value, code: &str) {
    let (w, n) = from_friend(h, caller_did, method, params).await;
    for reply in [&w, &n] {
        assert!(reply["error"].is_object(), "{method} should answer an error object: {reply}");
        let message = reply["error"]["message"].as_str().unwrap_or_default();
        let data_code = reply["error"]["data"]["code"].as_str().unwrap_or_default();
        assert!(
            !code.is_empty() && (message.contains(code) || data_code == code),
            "{method} should refuse with {code}: {reply}"
        );
    }
}

fn other_owner() -> (Identity, String) {
    let key = Identity::from_bytes(&[33; 32]);
    let issuer = substrate::derive_did_key(&key.public_key());
    (key, issuer)
}

fn signed_offer(slug: &str, category: &str, now: u64) -> String {
    let (key, issuer) = other_owner();
    let mut payload = offering_payload(slug, Some("did:key:hSellerInbox"));
    payload["categories"] = json!([category]);
    signed_intent(&key, &issuer, payload, now)
}

#[tokio::test]
async fn scenario_343_a_want_goes_to_a_friend_and_its_match_comes_back_parity() {
    let h = harness().await;
    ensure_filter_exchange(&h).await;
    let now = wall_now();
    let own = owner_identity();
    let own_did = owner_did();

    // This exchange's want goes to its first friend, which finds a match.
    set_friends(&h, &[FIRST_FRIEND]).await;
    let want = want_payload("pipe-want", "plumbing", Some("did:key:hBuyerInbox"), now);
    let want_id = publish_intent(&h, &signed_intent(&own, &own_did, want, now)).await;
    drive_exchange(&h).await;
    let sent = same_rows(&h, "friend_sends", &["friend", "intent_id", "kind", "state"]).await;
    assert_eq!(sent.len(), 1, "{sent:?}");
    let matched = signed_offer("pipe-offer", "plumbing", now);
    let params = json!({ "want_id": want_id, "matched": matched, "source_exchange": FIRST_FRIEND });
    both_accept(&h, FIRST_FRIEND, "exchange.forwarded-match", params).await;
    let queued = same_rows(
        &h,
        "notify_queue",
        &["role", "own_intent_id", "match_intent_id", "source_exchange", "inbox_address"],
    )
    .await;
    assert_eq!(queued.len(), 1, "{queued:?}");
    assert!(queued[0].contains(FIRST_FRIEND), "{queued:?}");

    // A friend passes its want to this exchange, which finds a match.
    set_friends(&h, &[FIRST_FRIEND, SECOND_FRIEND]).await;
    let listed = signed_offer("door-offer", "carpentry", now);
    publish_intent(&h, &listed).await;
    let far = want_payload("far-want", "carpentry", Some("did:key:hFarInbox"), now);
    let (peer, peer_address) = (peer_identity(), peer_did());
    let far = signed_intent(&peer, &peer_address, far, now);
    let params = json!({ "envelope": far });
    both_accept(&h, SECOND_FRIEND, "exchange.forward-want", params).await;
    drive_exchange(&h).await;
    drive_exchange(&h).await;
    let matches = same_rows(
        &h,
        "friend_sends",
        &["friend", "intent_id", "kind", "state", "offering_intent_id"],
    )
    .await;
    assert!(
        matches.iter().any(|row| row.contains(SECOND_FRIEND) && row.contains("kind=\"match\"")),
        "{matches:?}"
    );
    let stored = same_rows(&h, "forwarded_wants", &["forwarder", "intent_id", "status"]).await;
    assert_eq!(stored.len(), 1, "{stored:?}");
}

#[tokio::test]
async fn scenario_344_refusals_of_the_two_friend_methods_parity() {
    let h = harness().await;
    ensure_filter_exchange(&h).await;
    let now = wall_now();
    set_friends(&h, &[FIRST_FRIEND]).await;
    let own = want_payload("pipe-want", "plumbing", Some("did:key:hBuyerInbox"), now);
    let want_id =
        publish_intent(&h, &signed_intent(&owner_identity(), &owner_did(), own, now)).await;
    drive_exchange(&h).await;
    let offer = signed_offer("pipe-offer", "plumbing", now);

    let forward = "exchange.forward-want";
    let envelope = json!({ "envelope": offer });
    both_refuse(&h, "did:key:hStranger", forward, envelope.clone(), "not-a-friend").await;
    both_refuse(&h, FIRST_FRIEND, forward, envelope, "not-a-want").await;
    both_refuse(&h, FIRST_FRIEND, forward, json!({ "envelope": "{}" }), "malformed record").await;
    let (peer, peer_address) = (peer_identity(), peer_did());
    let mut closed =
        want_payload("closed-want", "plumbing", Some("did:key:hBuyerInbox"), now - 2_000);
    closed["want"]["closes_at_secs"] = json!(now - 1_000);
    let closed = signed_intent(&peer, &peer_address, closed, now - 2_000);
    both_refuse(&h, FIRST_FRIEND, forward, json!({ "envelope": closed }), "want-closed").await;

    let method = "exchange.forwarded-match";
    let ask = |want: &str, matched: &str, source: &str| json!({ "want_id": want, "matched": matched, "source_exchange": source });
    let good = ask(&want_id, &offer, FIRST_FRIEND);
    both_refuse(&h, "did:key:hStranger", method, good, "not-a-friend").await;
    let other_friend = ask(&want_id, &offer, SECOND_FRIEND);
    both_refuse(&h, FIRST_FRIEND, method, other_friend, "source-mismatch").await;
    let unknown = ask("int_none", &offer, FIRST_FRIEND);
    both_refuse(&h, FIRST_FRIEND, method, unknown, "want-unknown").await;
    let wrong = ask(&want_id, &signed_offer("door-offer", "carpentry", now), FIRST_FRIEND);
    both_refuse(&h, FIRST_FRIEND, method, wrong, "not-a-match").await;
    let unsigned = ask(&want_id, "{}", FIRST_FRIEND);
    both_refuse(&h, FIRST_FRIEND, method, unsigned, "malformed record").await;

    // A call from this node is no friend's, and nothing is stored.
    for (method, params) in
        [(forward, json!({ "envelope": offer })), (method, ask(&want_id, &offer, FIRST_FRIEND))]
    {
        let (w, n) = h.local_invoke(services::EXCHANGE, &env(method, params)).await;
        for reply in [w, n] {
            let message = reply["error"]["message"].as_str().unwrap_or_default();
            assert!(message.contains("not-a-friend"), "{method}: {reply}");
        }
    }
    for wasm in [true, false] {
        assert_eq!(service_row_count(&h, wasm, "exchange", "notify_queue").await, 0);
        assert_eq!(service_row_count(&h, wasm, "exchange", "forwarded_wants").await, 0);
    }
}

#[tokio::test]
async fn scenario_345_many_large_finished_notifications_parity() {
    let h = harness().await;
    ensure_filter_exchange(&h).await;
    let now = wall_now();
    let own = owner_identity();
    let own_did = owner_did();
    set_friends(&h, &[FIRST_FRIEND]).await;
    let want = want_payload("large-queue-want", "plumbing", Some("did:key:hBuyerInbox"), now);
    let want_id = publish_intent(&h, &signed_intent(&own, &own_did, want, now)).await;
    drive_exchange(&h).await;

    let big = "x".repeat(64_000);
    let mut rows = Vec::with_capacity(4_200);
    for i in 0..4_200 {
        let id = format!("finished_{i:04}");
        let row = json!({
            "key": id,
            "role": "wanter",
            "own_intent_id": "int_other",
            "own_record_id": "rec_other",
            "own_issuer": "did:key:zOtherOwner",
            "match_intent_id": "int_other_offer",
            "matched_record_id": "rec_other_offer",
            "inbox_address": "did:key:hBuyerInbox",
            "source_exchange": FIRST_FRIEND,
            "matched_envelope": big,
            "retry_until_secs": now + 3_600,
            "keep_until_secs": now + 3_600,
            "state": "done",
            "stopped": false,
            "tries": 1,
            "queued_at_secs": now,
            "not_before_secs": 0,
            "last_polled_secs": 0,
        });
        rows.push((id, serde_json::to_vec(&row).unwrap()));
    }
    for wasm in [true, false] {
        seed_service_rows(&h, wasm, "exchange", "notify_queue", &rows).await;
    }
    let matched = signed_offer("large-offer", "plumbing", now);
    let params = json!({ "want_id": want_id, "matched": matched, "source_exchange": FIRST_FRIEND });
    let (w, n) = from_friend(&h, FIRST_FRIEND, "exchange.forwarded-match", params).await;
    assert!(w["result"].is_object(), "forwarded-match wasm: {w}");
    assert_eq!(stripped(&w), stripped(&n));
    for wasm in [true, false] {
        assert_eq!(service_row_count(&h, wasm, "exchange", "notify_queue").await, 4_201);
    }
}
