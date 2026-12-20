use serde_json::json;
use syneroym_roym_core::{
    clock,
    intent::{IntentPayload, IntentStatus},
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

fn code(resp: syneroym_roym_core::envelope::Response) -> String {
    let err = resp.error.expect("refusal");
    err.data
        .as_ref()
        .and_then(|data| data.get("code"))
        .and_then(serde_json::Value::as_str)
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
    let refused = find_for_want(&host, FindForWantInput { intent_id: "int_missing".to_string() })
        .await
        .unwrap_err();
    assert_eq!(code(refused), "want-unknown");

    // Offering is not a want.
    serve_intent(&host, sample_payload());
    let refused = find_for_want(&host, FindForWantInput { intent_id: "int_offer".to_string() })
        .await
        .unwrap_err();
    assert_eq!(code(refused), "not-a-want");

    // A want past its close time.
    let mut past = sample_want_payload("int_past", now + 10);
    past.want.as_mut().unwrap().closes_at_secs = now.saturating_sub(1);
    serve_intent(&host, past);
    let refused = find_for_want(&host, FindForWantInput { intent_id: "int_past".to_string() })
        .await
        .unwrap_err();
    assert_eq!(code(refused), "want-closed");

    // A withdrawn want.
    let mut withdrawn = sample_want_payload("int_withdrawn", now + 5_000);
    withdrawn.status = IntentStatus::Withdrawn;
    serve_intent(&host, withdrawn);
    let refused = find_for_want(&host, FindForWantInput { intent_id: "int_withdrawn".to_string() })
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
    let out = find_for_want(&host, FindForWantInput { intent_id: "int_good".to_string() })
        .await
        .expect("an active want finds");
    assert!(out.page.hits.is_empty());
    assert!(out.page.outcomes.is_empty());
}
