use std::sync::Arc;

use syneroym_core::{
    dht_registry::{
        MasterAnchorPayload, MasterAnchorResolver, RevocationReader, RevocationReason, RevokedKey,
    },
    local_registry::EndpointRegistry,
    record_signer::NodeRecordSigner,
    storage::MockStorage,
};
use syneroym_identity::{Identity, substrate};
use syneroym_wit_interfaces::signing_host::syneroym::signing::revocations::{
    Host as RevocationsHost, ReadError, RevocationReason as WitReason,
};

use super::tests_events::test_host_state;

#[derive(Debug)]
struct FixedAnchor(MasterAnchorPayload);

#[async_trait::async_trait]
impl MasterAnchorResolver for FixedAnchor {
    async fn resolve_master_anchor(
        &self,
        _master_id: &str,
    ) -> Result<MasterAnchorPayload, anyhow::Error> {
        Err(anyhow::anyhow!("live-key reads are not used here"))
    }

    async fn resolve_master_anchor_any_age(
        &self,
        _master_id: &str,
    ) -> Result<MasterAnchorPayload, anyhow::Error> {
        Ok(self.0.clone())
    }
}

fn master() -> (Identity, String) {
    let key = Identity::generate().unwrap();
    let did = substrate::derive_did_key(&key.public_key());
    (key, did)
}

fn signer_with_reader(anchor: Option<MasterAnchorPayload>) -> Arc<NodeRecordSigner> {
    let registry = EndpointRegistry::new_mock(Arc::new(MockStorage::new()));
    let signer = NodeRecordSigner::new(Arc::new(Identity::generate().unwrap()), registry);
    if let Some(anchor) = anchor {
        signer
            .set_revocation_reader(Arc::new(RevocationReader::new(Arc::new(FixedAnchor(anchor)))));
    }
    signer
}

#[tokio::test]
async fn no_signer_answers_unavailable() {
    let temp = tempfile::tempdir().unwrap();
    let mut host = test_host_state("svc_a", None, false, None, temp.path());
    assert!(matches!(
        RevocationsHost::revoked_keys(&mut host, "did:key:zMaster".to_string()).await,
        Err(ReadError::Unavailable)
    ));
}

#[tokio::test]
async fn a_signer_without_a_reader_answers_unavailable() {
    let temp = tempfile::tempdir().unwrap();
    let mut host = test_host_state("svc_a", None, false, None, temp.path())
        .with_record_signer(Some(signer_with_reader(None)));
    assert!(matches!(
        RevocationsHost::revoked_keys(&mut host, "did:key:zMaster".to_string()).await,
        Err(ReadError::Unavailable)
    ));
}

#[tokio::test]
async fn a_reader_over_an_anchor_returns_its_entries() {
    let temp = tempfile::tempdir().unwrap();
    let (_, did) = master();
    let anchor = MasterAnchorPayload {
        revoked_keys: vec![
            RevokedKey::new(did.clone(), 2_000, 1_000, RevocationReason::Compromised).unwrap(),
        ],
        timestamp: 1_700_000_000_000_000,
        ..Default::default()
    };
    let mut host = test_host_state("svc_a", None, false, None, temp.path())
        .with_record_signer(Some(signer_with_reader(Some(anchor))));

    let answer = RevocationsHost::revoked_keys(&mut host, did.clone()).await.unwrap();
    assert_eq!(answer.signed_at_secs, 1_700_000_000);
    assert_eq!(answer.entries.len(), 1);
    let entry = &answer.entries[0];
    assert_eq!(entry.key, did);
    assert_eq!(entry.revoked_at_secs, 2_000);
    assert_eq!(entry.effective_from_secs, 1_000);
    assert!(matches!(entry.reason, WitReason::Compromised));
}
