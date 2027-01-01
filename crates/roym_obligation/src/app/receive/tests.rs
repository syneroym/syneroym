//! `receive` and the acknowledgement it queues.

use serde_json::Value;
use syneroym_app_host::types::revocations::{
    AnchorRevocations as WitAnchor, RevocationReason, RevokedKey,
};
use syneroym_roym_core::{
    clock,
    eep::{self, Cause, EepPayload, EepStatus},
    method::{
        NoParams,
        obligation::{EepGetInput, EepVerifyInput, HeldCheckInput, ReceiveInput},
    },
    record::Envelope,
    testing::TestHost,
};

use crate::app::{
    receive, records,
    store::{AckRow, HELD, HeldRow, OutRow, fork_key, held_key},
    tests::{LIFE, error_code, held_ids, issue_to, last_ack_state, person, stored_versions},
    verify, views,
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
    assert_eq!(ack.send.state, "pending");
    assert_eq!(ack.send.proofs.len(), 0);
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
            holder_did: bob.master_did.clone(),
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

#[tokio::test]
async fn held_check_verifies_latest_live_version_record_and_issuer() {
    let alice = person();
    let bob = person();
    let carol = person();
    let now = clock::now_secs();
    let card = issue_to(&alice, &bob.master_did).await.envelope;
    receive::receive(&bob.host, receive_input(&card)).await.unwrap();

    let env = Envelope::from_json(&card).unwrap();
    let payload = eep::parse_payload(&env.payload).unwrap();
    let rec_id = env.record_id().unwrap();

    let good = HeldCheckInput {
        eep_id: payload.eep_id.clone(),
        version: 1,
        eep_record: rec_id.clone(),
        issuer_did: alice.master_did.clone(),
        for_deal: None,
    };
    let before_queries = bob.host.queries().len();
    assert!(receive::held_check(&bob.host, good.clone()).await.unwrap().held);
    assert_eq!(bob.host.queries().len(), before_queries, "held_check uses get_row, not a query");

    // Other record id -> eep-not-held.
    let mut bad_rec = good.clone();
    bad_rec.eep_record = "rec_other".to_string();
    assert_eq!(
        error_code(&receive::held_check(&bob.host, bad_rec).await.unwrap_err()),
        "eep-not-held"
    );

    // Other issuer -> eep-terms-mismatch.
    let mut bad_issuer = good.clone();
    bad_issuer.issuer_did = carol.master_did.clone();
    assert_eq!(
        error_code(&receive::held_check(&bob.host, bad_issuer).await.unwrap_err()),
        "eep-terms-mismatch"
    );

    // Expired -> eep-not-held.
    assert_eq!(
        error_code(
            &receive::held_check_at(&bob.host, good.clone(), now + LIFE + 10).await.unwrap_err()
        ),
        "eep-not-held"
    );

    // Older version (when version 2 exists) -> eep-not-held.
    bob.host.set_storage_row(
        HELD,
        &held_key(&payload.eep_id, 2),
        &HeldRow {
            envelope: card.clone(),
            eep_id: payload.eep_id.clone(),
            version: 2,
            holder_did: bob.master_did.clone(),
            issuer_did: alice.master_did.clone(),
            issuer_address: alice.address(),
            status: "live".to_string(),
            expires_at_secs: now + LIFE,
            revocation: "unknown".to_string(),
        },
    );
    assert_eq!(
        error_code(&receive::held_check(&bob.host, good.clone()).await.unwrap_err()),
        "eep-not-held"
    );

    // Latest version closed -> eep-not-held.
    bob.host.set_storage_row(
        HELD,
        &held_key(&payload.eep_id, 2),
        &HeldRow {
            envelope: card,
            eep_id: payload.eep_id,
            version: 2,
            holder_did: bob.master_did.clone(),
            issuer_did: alice.master_did.clone(),
            issuer_address: alice.address(),
            status: "closed".to_string(),
            expires_at_secs: now + LIFE,
            revocation: "unknown".to_string(),
        },
    );
    let mut v2 = good;
    v2.version = 2;
    assert_eq!(error_code(&receive::held_check(&bob.host, v2).await.unwrap_err()), "eep-not-held");
}

#[tokio::test]
async fn a_compromised_version_counts_only_with_an_acknowledgement_before_the_revocation() {
    let alice = person();
    let bob = person();
    let now = bob.host.now();
    let card = issue_to(&alice, &bob.master_did).await.envelope;
    receive::receive(&bob.host, receive_input(&card)).await.unwrap();
    // Both parties publish an anchor: the holder's acknowledgement must have a
    // known-good key to serve as a countersign.
    bob.host.set_anchor(&bob.master_did, Ok(WitAnchor { entries: vec![], signed_at_secs: now }));

    let later = || WitAnchor {
        entries: vec![RevokedKey {
            key: alice.service_did.clone(),
            revoked_at_secs: now + 60,
            effective_from_secs: now + 60,
            reason: RevocationReason::Compromised,
        }],
        signed_at_secs: now,
    };
    bob.host.set_anchor(&alice.master_did, Ok(later()));
    let saved = verify::verify(&bob.host, EepVerifyInput { envelope: card.clone() }).await.unwrap();
    assert!(saved.verified);
    assert_eq!(saved.revocation_status.as_deref(), Some("good"));

    let earlier = WitAnchor {
        entries: vec![RevokedKey {
            key: alice.service_did.clone(),
            revoked_at_secs: now - 60,
            effective_from_secs: now - 60,
            reason: RevocationReason::Compromised,
        }],
        signed_at_secs: now,
    };
    bob.host.set_anchor(&alice.master_did, Ok(earlier));
    let refused = verify::verify(&bob.host, EepVerifyInput { envelope: card }).await.unwrap();
    assert!(!refused.verified);
    assert!(refused.reason.unwrap().contains("compromised"));
}

#[tokio::test]
async fn receiving_conflicting_v2_records_a_fork_without_replacing_held() {
    let alice = person();
    let bob = person();
    let now = bob.host.now();
    alice.use_service_id();
    bob.host.set_anchor(&alice.master_did, Ok(WitAnchor { entries: vec![], signed_at_secs: now }));
    bob.host.set_anchor(&bob.master_did, Ok(WitAnchor { entries: vec![], signed_at_secs: now }));

    let v1_env = issue_to(&alice, &bob.master_did).await.envelope;
    let out1 = receive::receive(&bob.host, receive_input(&v1_env)).await.unwrap();
    assert!(!out1.fork);
    let env1 = Envelope::from_json(&v1_env).unwrap();
    let id1 = env1.record_id().unwrap();
    let p1: EepPayload = serde_json::from_value(env1.payload).unwrap();

    // Issuer signs two different v2s both extending v1 (e.g. a split closing vs
    // a return). Bob receives v2_a first, then v2_b.
    let v2_a = records::sign_next_version(
        &alice.host,
        &p1,
        &id1,
        EepStatus::Closed,
        Cause::Returned { agreement: "rec_ret_a".to_string(), commitment_id: "c1".to_string() },
        p1.expires_at_secs,
    )
    .await
    .unwrap();
    let v2_b = records::sign_next_version(
        &alice.host,
        &p1,
        &id1,
        EepStatus::Closed,
        Cause::Returned { agreement: "rec_ret_b".to_string(), commitment_id: "c1".to_string() },
        p1.expires_at_secs,
    )
    .await
    .unwrap();
    let id2_a = Envelope::from_json(&v2_a).unwrap().record_id().unwrap();
    let id2_b = Envelope::from_json(&v2_b).unwrap().record_id().unwrap();
    assert_ne!(id2_a, id2_b);

    let out_a = receive::receive(&bob.host, receive_input(&v2_a)).await.unwrap();
    assert!(out_a.verified);
    assert!(!out_a.fork);

    // Repeating v2_a stays a clean no-op with fork: false.
    let out_repeat = receive::receive(&bob.host, receive_input(&v2_a)).await.unwrap();
    assert!(!out_repeat.fork);

    // Receiving v2_b records fork without replacing held:...:2.
    let out_b = receive::receive(&bob.host, receive_input(&v2_b)).await.unwrap();
    assert!(out_b.verified);
    assert!(out_b.fork);

    let held2_bytes =
        rows_of(&bob.host).into_iter().find(|(id, _)| id == &held_key(&p1.eep_id, 2)).unwrap().1;
    let held2: HeldRow = serde_json::from_slice(&held2_bytes).unwrap();
    assert_eq!(Envelope::from_json(&held2.envelope).unwrap().record_id().unwrap(), id2_a);
    assert!(held_ids(&bob.host).contains(&fork_key(&p1.eep_id, 2, &id2_b)));

    let list = views::list(&bob.host, NoParams {}).await.unwrap();
    assert!(list.held[0].fork);
    let got =
        views::get(&bob.host, EepGetInput { eep_id: p1.eep_id, version: None }).await.unwrap();
    assert!(got.fork);
}
