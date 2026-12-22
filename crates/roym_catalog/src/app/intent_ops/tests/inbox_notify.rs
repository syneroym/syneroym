use std::sync::{Arc, atomic::AtomicUsize};

use serde_json::{Value, json};
use syneroym_app_host::types::{
    invocation::CallerOrigin,
    signing::{Principal, SigningIdentity},
};
use syneroym_identity::Identity;
use syneroym_roym_core::{
    clock,
    intent::IntentPayload,
    record::{Envelope, RecordDraft},
    signing::{
        CERTIFICATE_ID, CERTIFICATES, DelegationCertificate, MAX_CERTIFICATE_LIFETIME_SECS,
        SCOPE_RECORD_SIGNING, StoredCertificate,
    },
    testing::{TestHost, register_inbox_address},
};

use super::super::{SetIntentInput, set};

const INBOX: &str = "did:key:zInboxAddress";

struct Person {
    host: TestHost,
    owner_did: String,
}

fn person() -> Person {
    let master = Arc::new(Identity::generate().unwrap());
    let owner_did = syneroym_identity::substrate::derive_did_key(&master.public_key());
    let service_key = Identity::from_bytes(&[7; 32]);
    let service_did = syneroym_identity::substrate::derive_did_key(&service_key.public_key());
    let cert = DelegationCertificate::issue(
        &master,
        service_key.public_key(),
        MAX_CERTIFICATE_LIFETIME_SECS,
        SCOPE_RECORD_SIGNING.to_string(),
    )
    .unwrap();
    let host = TestHost::default();
    host.set_caller_origin(CallerOrigin::Internal);
    host.set_now(clock::now_secs());
    host.set_signing_id(SigningIdentity {
        signing_did: service_did,
        pubkey_hex: String::new(),
        owner_did: Some(owner_did.clone()),
    });
    host.set_storage_row(
        CERTIFICATES,
        CERTIFICATE_ID,
        &StoredCertificate {
            signing_did: syneroym_identity::substrate::derive_did_key(&service_key.public_key()),
            master_did: owner_did.clone(),
            issued_at_secs: cert.issued_at_secs,
            expires_at_secs: cert.expires_at_secs,
            certificate: cert.to_json().unwrap(),
        },
    );
    let owner_for_signer = owner_did.clone();
    let cert_json = cert.to_json().unwrap();
    let signs = Arc::new(AtomicUsize::new(0));
    let key = Arc::new(service_key);
    host.set_record_signer(move |draft, principal, now| {
        signs.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let (issuer, delegation) = match principal {
            Principal::Service => (owner_for_signer.clone(), None),
            Principal::Delegated(_) => (owner_for_signer.clone(), Some(cert_json.clone())),
        };
        let payload: Value = serde_json::from_str(&draft.payload).unwrap();
        let core = RecordDraft {
            version: draft.version,
            record_type: draft.record_type,
            subject: draft.subject,
            payload,
            expires_at_secs: draft.expires_at_secs,
            supersedes: draft.supersedes,
        };
        let (mut env, bytes) = Envelope::unsigned(core, issuer, delegation, now).unwrap();
        env.attach_signature(z32::encode(&key.sign(&bytes).to_bytes())).unwrap();
        Ok(env.to_json().unwrap())
    });
    register_inbox_address(&host, INBOX);
    Person { host, owner_did }
}

fn want_params(slug: &str, notify: Option<bool>) -> Value {
    let now = clock::now_secs();
    let mut value = json!({
        "kind": "want",
        "slug": slug,
        "lang": "en",
        "title": "Rice",
        "summary": "Need rice.",
        "categories": ["groceries"],
        "conversation_address": "did:key:zConv",
        "want": {
            "description": { "lang": "en", "text": "Need a bag of rice" },
            "area": { "kind": "named", "label": "Near the market" },
            "window": { "earliest_secs": 0, "latest_secs": now + 3_600 },
            "closes_at_secs": now + 3_600,
            "gives": [{ "kind": "currency", "methods": ["cash"] }],
            "budget": { "currency": "INR", "max_minor": 50_000 }
        }
    });
    if let Some(notify) = notify {
        value["notify"] = json!(notify);
    }
    value
}

fn offer_params(slug: &str, notify: Option<bool>) -> Value {
    let mut value = json!({
        "slug": slug,
        "lang": "en",
        "title": "Rice bag",
        "summary": "A bag of rice.",
        "categories": ["groceries"],
        "conversation_address": "did:key:zConv",
        "shop_address": "did:key:zShop",
        "price": { "currency": "INR", "model": "fixed", "amount_minor": 500, "tax_included": true }
    });
    if let Some(notify) = notify {
        value["notify"] = json!(notify);
    }
    value
}

async fn save(
    person: &Person,
    params: Value,
) -> Result<IntentPayload, syneroym_roym_core::envelope::Response> {
    let input: SetIntentInput = serde_json::from_value(params).unwrap();
    let out = set(&person.host, input).await?;
    let stored = syneroym_roym_core::store::get_json::<_, Value>(
        &person.host,
        crate::app::INTENTS,
        &out.intent_id,
    )
    .await
    .unwrap()
    .unwrap();
    let envelope = stored["envelope"].as_str().unwrap();
    let env = Envelope::from_json(envelope).unwrap();
    Ok(serde_json::from_value(env.payload).unwrap())
}

#[tokio::test]
async fn a_new_want_gets_inbox_address_and_an_offering_does_not() {
    let person = person();
    let want = save(&person, want_params("want-default", None)).await.unwrap();
    assert_eq!(want.inbox_address.as_deref(), Some(INBOX));
    let offer = save(&person, offer_params("offer-default", None)).await.unwrap();
    assert_eq!(offer.inbox_address, None);
}

#[tokio::test]
async fn notify_true_and_false_win_over_the_kind_default() {
    let person = person();
    let offer = save(&person, offer_params("offer-on", Some(true))).await.unwrap();
    assert_eq!(offer.inbox_address.as_deref(), Some(INBOX));
    let want = save(&person, want_params("want-off", Some(false))).await.unwrap();
    assert_eq!(want.inbox_address, None);
}

#[tokio::test]
async fn an_update_without_notify_keeps_the_prior_state() {
    let person = person();
    let first = save(&person, want_params("want-keep", None)).await.unwrap();
    assert_eq!(first.inbox_address.as_deref(), Some(INBOX));
    let second = save(&person, want_params("want-keep", None)).await.unwrap();
    assert_eq!(second.inbox_address.as_deref(), Some(INBOX));
    let off = save(&person, want_params("want-keep", Some(false))).await.unwrap();
    assert_eq!(off.inbox_address, None);
    let still_off = save(&person, want_params("want-keep", None)).await.unwrap();
    assert_eq!(still_off.inbox_address, None);
}

#[tokio::test]
async fn a_failing_inbox_sibling_gives_inbox_unavailable() {
    let person = person();
    person.host.on_call("inbox", "inbox.address", |_| {
        Err(syneroym_app_host::types::proxy::ProxyError::Internal("down".to_string()))
    });
    let err = save(&person, want_params("want-fail", None)).await.unwrap_err();
    assert_eq!(err.error.unwrap().message, "inbox-unavailable");
}

#[tokio::test]
async fn invalid_want_refusal_comes_before_the_inbox_call() {
    let person = person();
    let mut params = want_params("want-bad", None);
    params["want"]["gives"] = json!([]);
    let err = save(&person, params).await.unwrap_err();
    assert_eq!(err.error.unwrap().data.unwrap()["code"], "want-gives");
    let _ = person.owner_did;
}

#[tokio::test]
async fn a_failed_prior_read_does_not_turn_notifications_back_on() {
    let person = person();
    let off = save(&person, want_params("want-read-fail", Some(false))).await.unwrap();
    assert_eq!(off.inbox_address, None);
    person.host.fail_read(crate::app::INTENTS, &off.intent_id);
    let err = save(&person, want_params("want-read-fail", None)).await.unwrap_err();
    assert_eq!(err.error.unwrap().code, -32603);
    person.host.fail_read(crate::app::INTENTS, "int_");
    let err = save(&person, want_params("want-new-read-fail", None)).await.unwrap_err();
    assert_eq!(err.error.unwrap().code, -32603);
}
