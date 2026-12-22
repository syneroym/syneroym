use serde_json::{Value, json};
use syneroym_roym_core::{
    clock,
    envelope::Response,
    intent::{IntentKind, IntentPayload, IntentStatus},
    method::catalog::IntentGetOutput,
    testing::TestHost,
};

use super::{FindForWantInput, find_for_want};
use crate::app::search_ops::tests::{sample_payload, sample_want_payload};

fn envelope(payload: &IntentPayload) -> String {
    json!({
        "envelope_version": 1,
        "version": 1,
        "record_type": "intent",
        "issuer": "did:key:zOwner",
        "subject": payload.intent_id,
        "issued_at_secs": 1_000,
        "payload": payload,
        "signature": "00"
    })
    .to_string()
}

fn serve_intent(host: &TestHost, payload: IntentPayload) {
    host.on_call("catalog", "intent.get", move |_params: String| {
        let out = IntentGetOutput {
            envelope: envelope(&payload),
            record_id: "rec_intent".to_string(),
            intent_id: payload.intent_id.clone(),
            kind: payload.kind,
            status: payload.status,
            updated_at_secs: 1_000,
        };
        Ok(serde_json::to_string(&out).unwrap())
    });
}

fn code(resp: Response) -> String {
    let err = resp.error.expect("refusal");
    err.data
        .as_ref()
        .and_then(|data| data.get("code"))
        .and_then(Value::as_str)
        .unwrap_or(err.message.as_str())
        .to_string()
}

#[tokio::test]
async fn each_bad_want_shape_is_refused_with_its_code() {
    let host = TestHost::default();
    let now = clock::now_secs();
    host.set_now(now);

    // Unknown intent: catalog answers null.
    host.on_call("catalog", "intent.get", |_| Ok("null".to_string()));
    let refused = find_for_want(
        &host,
        FindForWantInput { published_only: false, intent_id: "int_missing".to_string() },
    )
    .await
    .unwrap_err();
    assert_eq!(code(refused), "want-unknown");

    // Offering is not a want.
    serve_intent(&host, sample_payload());
    let refused = find_for_want(
        &host,
        FindForWantInput { published_only: false, intent_id: "int_offer".to_string() },
    )
    .await
    .unwrap_err();
    assert_eq!(code(refused), "not-a-want");

    // A want past its close time.
    let mut past = sample_want_payload("int_past", now + 10);
    past.want.as_mut().unwrap().closes_at_secs = now.saturating_sub(1);
    serve_intent(&host, past);
    let refused = find_for_want(
        &host,
        FindForWantInput { published_only: false, intent_id: "int_past".to_string() },
    )
    .await
    .unwrap_err();
    assert_eq!(code(refused), "want-closed");

    // A withdrawn want.
    let mut withdrawn = sample_want_payload("int_withdrawn", now + 5_000);
    withdrawn.status = IntentStatus::Withdrawn;
    serve_intent(&host, withdrawn);
    let refused = find_for_want(
        &host,
        FindForWantInput { published_only: false, intent_id: "int_withdrawn".to_string() },
    )
    .await
    .unwrap_err();
    assert_eq!(code(refused), "want-closed");
}

#[tokio::test]
async fn an_active_want_runs_the_shared_find() {
    let host = TestHost::default();
    let now = clock::now_secs();
    host.set_now(now);
    let payload = sample_want_payload("int_good", now + 5_000);
    serve_intent(&host, payload);
    let out = find_for_want(
        &host,
        FindForWantInput { published_only: false, intent_id: "int_good".to_string() },
    )
    .await
    .expect("an active want finds");
    assert!(out.page.hits.is_empty());
    assert!(out.page.outcomes.is_empty());
}

fn sign_offer(
    owner: &syneroym_identity::Identity,
    issuer: &str,
    now: u64,
) -> (String, String, u64) {
    let mut payload = sample_payload();
    payload.kind = IntentKind::Offer;
    payload.categories = vec!["carpentry".to_string()];
    payload.intent_id =
        syneroym_roym_core::intent::derive_intent_id(issuer, IntentKind::Offer, "own-offer")
            .unwrap();
    payload.slug = "own-offer".to_string();
    payload.inbox_address = None;
    let draft = syneroym_roym_core::record::RecordDraft {
        version: syneroym_roym_core::intent::INTENT_VERSION,
        record_type: syneroym_roym_core::record::RECORD_INTENT.to_string(),
        subject: payload.intent_id.clone(),
        payload: serde_json::to_value(&payload).unwrap(),
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut env, bytes) =
        syneroym_roym_core::record::Envelope::unsigned(draft, issuer.to_string(), None, now)
            .unwrap();
    env.attach_signature(z32::encode(&owner.sign(&bytes).to_bytes())).unwrap();
    let record_id = env.record_id().unwrap();
    (env.to_json().unwrap(), record_id, now)
}

async fn put_published(host: &TestHost, intent_id: &str, address: &str, withdrawn: bool, now: u64) {
    crate::app::published_to::ensure_collection(host).await.unwrap();
    let row = crate::app::published_to::PublishedToRow {
        intent_id: intent_id.to_string(),
        address: address.to_string(),
        kind: IntentKind::Want,
        closes_at_secs: None,
        record_id: "rec_1".to_string(),
        published_at_secs: now,
        checked_at_secs: now,
        withdrawn,
        done: false,
        withdrawal: None,
    };
    let key = crate::app::published_to::row_key(intent_id, address);
    syneroym_roym_core::store::put_json(host, crate::app::PUBLISHED_TO, &key, &row).await.unwrap();
}

#[tokio::test]
async fn published_only_limits_sources_refuses_when_none_and_skips_own_offers() {
    let host = TestHost::default();
    let now = clock::now_secs();
    host.set_now(now);
    let owner = syneroym_identity::Identity::from_bytes(&[7; 32]);
    let owner_did = syneroym_identity::substrate::derive_did_key(&owner.public_key());
    host.set_signing_id(syneroym_app_host::types::signing::SigningIdentity {
        signing_did: "did:key:zCatalog".to_string(),
        pubkey_hex: "00".to_string(),
        owner_did: Some(owner_did.clone()),
    });
    let wanted = sample_want_payload("int_good", now + 5_000);
    serve_intent(&host, wanted.clone());
    let refused = find_for_want(
        &host,
        FindForWantInput { published_only: true, intent_id: "int_good".to_string() },
    )
    .await
    .unwrap_err();
    assert_eq!(code(refused), "not-published");

    put_published(&host, "int_good", "did:key:zLive", false, now).await;
    put_published(&host, "int_good", "did:key:zDead", true, now).await;
    let (envelope, record_id, issued_at) = sign_offer(&owner, &owner_did, now);
    let live_calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let dead_calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let live_counter = live_calls.clone();
    host.on_call("did:key:zLive", "exchange.search", move |_| {
        live_counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let output = syneroym_roym_core::browse::BrowseOutput {
            answered_at_secs: now,
            results: vec![syneroym_roym_core::browse::BrowseResult {
                intent_id: "int_offer_own".to_string(),
                record_id: record_id.clone(),
                envelope: envelope.clone(),
                issued_at_secs: issued_at,
                variant_ids: Vec::new(),
                area_match: syneroym_roym_core::browse::AreaMatch::NotQueried,
                thumb: None,
            }],
            ..Default::default()
        };
        Ok(serde_json::to_string(&output).unwrap())
    });
    let dead_counter = dead_calls.clone();
    host.on_call("did:key:zDead", "exchange.search", move |_| {
        dead_counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok(serde_json::to_string(&syneroym_roym_core::browse::BrowseOutput::default()).unwrap())
    });
    let out = find_for_want(
        &host,
        FindForWantInput { published_only: true, intent_id: "int_good".to_string() },
    )
    .await
    .unwrap();
    assert_eq!(live_calls.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert_eq!(dead_calls.load(std::sync::atomic::Ordering::SeqCst), 0);
    assert!(out.page.hits.is_empty(), "the person's own offer is skipped: {:?}", out.page);
}

async fn put_published_at(host: &TestHost, intent_id: &str, address: &str, published_at_secs: u64) {
    crate::app::published_to::ensure_collection(host).await.unwrap();
    let row = crate::app::published_to::PublishedToRow {
        intent_id: intent_id.to_string(),
        address: address.to_string(),
        kind: IntentKind::Want,
        closes_at_secs: None,
        record_id: "rec_1".to_string(),
        published_at_secs,
        checked_at_secs: published_at_secs,
        withdrawn: false,
        done: false,
        withdrawal: None,
    };
    let key = crate::app::published_to::row_key(intent_id, address);
    syneroym_roym_core::store::put_json(host, crate::app::PUBLISHED_TO, &key, &row).await.unwrap();
}

#[tokio::test]
async fn published_only_asks_the_eight_newest_exchanges() {
    let host = TestHost::default();
    let now = clock::now_secs();
    host.set_now(now);
    host.set_signing_id(syneroym_app_host::types::signing::SigningIdentity {
        signing_did: "did:key:zCatalog".to_string(),
        pubkey_hex: "00".to_string(),
        owner_did: Some("did:key:zOwner".to_string()),
    });
    serve_intent(&host, sample_want_payload("int_nine", now + 5_000));
    for i in 0..9u64 {
        let address = format!("did:key:zExchange{i}");
        put_published_at(&host, "int_nine", &address, now - i).await;
        host.on_call(&address, "exchange.search", |_| {
            Ok(serde_json::to_string(&syneroym_roym_core::browse::BrowseOutput::default()).unwrap())
        });
    }
    let out = find_for_want(
        &host,
        FindForWantInput { published_only: true, intent_id: "int_nine".to_string() },
    )
    .await
    .unwrap();
    assert_eq!(out.page.outcomes.len(), 8);
    let batch = host
        .call_log()
        .into_iter()
        .rev()
        .find(|call| call.calls.len() == 8)
        .expect("one batch of eight sources");
    let asked: Vec<String> = batch
        .calls
        .iter()
        .filter_map(|call| match &call.target {
            syneroym_app_host::types::proxy::CallTarget::Service(address) => Some(address.clone()),
            _ => None,
        })
        .collect();
    assert!(!asked.contains(&"did:key:zExchange8".to_string()), "the oldest is left out");
    assert!(asked.contains(&"did:key:zExchange0".to_string()));
}
