use serde_json::json;
use syneroym_app_host::types::{invocation::CallerOrigin, revocations::AnchorRevocations};
use syneroym_roym_core::{
    eep::{Cause, EepPayload, EepStatus, MIN_EEP_LIFE_SECS},
    envelope::Request,
    method::{
        NoParams,
        obligation::{EepGetInput, ForkProofInput},
    },
    record::Envelope,
    testing::TestHost,
};

use super::*;
use crate::app::{
    self,
    tests::{Person, clock_now, error_code, issue_to, person, stored_ids},
    views,
};

fn set_good_anchor(host: &TestHost, master_did: &str, now: u64) {
    host.set_anchor(master_did, Ok(AnchorRevocations { entries: Vec::new(), signed_at_secs: now }));
}

fn setup_pair(now: u64) -> (Person, Person) {
    let alice = person();
    let bob = person();
    alice.use_service_id();
    bob.use_service_id();
    set_good_anchor(&alice.host, &alice.master_did, now);
    set_good_anchor(&alice.host, &bob.master_did, now);
    set_good_anchor(&bob.host, &alice.master_did, now);
    set_good_anchor(&bob.host, &bob.master_did, now);
    (alice, bob)
}

#[tokio::test]
async fn issuer_records_fork_on_mismatch_and_fork_proof_verifies_pairs() {
    let now = clock_now();
    let (alice, bob) = setup_pair(now);
    let v1_a = issue_to(&alice, &bob.master_did).await.envelope;
    let env_a = Envelope::from_json(&v1_a).unwrap();
    let p_a: EepPayload = serde_json::from_value(env_a.payload.clone()).unwrap();

    // Sign a conflicting v1 for the exact same eep_id and version (different holder
    // -> different record id).
    let other_holder = person();
    let p_b = EepPayload {
        holder_did: other_holder.master_did.clone(),
        face_value_minor: p_a.face_value_minor + 100,
        expires_at_secs: now + MIN_EEP_LIFE_SECS,
        status: EepStatus::Live,
        cause: Cause::Issued {
            agreement: "rec_agreement_1".to_string(),
            commitment_id: "c1".to_string(),
        },
        ..p_a.clone()
    };
    let v1_b = records::sign_eep_payload(&alice.host, &p_b).await.unwrap();
    let id_a = env_a.record_id().unwrap();
    let id_b = Envelope::from_json(&v1_b).unwrap().record_id().unwrap();
    assert_ne!(id_a, id_b);

    // Acknowledge carrying v1_b in `versions` triggers issuer fork detection.
    alice.host.set_caller_origin(CallerOrigin::Verified("did:key:zRelay".to_string()));
    let resp = app::invoke(
        &alice.host,
        Request {
            method: "obligation.acknowledge".into(),
            params: json!({ "acknowledgements": [], "versions": [v1_b] }),
        },
    )
    .await;
    assert!(resp.error.is_none());

    let expected_fork_key = fork_key(&p_a.eep_id, 1, &id_b);
    assert!(stored_ids(&alice.host, EEPS).contains(&expected_fork_key));

    let list = views::list(&alice.host, NoParams {}).await.unwrap();
    assert!(list.issued[0].fork);
    let got = views::get(&alice.host, EepGetInput { eep_id: p_a.eep_id.clone(), version: None })
        .await
        .unwrap();
    assert!(got.fork);

    // eep.fork-proof accepts the conflicting pair.
    let fp = proof(&bob.host, ForkProofInput { a: v1_a.clone(), b: v1_b.clone() }).await.unwrap();
    assert_eq!(fp.eep_id, p_a.eep_id);
    assert_eq!(fp.version, 1);
    assert_eq!(fp.issuer_did, alice.master_did);
    assert_eq!(fp.a, id_a);
    assert_eq!(fp.b, id_b);

    // eep.fork-proof refuses identical records and records from different issuers.
    let same = proof(&bob.host, ForkProofInput { a: v1_a.clone(), b: v1_a.clone() }).await;
    assert!(same.is_err());

    let carol = person();
    set_good_anchor(&bob.host, &carol.master_did, now);
    let v_carol = issue_to(&carol, &bob.master_did).await.envelope;
    let diff_issuer = proof(&bob.host, ForkProofInput { a: v1_a, b: v_carol }).await;
    assert!(diff_issuer.is_err());
    let _ = error_code;
}
