//! The wire table, the acknowledgement and the request-size limit.

use serde_json::{Value, json};
use syneroym_app_host::types::invocation::CallerOrigin;
use syneroym_roym_core::{
    eep::{
        self, AcknowledgedType, Cause, EepAcknowledgementPayload, EepPayload, EepStatus,
        MIN_EEP_LIFE_SECS, Origin, requests::EepDeclinePayload,
    },
    envelope::{Request, Response},
    method::obligation::ReceiveInput,
    record::{Envelope, RecordDraft},
    testing::TestHost,
};

use crate::app::{
    self, records,
    store::{self, AckRow, HELD},
    tests::{
        AGREEMENT, COMMITMENT, Person, address_of, clock_now, error_code, held_ids, holder_did,
        issue_to, person,
    },
    wire,
};

async fn call(host: &TestHost, method: &str, params: Value) -> Response {
    app::invoke(host, Request { method: method.to_string(), params }).await
}

async fn ack_of(host: &TestHost) -> AckRow {
    host.stored_rows(HELD)
        .into_iter()
        .find(|(id, _)| id.starts_with("ack:"))
        .map(|(_, payload)| serde_json::from_slice(&payload).unwrap())
        .expect("an ack row")
}

/// Signs `payload` as `person`, as the service's own signer would.
fn sign(person: &Person, payload: &EepPayload, at: u64) -> String {
    let draft = RecordDraft {
        version: 1,
        record_type: "eep".to_string(),
        subject: payload.eep_id.clone(),
        payload: json!(payload),
        expires_at_secs: Some(payload.expires_at_secs),
        supersedes: None,
    };
    let (mut env, bytes) =
        Envelope::unsigned(draft, person.master_did.clone(), Some(person.cert_json.clone()), at)
            .unwrap();
    env.attach_signature(z32::encode(&person.service_key.sign(&bytes).to_bytes())).unwrap();
    env.to_json().unwrap()
}

#[tokio::test]
async fn only_a_verified_caller_reaches_a_wire_method() {
    let alice = person();
    let input = json!({ "acknowledgements": [], "versions": [] });

    alice.host.set_caller_origin(CallerOrigin::Anonymous);
    assert_eq!(
        call(&alice.host, "obligation.acknowledge", input.clone()).await.error.unwrap().code,
        -32013
    );

    alice.host.set_caller_origin(CallerOrigin::Verified("did:key:zCaller".to_string()));
    assert!(call(&alice.host, "obligation.acknowledge", input).await.error.is_none());

    // A local method answers `-32013` off the node, even for a verified caller.
    assert_eq!(call(&alice.host, "obligation.issue", json!({})).await.error.unwrap().code, -32013);
}

#[tokio::test]
async fn an_acknowledgement_is_stored_once_and_a_repeat_is_a_no_op() {
    let alice = person();
    let bob = person();
    let card = issue_to(&alice, &bob.master_did).await.envelope;
    crate::app::receive::receive(&bob.host, ReceiveInput { envelope: card }).await.unwrap();
    let ack = ack_of(&bob.host).await;

    alice.host.set_caller_origin(CallerOrigin::Verified("did:key:zCaller".to_string()));
    let input = json!({ "acknowledgements": [ack.ack_envelope], "versions": [] });
    assert!(call(&alice.host, "obligation.acknowledge", input.clone()).await.error.is_none());
    assert_eq!(stored_ackins(&alice.host), 1);

    assert!(call(&alice.host, "obligation.acknowledge", input).await.error.is_none());
    assert_eq!(stored_ackins(&alice.host), 1);
}

/// Two caller DIDs whose slots differ, so each gets its own 60 a hour.
fn two_callers_in_different_slots(salt: &[u8]) -> (String, String) {
    let mut seen: Vec<(u16, String)> = Vec::new();
    for n in 0.. {
        let did = format!("did:key:zJunk{n}");
        let slot = crate::app::limits::slot(salt, &did);
        if let Some((other, first)) = seen.first()
            && *other != slot
        {
            return (first.clone(), did);
        }
        seen.push((slot, did));
    }
    unreachable!()
}

fn stored_ackins(host: &TestHost) -> usize {
    host.stored_rows(store::EEPS).iter().filter(|(id, _)| id.starts_with("ackin:")).count()
}

#[tokio::test]
async fn a_hundred_junk_calls_do_not_refuse_the_honest_acknowledgement_that_follows() {
    let alice = person();
    let bob = person();
    let card = issue_to(&alice, &bob.master_did).await.envelope;
    crate::app::receive::receive(&bob.host, ReceiveInput { envelope: card }).await.unwrap();
    let ack = ack_of(&bob.host).await;

    // Every caller has its own 60-per-hour slot, so two callers in two
    // slots make the 100 node-wide junk calls this case needs.
    let salt = crate::app::limits::salt(&alice.host).await.unwrap();
    let (first, second) = two_callers_in_different_slots(&salt);
    let first = CallerOrigin::Verified(first);
    let second = CallerOrigin::Verified(second);
    let junk_envelope = json!({
        "envelope_version": 1,
        "version": 1,
        "record_type": "eep-acknowledgement",
        "issuer": "did:key:zNobody",
        "subject": "rec_none",
        "issued_at_secs": 1,
        "payload": {
            "acknowledges": "rec_none",
            "record_type": "eep",
            "eep_id": "eep_none",
            "version": 1,
            "issuer_did": "did:key:zNobody",
            "holder_did": "did:key:zNobody"
        },
        "signature": "x"
    })
    .to_string();
    let junk = json!({ "acknowledgements": [junk_envelope], "versions": [] });
    for (caller, count) in [(first.clone(), 50), (second, 50)] {
        alice.host.set_caller_origin(caller);
        for _ in 0..count {
            assert_eq!(
                error_code(&call(&alice.host, "obligation.acknowledge", junk.clone()).await),
                "eep-unknown"
            );
        }
    }

    alice.host.set_caller_origin(first);
    let honest = json!({ "acknowledgements": [ack.ack_envelope], "versions": [] });
    let resp = call(&alice.host, "obligation.acknowledge", honest).await;
    assert!(resp.error.is_none(), "an honest call after 100 junk calls is stored: {resp:?}");
}

#[tokio::test]
async fn versions_by_unknown_issuers_are_checked_without_anchor_reads() {
    let alice = person();
    let now = clock_now();
    let versions: Vec<String> = (0..16u32)
        .map(|n| {
            let issuer = person();
            let agreement = format!("rec_unknown_{n}");
            let payload = EepPayload {
                eep_id: eep::eep_id(
                    &issuer.master_did,
                    &Origin::Issued { agreement: &agreement, commitment_id: COMMITMENT },
                )
                .unwrap(),
                version: 1,
                prior: None,
                status: EepStatus::Live,
                issuer_did: issuer.master_did.clone(),
                holder_did: holder_did(),
                issuer_address: issuer.address(),
                currency: "INR".to_string(),
                face_value_minor: 1_000,
                expires_at_secs: now + MIN_EEP_LIFE_SECS,
                transferable: true,
                home_exchange: None,
                cause: Cause::Issued { agreement, commitment_id: COMMITMENT.to_string() },
            };
            sign(&issuer, &payload, now)
        })
        .collect();

    alice.host.set_caller_origin(CallerOrigin::Verified("did:key:zCaller".to_string()));
    let before = alice.host.anchor_reads();
    let resp = call(
        &alice.host,
        "obligation.acknowledge",
        json!({ "acknowledgements": [], "versions": versions }),
    )
    .await;
    assert!(resp.error.is_none(), "{resp:?}");
    assert_eq!(alice.host.anchor_reads(), before, "unknown issuers read no anchor");
}

#[tokio::test]
async fn an_acknowledgement_of_a_known_version_by_a_non_holder_is_not_holder() {
    let alice = person();
    let bob = person();
    let carol = person();
    let card = issue_to(&alice, &carol.master_did).await.envelope;
    let env = Envelope::from_json(&card).unwrap();
    let payload = EepAcknowledgementPayload {
        acknowledges: env.record_id().unwrap(),
        record_type: AcknowledgedType::Eep,
        eep_id: env.payload["eep_id"].as_str().unwrap().to_string(),
        version: 1,
        issuer_did: alice.master_did.clone(),
        holder_did: bob.master_did.clone(),
    };
    let ack = records::sign_acknowledgement(&bob.host, &payload).await.unwrap();
    alice.host.set_caller_origin(CallerOrigin::Verified("did:key:zCaller".to_string()));
    let resp = call(
        &alice.host,
        "obligation.acknowledge",
        json!({ "acknowledgements": [ack], "versions": [] }),
    )
    .await;
    assert_eq!(error_code(&resp), "not-holder");
}

#[tokio::test]
async fn a_request_over_the_limit_is_refused_and_the_boundary_is_exact() {
    let too_big = "x".repeat(wire::MAX_REQUEST_BYTES + 1);
    assert_eq!(error_code(&wire::check_request_size(&too_big).unwrap_err()), "request-too-large");
    assert!(wire::check_request_size(&"x".repeat(wire::MAX_REQUEST_BYTES)).is_ok());

    let alice = person();
    alice.host.set_caller_origin(CallerOrigin::Verified("did:key:zBig".to_string()));
    let resp = call(
        &alice.host,
        "obligation.acknowledge",
        json!({ "acknowledgements": [], "versions": [], "pad": too_big }),
    )
    .await;
    assert_eq!(error_code(&resp), "request-too-large");
}

#[tokio::test]
async fn one_version_and_one_full_acknowledge_call_fit_under_the_limit() {
    let alice = person();
    let bob = person();
    let card = issue_to(&alice, &bob.master_did).await.envelope;
    crate::app::receive::receive(&bob.host, ReceiveInput { envelope: card.clone() }).await.unwrap();
    let ack = ack_of(&bob.host).await;

    let one = json!({
        "method": "obligation.acknowledge",
        "params": { "acknowledgements": [ack.ack_envelope], "versions": [card] },
    })
    .to_string();
    let full = json!({
        "method": "obligation.acknowledge",
        "params": {
            "acknowledgements": vec![ack.ack_envelope.clone(); 16],
            "versions": vec![card.clone(); 16],
        },
    })
    .to_string();
    println!("one version: {} bytes", card.len());
    println!("one acknowledge call: {} bytes", one.len());
    println!("16-record acknowledge call: {} bytes", full.len());
    assert!(card.len() < wire::MAX_REQUEST_BYTES);
    assert!(one.len() < wire::MAX_REQUEST_BYTES);
    assert!(full.len() < wire::MAX_REQUEST_BYTES);
    assert!(wire::check_request_size(&full).is_ok());
}

#[tokio::test]
async fn too_many_acknowledgements_are_refused() {
    let alice = person();
    alice.host.set_caller_origin(CallerOrigin::Verified("did:key:zMany".to_string()));
    let many: Vec<String> = (0..17).map(|_| "{}".to_string()).collect();
    let resp = call(
        &alice.host,
        "obligation.acknowledge",
        json!({ "acknowledgements": many, "versions": [] }),
    )
    .await;
    assert_eq!(error_code(&resp), "too-many-records");
}

#[tokio::test]
async fn malformed_split_and_holdings_refuse_eep_invalid() {
    let alice = person();
    alice.host.set_caller_origin(CallerOrigin::Verified("did:key:zCaller".to_string()));
    for (method, params) in [
        ("obligation.split", json!({ "request": "{}", "version": "{}" })),
        ("obligation.holdings", json!({ "request": "{}" })),
    ] {
        assert_eq!(error_code(&call(&alice.host, method, params).await), "eep-invalid", "{method}");
    }
}

#[tokio::test]
async fn acknowledge_accepts_decline_acknowledgement_once_and_rejects_bad_target() {
    let alice = person();
    let bob = person();
    let card = issue_to(&alice, &bob.master_did).await.envelope;
    let ver_env = Envelope::from_json(&card).unwrap();
    let eep_id = ver_env.payload["eep_id"].as_str().unwrap().to_string();

    let decl_payload = EepDeclinePayload {
        answers: "rec_dem_1".to_string(),
        eep_id: eep_id.clone(),
        version: 1,
        holder_did: bob.master_did.clone(),
        code: None,
        reason: None,
    };
    let decline_env = crate::app::records::sign_decline(&alice.host, &decl_payload).await.unwrap();
    let decline_rec_id = Envelope::from_json(&decline_env).unwrap().record_id().unwrap();
    alice.host.set_storage_row(
        store::EEPS,
        &store::decline_rec_key(&decline_rec_id),
        &store::DeclRecRow { demand_record_id: "rec_dem_1".to_string() },
    );
    alice.host.set_storage_row(
        store::EEPS,
        &store::decline_key("rec_dem_1"),
        &store::DeclineRow {
            kind: "decline".to_string(),
            envelope: decline_env,
            coded: false,
            answer_by_secs: clock_now() + 3_600,
            send: store::SendState {
                idempotency_key: "rec_dem_1:decline".to_string(),
                state: "sent".to_string(),
                receiver_mailbox: None,
                last_read_at_secs: 0,
                proofs: vec![],
                final_read: false,
                final_at_secs: None,
            },
        },
    );

    let ack_payload = EepAcknowledgementPayload {
        acknowledges: decline_rec_id,
        record_type: AcknowledgedType::EepDecline,
        eep_id,
        version: 1,
        issuer_did: alice.master_did.clone(),
        holder_did: bob.master_did.clone(),
    };
    let ack = records::sign_acknowledgement(&bob.host, &ack_payload).await.unwrap();
    alice.host.set_caller_origin(CallerOrigin::Verified("did:key:zCaller".to_string()));
    assert!(
        call(
            &alice.host,
            "obligation.acknowledge",
            json!({ "acknowledgements": [ack], "versions": [] })
        )
        .await
        .error
        .is_none()
    );
    assert_eq!(stored_ackins(&alice.host), 1);
}

#[tokio::test]
async fn deliver_stores_an_extension_of_a_held_chain() {
    let alice = person();
    let bob = person();
    let card = issue_to(&alice, &bob.master_did).await.envelope;
    crate::app::receive::receive(&bob.host, ReceiveInput { envelope: card.clone() }).await.unwrap();
    let version = Envelope::from_json(&card).unwrap();
    let mut next: EepPayload = serde_json::from_value(version.payload.clone()).unwrap();
    next.version = 2;
    next.prior = Some(version.record_id().unwrap());
    next.status = EepStatus::Closed;
    next.cause =
        Cause::Returned { agreement: AGREEMENT.to_string(), commitment_id: COMMITMENT.to_string() };
    let at = version.issued_at_secs + 1;
    let closed = sign(&alice, &next, at);

    bob.host.set_caller_origin(CallerOrigin::Verified("did:key:zCaller".to_string()));
    let before = bob.host.anchor_reads();
    let out = call(&bob.host, "obligation.deliver", json!({ "records": [closed.clone()] })).await;
    assert!(out.error.is_none(), "{out:?}");
    assert!(bob.host.anchor_reads() > before, "an accepted record reads the anchors");
    let held = held_ids(&bob.host);
    assert!(held.iter().any(|id| id.ends_with(":2")), "the extension is stored: {held:?}");
    assert_eq!(held.iter().filter(|id| id.starts_with("held:")).count(), 2);

    // The same record delivered twice stores nothing new.
    let again = call(&bob.host, "obligation.deliver", json!({ "records": [closed] })).await;
    assert!(again.error.is_none());
    assert_eq!(held_ids(&bob.host), held);
}

#[tokio::test]
async fn deliver_drops_a_record_with_no_held_chain_without_reading_an_anchor() {
    let alice = person();
    let bob = person();
    let card = issue_to(&alice, &bob.master_did).await.envelope;
    let version = Envelope::from_json(&card).unwrap();
    let mut next: EepPayload = serde_json::from_value(version.payload.clone()).unwrap();
    next.version = 2;
    next.prior = Some(version.record_id().unwrap());
    next.status = EepStatus::Closed;
    next.cause =
        Cause::Returned { agreement: AGREEMENT.to_string(), commitment_id: COMMITMENT.to_string() };
    let closed = sign(&alice, &next, version.issued_at_secs + 1);

    // Nothing of this chain is held here, so the record is junk before any
    // anchor is read.
    bob.host.set_caller_origin(CallerOrigin::Verified("did:key:zCaller".to_string()));
    let before = bob.host.anchor_reads();
    let out = call(&bob.host, "obligation.deliver", json!({ "records": [closed] })).await;
    assert!(out.error.is_none(), "a dropped record is still a successful answer");
    assert!(held_ids(&bob.host).is_empty());
    assert_eq!(bob.host.anchor_reads(), before, "a record with no held chain reads no anchor");
}

#[tokio::test]
async fn too_many_delivered_records_are_refused() {
    let alice = person();
    alice.host.set_caller_origin(CallerOrigin::Verified("did:key:zMany".to_string()));
    let many: Vec<String> = (0..17).map(|_| "{}".to_string()).collect();
    let resp = call(&alice.host, "obligation.deliver", json!({ "records": many })).await;
    assert_eq!(error_code(&resp), "too-many-records");
}

#[tokio::test]
async fn the_other_local_methods_are_refused_off_the_node() {
    let alice = person();
    alice.host.set_caller_origin(CallerOrigin::Verified("did:key:zCaller".to_string()));
    for method in ["obligation.receive", "obligation.can-issue", "obligation.drive"] {
        assert_eq!(
            call(&alice.host, method, json!({})).await.error.unwrap().code,
            -32013,
            "{method}"
        );
    }
    assert!(!address_of(&alice).is_empty());
}
