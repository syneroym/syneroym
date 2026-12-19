use serde_json::json;
use syneroym_identity::{Identity, substrate};
use syneroym_roym_core::{
    intent::IntentStatus,
    method::exchange::{ExchangeSettings, PublishInput},
    testing::TestHost,
};
use syneroym_signed_record::{Envelope, RecordDraft};

use super::super::publish;
use crate::app::{WITHDRAWALS, search_ops::tests::sample_want_payload};

fn settings() -> ExchangeSettings {
    serde_json::from_value(json!({
        "name": "Guild",
        "rules": "r",
        "area": [],
        "categories": ["carpentry"],
        "support_contact": "s@example.org",
        "dispute_path": "d",
        "retention_secs": 2_592_000,
        "publication_limits": { "window_secs": 86400, "max_per_window": 20 },
        "policy": { "mode": "open" },
        "status_cache_secs": 900
    }))
    .unwrap()
}

fn sign(payload: &syneroym_roym_core::intent::IntentPayload, now: u64) -> String {
    let key = Identity::generate().unwrap();
    let issuer = substrate::derive_did_key(&key.public_key());
    let mut copy = payload.clone();
    copy.intent_id =
        syneroym_roym_core::intent::derive_intent_id(&issuer, copy.kind, &copy.slug).unwrap();
    let draft = RecordDraft {
        version: syneroym_roym_core::intent::INTENT_VERSION,
        record_type: syneroym_roym_core::record::RECORD_INTENT.to_string(),
        subject: copy.intent_id.clone(),
        payload: serde_json::to_value(&copy).unwrap(),
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut env, bytes) = Envelope::unsigned(draft, issuer, None, now).unwrap();
    let sig = z32::encode(&key.sign(&bytes).to_bytes());
    env.attach_signature(sig).unwrap();
    env.to_json().unwrap()
}

#[tokio::test]
async fn withdrawn_versions_of_unknown_intents_write_no_marks() {
    let host = TestHost::default();
    let now = syneroym_roym_core::clock::now_secs();
    syneroym_roym_core::store::ensure_coll(&host, crate::app::SETTINGS, &[]).await.unwrap();
    syneroym_roym_core::store::put_json(
        &host,
        crate::app::SETTINGS,
        crate::app::SETTINGS_KEY,
        &settings(),
    )
    .await
    .unwrap();
    for i in 0..1_000 {
        let mut payload = sample_want_payload("int_unknown", now + 86_400);
        payload.slug = format!("unknown-want-{i}");
        payload.status = IntentStatus::Withdrawn;
        let envelope = sign(&payload, now);
        let out = publish(&host, PublishInput { envelope, storefront: None, thumbnail: None })
            .await
            .unwrap();
        assert_eq!(out.withdrawn, Some(true));
    }
    assert!(
        host.stored_rows(WITHDRAWALS).is_empty(),
        "a withdrawn unknown intent writes no withdrawal mark"
    );
}
