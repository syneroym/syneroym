use std::{
    collections::BTreeMap,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use serde_json::{Value, json};
use syneroym_core::dht_registry::{
    DEFAULT_ENDPOINT_NOT_AFTER_SECS, EndpointInfo, EndpointMailbox, EndpointType,
    MasterAnchorPayload, MasterAnchorResolver, RevocationReader,
};
use syneroym_identity::{
    DelegationCertificate, Identity, delegation::SCOPE_SERVICE_INSTANCE, substrate,
};
use syneroym_mailbox_format::{
    DEPOSIT_PROOF_VERSION, DepositProof, MailboxSecretKey, MessageContent, Receipt, Recipient,
    Sender, StoredFacts, seal_seeded,
};

use super::helpers::*;

#[derive(Debug)]
struct EmptyAnchors;

#[async_trait::async_trait]
impl MasterAnchorResolver for EmptyAnchors {
    async fn resolve_master_anchor(
        &self,
        _master_id: &str,
    ) -> Result<MasterAnchorPayload, anyhow::Error> {
        Err(anyhow::anyhow!("not used"))
    }

    async fn resolve_master_anchor_any_age(
        &self,
        master_id: &str,
    ) -> Result<MasterAnchorPayload, anyhow::Error> {
        let anchors: BTreeMap<String, MasterAnchorPayload> = BTreeMap::new();
        anchors.get(master_id).cloned().ok_or_else(|| anyhow::anyhow!("no anchor for {master_id}"))
    }
}

fn identity() -> (Identity, String) {
    let key = Identity::generate().unwrap();
    let did = substrate::derive_did_key(&key.public_key());
    (key, did)
}

#[tokio::test]
async fn both_builds_check_deposit_proofs_identically() {
    let h = harness().await;
    let resolver = Arc::new(EmptyAnchors);
    let wasm_signer = h.wasm_engine.record_signer.get().expect("wasm stack signer");
    wasm_signer.set_revocation_reader(Arc::new(RevocationReader::new(resolver.clone())));
    let native_signer = h.native_factory.record_signer().expect("native stack signer");
    native_signer.set_revocation_reader(Arc::new(RevocationReader::new(resolver)));

    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    let (sender_master, _) = identity();
    let (sender_instance, _) = identity();
    let (receiver_master, receiver_did) = identity();
    let (mailbox_id, mailbox_did) = identity();
    let mailbox_key = MailboxSecretKey::derive_from_master(&receiver_master);

    let signed_endpoint = EndpointInfo {
        service_id: receiver_did.clone(),
        substrate_id: receiver_did.clone(),
        endpoint_type: EndpointType::Service,
        mechanisms: Vec::new(),
        nickname: None,
        is_private: false,
        ttl: None,
        not_after: now + DEFAULT_ENDPOINT_NOT_AFTER_SECS,
        generation: 1,
        mailbox: Some(EndpointMailbox { service_id: mailbox_did, key: mailbox_key.public_key() }),
    }
    .sign(&receiver_master)
    .unwrap();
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
        idempotency_key: "dem_parity".to_string(),
    };
    let seeded = seal_seeded(
        &content,
        Recipient { service_id: &receiver_did, mailbox_key: &mailbox_key.public_key() },
        Sender { instance: &sender_instance, certificate: &cert },
        3600,
        now,
    )
    .unwrap();
    let stored_at = now + 5;
    let facts = StoredFacts::for_deposit(
        signed_endpoint.info.mailbox.as_ref().unwrap().service_id.as_str(),
        &cert.master_did,
        &seeded.sealed.deposit,
    );
    let stored_receipt = Receipt::sign_stored(&mailbox_id, &facts, stored_at).unwrap();
    let proof = DepositProof {
        proof_version: DEPOSIT_PROOF_VERSION,
        receiver_record: serde_json::to_string(&signed_endpoint).unwrap(),
        destination: receiver_did.clone(),
        sender: cert.master_did,
        deposit_id: seeded.sealed.deposit.deposit_id,
        ttl_secs: seeded.sealed.deposit.ttl_secs,
        seal_seed: seeded.seal_seed,
        plaintext: seeded.plaintext,
        stored_receipt,
        final_receipt: None,
    };
    let proof_json = serde_json::to_string(&proof).unwrap();

    for interface_name in ["obligation", "transaction"] {
        let req = json!({
            "op": "check-deposit-proof",
            "proof": proof_json,
            "interface_name": interface_name,
        })
        .to_string();
        let wasm = h.wasm.run(&req).await.unwrap();
        let native = h.native.run(&req).await.unwrap();
        assert_eq!(wasm, native, "deposit proof check must match for {interface_name}");
        let value: Value = serde_json::from_str(&wasm).unwrap();
        if interface_name == "obligation" {
            assert_eq!(value["ok"]["checked"]["destination"], receiver_did);
            assert_eq!(value["ok"]["checked"]["stored_at_secs"], stored_at);
        } else {
            assert_eq!(value["ok"]["err"], "wrong-call");
        }
    }
}
