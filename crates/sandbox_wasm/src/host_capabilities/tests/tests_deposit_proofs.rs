use std::{
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use serde_json::json;
use syneroym_core::{
    dht_registry::{
        DEFAULT_ENDPOINT_NOT_AFTER_SECS, EndpointInfo, EndpointMailbox, EndpointType,
        SignedEndpointInfo,
    },
    local_registry::EndpointRegistry,
    record_signer::NodeRecordSigner,
    storage::MockStorage,
};
use syneroym_identity::{
    DelegationCertificate, Identity, delegation::SCOPE_SERVICE_INSTANCE, substrate,
};
use syneroym_mailbox_format::{
    DEPOSIT_PROOF_VERSION, DepositProof, MailboxSecretKey, MessageContent, Receipt, Recipient,
    Sender, StoredFacts, seal_seeded,
};
use syneroym_wit_interfaces::signing_host::syneroym::signing::deposit_proofs::{
    Host as DepositProofsHost, KeyStatus,
};

use super::tests_events::test_host_state;

fn identity() -> (Identity, String) {
    let key = Identity::generate().unwrap();
    let did = substrate::derive_did_key(&key.public_key());
    (key, did)
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs()
}

struct ProofFixture {
    proof: DepositProof,
    receiver_key: Identity,
    mailbox: Identity,
    mailbox_key: MailboxSecretKey,
    stored_at_secs: u64,
    not_after: u64,
}

fn build_fixture(stored_offset_secs: i64) -> ProofFixture {
    let (sender_master, _sender_did) = identity();
    let (sender_instance, _) = identity();
    let (receiver_master, receiver_did) = identity();
    let (mailbox_id, mailbox_did) = identity();
    let mailbox_key = MailboxSecretKey::derive_from_master(&receiver_master);
    let now = now_secs();
    let not_after = now + DEFAULT_ENDPOINT_NOT_AFTER_SECS;

    let endpoint = EndpointInfo {
        service_id: receiver_did.clone(),
        substrate_id: receiver_did.clone(),
        endpoint_type: EndpointType::Service,
        mechanisms: Vec::new(),
        nickname: None,
        is_private: false,
        ttl: None,
        not_after,
        generation: 1,
        mailbox: Some(EndpointMailbox { service_id: mailbox_did, key: mailbox_key.public_key() }),
    };
    let signed_endpoint = endpoint.sign(&receiver_master).unwrap();
    let receiver_record = serde_json::to_string(&signed_endpoint).unwrap();

    let cert = DelegationCertificate::issue(
        &sender_master,
        sender_instance.public_key(),
        3600,
        SCOPE_SERVICE_INSTANCE.to_string(),
    )
    .unwrap();
    let content = MessageContent {
        interface: "obligation".to_string(),
        method: "invoke".to_string(),
        params: json!([
            json!({ "method": "obligation.demand", "params": { "demand": "{}" } }).to_string()
        ]),
        idempotency_key: "dem_1".to_string(),
    };
    let seeded = seal_seeded(
        &content,
        Recipient { service_id: &receiver_did, mailbox_key: &mailbox_key.public_key() },
        Sender { instance: &sender_instance, certificate: &cert },
        3600,
        now,
    )
    .unwrap();
    let stored_at_secs = (now as i64 + stored_offset_secs) as u64;
    let facts = StoredFacts::for_deposit(
        signed_endpoint.info.mailbox.as_ref().unwrap().service_id.as_str(),
        &cert.master_did,
        &seeded.sealed.deposit,
    );
    let stored_receipt = Receipt::sign_stored(&mailbox_id, &facts, stored_at_secs).unwrap();

    let proof = DepositProof {
        proof_version: DEPOSIT_PROOF_VERSION,
        receiver_record,
        destination: receiver_did,
        sender: cert.master_did,
        deposit_id: seeded.sealed.deposit.deposit_id,
        ttl_secs: seeded.sealed.deposit.ttl_secs,
        seal_seed: seeded.seal_seed,
        plaintext: seeded.plaintext,
        stored_receipt,
        final_receipt: None,
    };

    ProofFixture {
        proof,
        receiver_key: receiver_master,
        mailbox: mailbox_id,
        mailbox_key,
        stored_at_secs,
        not_after,
    }
}

fn host_with_signer(temp: &tempfile::TempDir) -> crate::host_capabilities::HostState {
    let registry = EndpointRegistry::new_mock(Arc::new(MockStorage::new()));
    let signer = NodeRecordSigner::new(Arc::new(Identity::generate().unwrap()), registry);
    test_host_state("svc_a", None, false, None, temp.path()).with_record_signer(Some(signer))
}

#[tokio::test]
async fn valid_proof_and_microsecond_timestamp_are_accepted() {
    let temp = tempfile::tempdir().unwrap();
    let mut host = host_with_signer(&temp);
    // Stored only 1 second after signing: this passes only when the pkarr
    // microsecond timestamp is converted to seconds.
    let fixture = build_fixture(1);
    let proof_json = serde_json::to_string(&fixture.proof).unwrap();

    let checked = DepositProofsHost::check(&mut host, proof_json, "obligation".to_string())
        .await
        .expect("valid proof");
    assert_eq!(checked.destination, fixture.proof.destination);
    assert_eq!(checked.sender, fixture.proof.sender);
    assert_eq!(checked.mailbox, substrate::derive_did_key(&fixture.mailbox.public_key()));
    assert_eq!(checked.stored_at_secs, fixture.stored_at_secs);
    assert!(matches!(checked.sender_key_status, KeyStatus::Unknown));
    assert!(checked.final_receipt.is_none());
    let inner: serde_json::Value = serde_json::from_str(&checked.request).unwrap();
    assert_eq!(inner["method"], "obligation.demand");
}

#[tokio::test]
async fn wrong_interface_and_bad_records_are_refused() {
    let temp = tempfile::tempdir().unwrap();
    let mut host = host_with_signer(&temp);
    let fixture = build_fixture(5);
    let proof_json = serde_json::to_string(&fixture.proof).unwrap();

    assert_eq!(
        DepositProofsHost::check(&mut host, proof_json, "transaction".to_string())
            .await
            .unwrap_err(),
        "wrong-call"
    );

    let mut no_mailbox = fixture.proof.clone();
    let mut endpoint: SignedEndpointInfo =
        serde_json::from_str(&no_mailbox.receiver_record).unwrap();
    endpoint.info.mailbox = None;
    let resigned = endpoint.info.sign(&fixture.receiver_key).unwrap();
    no_mailbox.receiver_record = serde_json::to_string(&resigned).unwrap();
    assert_eq!(
        DepositProofsHost::check(
            &mut host,
            serde_json::to_string(&no_mailbox).unwrap(),
            "obligation".to_string(),
        )
        .await
        .unwrap_err(),
        "no-mailbox-record"
    );

    let mut bad_sig = fixture.proof.clone();
    let mut endpoint: SignedEndpointInfo = serde_json::from_str(&bad_sig.receiver_record).unwrap();
    endpoint.pkarr_packet_hex = "deadbeef".to_string();
    bad_sig.receiver_record = serde_json::to_string(&endpoint).unwrap();
    assert_eq!(
        DepositProofsHost::check(
            &mut host,
            serde_json::to_string(&bad_sig).unwrap(),
            "obligation".to_string(),
        )
        .await
        .unwrap_err(),
        "bad-receiver-signature"
    );

    // A stored receipt well before the signed endpoint timestamp (beyond the
    // 24h clock skew window) must fail the record window check even with a
    // valid mailbox signature.
    let early = build_fixture(-2 * 86_400);
    assert_eq!(
        DepositProofsHost::check(
            &mut host,
            serde_json::to_string(&early.proof).unwrap(),
            "obligation".to_string(),
        )
        .await
        .unwrap_err(),
        "outside-record"
    );
    let _ = (fixture.mailbox_key, fixture.not_after);
}
