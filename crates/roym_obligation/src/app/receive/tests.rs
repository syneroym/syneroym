//! `receive` and the acknowledgement it queues.

use serde_json::Value;
use syneroym_app_host::types::revocations::{
    AnchorRevocations as WitAnchor, RevocationReason, RevokedKey,
};
use syneroym_roym_core::{
    clock, method::obligation::ReceiveInput, record::Envelope, testing::TestHost,
};

use crate::app::{
    receive,
    store::{AckRow, HELD, HeldRow, OutRow, held_key},
    tests::{error_code, held_ids, issue_to, last_ack_state, person, stored_versions},
};

fn rows_of(host: &TestHost) -> Vec<(String, Vec<u8>)> {
    host.stored_rows(HELD)
}

fn receive_input(envelope: &str) -> ReceiveInput {
    ReceiveInput { envelope: envelope.to_string() }
}

#[tokio::test]
async fn a_received_version_is_stored_and_acknowledged_once() {
    let alice = person();
    let bob = person();
    let card = issue_to(&alice, &bob.master_did).await.envelope;

    let out = receive::receive(&bob.host, receive_input(&card)).await.unwrap();
    assert!(out.verified);
    assert_eq!(out.revocation, "unknown");

    let ids = held_ids(&bob.host);
    let held_prefix = "held:";
    let ack_id = ids.iter().find(|id| id.starts_with("ack:")).expect("an ack row").clone();
    let out_id = ids.iter().find(|id| id.starts_with("out:")).expect("an out row").clone();
    let held = ids.iter().find(|id| id.starts_with(held_prefix)).expect("a held row");

    let held_row: HeldRow = row(&bob.host, held);
    assert_eq!(held_row.issuer_did, alice.master_did);
    assert_eq!(held_row.issuer_address, alice.address());
    assert_eq!(held_row.status, "live");
    assert_eq!(held_row.revocation, "unknown");

    let ack: AckRow = row(&bob.host, &ack_id);
    assert_eq!(ack.state, "pending");
    assert_eq!(ack.proofs.len(), 0);
    let ack_env = Envelope::from_json(&ack.ack_envelope).unwrap();
    let version = stored_versions(&alice.host).remove(0);
    let version_env = Envelope::from_json(&version.envelope).unwrap();
    assert_eq!(ack_env.subject, version_env.record_id().unwrap());
    assert_eq!(ack_env.payload["holder_did"], bob.master_did);
    assert_eq!(ack_env.payload["record_type"], "eep");

    let out_row: OutRow = row(&bob.host, &out_id);
    assert_eq!(out_row.target, alice.address());
    assert_eq!(out_row.method, "obligation.acknowledge");
    assert!(out_row.deposit_first);
    assert!(out_row.retry_until_secs > clock::now_secs());

    // A repeat is a no-op: one signature, three rows.
    let before = bob.signs();
    let again = receive::receive(&bob.host, receive_input(&card)).await.unwrap();
    assert_eq!(again.revocation, out.revocation);
    assert_eq!(bob.signs(), before);
    assert_eq!(held_ids(&bob.host).len(), 3);
}

fn row<T: serde::de::DeserializeOwned>(host: &TestHost, id: &str) -> T {
    let rows = host.stored_rows(HELD);
    let payload = rows
        .into_iter()
        .find(|(row_id, _)| row_id == id)
        .map(|(_, payload)| payload)
        .expect("row exists");
    serde_json::from_slice(&payload).unwrap()
}

#[tokio::test]
async fn a_version_for_another_holder_is_refused_and_makes_no_row() {
    let alice = person();
    let bob = person();
    let carol = person();
    let card = issue_to(&alice, &carol.master_did).await.envelope;

    let err = receive::receive(&bob.host, receive_input(&card)).await.unwrap_err();
    assert_eq!(error_code(&err), "not-holder");
    assert!(held_ids(&bob.host).is_empty());
    assert_eq!(bob.signs(), 0);
}

#[tokio::test]
async fn a_tampered_version_is_eep_invalid_and_makes_no_row() {
    let alice = person();
    let bob = person();
    let card = issue_to(&alice, &bob.master_did).await.envelope;
    let mut value: Value = serde_json::from_str(&card).unwrap();
    value["payload"]["face_value_minor"] = serde_json::json!(1);
    let tampered = value.to_string();

    let err = receive::receive(&bob.host, receive_input(&tampered)).await.unwrap_err();
    assert_eq!(error_code(&err), "eep-invalid");
    assert!(held_ids(&bob.host).is_empty());
}

#[tokio::test]
async fn a_version_signed_by_a_retired_key_is_refused_with_no_row() {
    let alice = person();
    let bob = person();
    let now = clock::now_secs();
    let card = issue_to(&alice, &bob.master_did).await.envelope;
    bob.host.set_anchor(
        &alice.master_did,
        Ok(WitAnchor {
            entries: vec![RevokedKey {
                key: alice.service_did.clone(),
                revoked_at_secs: now - 60,
                effective_from_secs: now - 60,
                reason: RevocationReason::Retired,
            }],
            signed_at_secs: now,
        }),
    );

    let err = receive::receive(&bob.host, receive_input(&card)).await.unwrap_err();
    assert_eq!(error_code(&err), "eep-invalid");
    assert!(held_ids(&bob.host).is_empty());
}

#[tokio::test]
async fn a_version_signed_by_a_compromised_key_with_no_countersign_is_refused_with_no_row() {
    let alice = person();
    let bob = person();
    let now = clock::now_secs();
    let card = issue_to(&alice, &bob.master_did).await.envelope;
    bob.host.set_anchor(
        &alice.master_did,
        Ok(WitAnchor {
            entries: vec![RevokedKey {
                key: alice.service_did.clone(),
                revoked_at_secs: now - 120,
                effective_from_secs: now - 60,
                reason: RevocationReason::Compromised,
            }],
            signed_at_secs: now,
        }),
    );

    let err = receive::receive(&bob.host, receive_input(&card)).await.unwrap_err();
    assert_eq!(error_code(&err), "eep-invalid");
    assert!(held_ids(&bob.host).is_empty());
}

#[tokio::test]
async fn the_racing_loser_returns_the_stored_verdict_and_signs_nothing() {
    let alice = person();
    let bob = person();
    let card = issue_to(&alice, &bob.master_did).await.envelope;
    let version = stored_versions(&alice.host).remove(0);
    let env = Envelope::from_json(&version.envelope).unwrap();
    // Another `receive` won the fence and stored the row already.
    bob.host.set_storage_row(
        HELD,
        &held_key(env.payload["eep_id"].as_str().unwrap(), 1),
        &HeldRow {
            envelope: version.envelope.clone(),
            eep_id: env.payload["eep_id"].as_str().unwrap().to_string(),
            version: 1,
            issuer_did: alice.master_did.clone(),
            issuer_address: alice.address(),
            status: "live".to_string(),
            expires_at_secs: env.payload["expires_at_secs"].as_u64().unwrap(),
            revocation: "unknown".to_string(),
        },
    );

    let out = receive::receive(&bob.host, receive_input(&card)).await.unwrap();
    assert_eq!(out.revocation, "unknown");
    assert_eq!(bob.signs(), 0, "the loser's acknowledgement is never stored or sent");
    let ids = held_ids(&bob.host);
    assert_eq!(ids.len(), 1);
    assert!(ids[0].starts_with("held:"));
    let ack = last_ack_state(&bob.host);
    assert!(ack.is_none());
}

#[tokio::test]
async fn a_version_whose_acknowledgement_already_exists_is_not_acknowledged_twice() {
    let alice = person();
    let bob = person();
    let card = issue_to(&alice, &bob.master_did).await.envelope;
    receive::receive(&bob.host, receive_input(&card)).await.unwrap();
    let first: AckRow = rows_of(&bob.host)
        .into_iter()
        .find(|(id, _)| id.starts_with("ack:"))
        .map(|(_, payload)| serde_json::from_slice(&payload).unwrap())
        .unwrap();
    receive::receive(&bob.host, receive_input(&card)).await.unwrap();
    let second: AckRow = rows_of(&bob.host)
        .into_iter()
        .find(|(id, _)| id.starts_with("ack:"))
        .map(|(_, payload)| serde_json::from_slice(&payload).unwrap())
        .unwrap();
    assert_eq!(first, second);
    assert_eq!(bob.signs(), 1);
}
