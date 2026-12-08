//! The one place a product record is signed. Holds the node identity and
//! the endpoint registry, derives the per-service signing key the same way
//! `SynSvcNativeService` and `resolve-instance-identity` already do, and
//! applies every refusal rule before it touches the key.
//!
//! Concrete and held `Arc`, not `Weak<dyn …>`: unlike `ConversationHost`
//! and `ServiceProxy` this holds no reference back to the sandbox engine or
//! the native factory, so there is no cycle to guard against.

use std::{
    sync::{
        Arc, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

use syneroym_identity::{
    Identity,
    delegation::{DelegationCertificate, SCOPE_RECORD_SIGNING},
    substrate::derive_did_key,
};
use syneroym_signed_record::{DraftError, Envelope, RecordDraft, disclosure};

use crate::{dht_registry::RevocationReader, local_registry::EndpointRegistry};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SigningPrincipal {
    Service,
    Delegated { delegation_json: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallerBinding<'a> {
    Verified(&'a str),
    Internal,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SigningError {
    #[error("no usable delegation: {0}")]
    NoDelegation(String),
    #[error("refused: {0}")]
    InvalidRecord(String),
    #[error("permission denied")]
    PermissionDenied,
    #[error("internal: {0}")]
    Internal(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SigningIdentity {
    pub signing_did: String,
    pub pubkey_hex: String,
    pub owner_did: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordClock {
    System,
    Fixed(u64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordSalts {
    System,
    Seeded(u64),
}

#[derive(Debug)]
pub struct NodeRecordSigner {
    node_identity: Arc<Identity>,
    registry: EndpointRegistry,
    clock: RecordClock,
    salts: RecordSalts,
    salt_counter: AtomicU64,
    revocations: OnceLock<Arc<RevocationReader>>,
}

impl NodeRecordSigner {
    pub fn new(node_identity: Arc<Identity>, registry: EndpointRegistry) -> Arc<Self> {
        Arc::new(Self {
            node_identity,
            registry,
            clock: RecordClock::System,
            salts: RecordSalts::System,
            salt_counter: AtomicU64::new(0),
            revocations: OnceLock::new(),
        })
    }

    pub fn with_clock(
        node_identity: Arc<Identity>,
        registry: EndpointRegistry,
        clock: RecordClock,
        salts: RecordSalts,
    ) -> Arc<Self> {
        Arc::new(Self {
            node_identity,
            registry,
            clock,
            salts,
            salt_counter: AtomicU64::new(0),
            revocations: OnceLock::new(),
        })
    }

    /// Sets the reader a guest uses to read a master's revoked keys. Set
    /// once, after the node's registry client exists.
    pub fn set_revocation_reader(&self, reader: Arc<RevocationReader>) {
        let _ = self.revocations.set(reader);
    }

    pub fn revocation_reader(&self) -> Option<&Arc<RevocationReader>> {
        self.revocations.get()
    }

    fn service_identity(&self, service_id: &str) -> Result<(Identity, String), SigningError> {
        let owner = self.registry.owner_of(service_id).ok_or_else(|| {
            SigningError::Internal(format!(
                "service '{service_id}' has no recorded owner in endpoint registry"
            ))
        })?;
        let key = self.node_identity.derive_service_identity(&owner, service_id);
        Ok((key, owner))
    }

    pub fn identity(&self, service_id: &str) -> Result<SigningIdentity, SigningError> {
        let (key, owner_did) = self.service_identity(service_id)?;
        Ok(SigningIdentity {
            signing_did: derive_did_key(&key.public_key()),
            pubkey_hex: hex::encode(key.public_key().to_bytes()),
            owner_did: Some(owner_did),
        })
    }

    pub fn fresh_salts(&self, count: u32) -> Result<Vec<[u8; 16]>, SigningError> {
        if count == 0 || count > 256 {
            return Err(SigningError::InvalidRecord(format!(
                "salt count must be between 1 and 256, found {count}"
            )));
        }
        let count = count as usize;
        let mut out = Vec::with_capacity(count);
        match self.salts {
            RecordSalts::System => {
                use rand::RngCore;
                let mut rng = rand::rng();
                for _ in 0..count {
                    let mut b = [0u8; 16];
                    rng.fill_bytes(&mut b);
                    out.push(b);
                }
            }
            RecordSalts::Seeded(seed) => {
                for _ in 0..count {
                    let n = self.salt_counter.fetch_add(1, Ordering::Relaxed);
                    let salt = disclosure::seeded_salt(seed, n);
                    out.push(*salt.as_bytes());
                }
            }
        }
        Ok(out)
    }

    pub fn sign_record(
        &self,
        service_id: &str,
        draft: RecordDraft,
        principal: &SigningPrincipal,
        caller: CallerBinding<'_>,
    ) -> Result<String, SigningError> {
        let now = match self.clock {
            RecordClock::System => SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(|e| SigningError::Internal(e.to_string()))?
                .as_secs(),
            RecordClock::Fixed(t) => t,
        };

        let (key, _owner_did) = self.service_identity(service_id)?;
        let key_did = derive_did_key(&key.public_key());

        let (issuer, delegation) = match principal {
            SigningPrincipal::Service => (key_did, None),
            SigningPrincipal::Delegated { delegation_json } => {
                const MAX_DELEGATION_JSON_BYTES: usize = 16 * 1024;
                if delegation_json.len() > MAX_DELEGATION_JSON_BYTES {
                    return Err(SigningError::NoDelegation(format!(
                        "delegation certificate length ({}) exceeds maximum limit ({})",
                        delegation_json.len(),
                        MAX_DELEGATION_JSON_BYTES
                    )));
                }

                let cert = DelegationCertificate::from_json(delegation_json).map_err(|e| {
                    SigningError::NoDelegation(format!("not a delegation certificate: {e}"))
                })?;

                if cert.temporary_did != key_did {
                    return Err(SigningError::NoDelegation(format!(
                        "certificate certifies '{}', not this service's signing key '{key_did}'",
                        cert.temporary_did
                    )));
                }

                cert.verify_at(&cert.master_did, &[SCOPE_RECORD_SIGNING], now)
                    .map_err(|e| SigningError::NoDelegation(e.to_string()))?;

                if let CallerBinding::Verified(caller_did) = caller
                    && caller_did != cert.master_did
                {
                    return Err(SigningError::NoDelegation(format!(
                        "certificate names master '{}', which does not match the calling \
                         session's subject '{caller_did}'",
                        cert.master_did
                    )));
                }

                (cert.master_did.clone(), Some(delegation_json.clone()))
            }
        };

        let (mut env, bytes) = Envelope::unsigned(draft, issuer, delegation, now)
            .map_err(|e: DraftError| SigningError::InvalidRecord(e.to_string()))?;
        let sig = key.sign(&bytes).to_bytes();
        env.attach_signature(z32::encode(&sig))
            .map_err(|e| SigningError::Internal(e.to_string()))?;
        env.to_json().map_err(|e| SigningError::Internal(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use syneroym_identity::{delegation::SCOPE_SERVICE_INSTANCE, substrate::resolve_did_key};
    use syneroym_signed_record::{VerifyOptions, verify_json};

    use super::*;
    use crate::storage::MockStorage;

    fn sample_draft() -> RecordDraft {
        RecordDraft {
            version: 1,
            record_type: "listing".to_string(),
            subject: "sub_1".to_string(),
            payload: json!({"key": "val"}),
            expires_at_secs: None,
            supersedes: None,
        }
    }

    async fn make_registry() -> EndpointRegistry {
        let reg = EndpointRegistry::new(Arc::new(MockStorage::new())).await.unwrap();
        reg.set_owner("svc1".to_string(), "did:key:zDefaultOwner".to_string()).await.unwrap();
        reg
    }

    #[tokio::test]
    async fn unowned_service_is_refused_by_record_signer() {
        let node_id = Arc::new(Identity::generate().unwrap());
        let registry = EndpointRegistry::new(Arc::new(MockStorage::new())).await.unwrap();
        let signer = NodeRecordSigner::new(node_id, registry);

        let err = signer.identity("unowned_svc").unwrap_err();
        assert!(matches!(err, SigningError::Internal(_)));

        let err = signer
            .sign_record(
                "unowned_svc",
                sample_draft(),
                &SigningPrincipal::Service,
                CallerBinding::Internal,
            )
            .unwrap_err();
        assert!(matches!(err, SigningError::Internal(_)));
    }

    #[tokio::test]
    async fn a_service_principal_signs_under_the_derived_key_and_verifies() {
        let node_id = Arc::new(Identity::generate().unwrap());
        let registry = make_registry().await;
        let signer = NodeRecordSigner::new(node_id, registry);

        let json_str = signer
            .sign_record(
                "svc1",
                sample_draft(),
                &SigningPrincipal::Service,
                CallerBinding::Internal,
            )
            .unwrap();

        let id = signer.identity("svc1").unwrap();
        let opts =
            VerifyOptions::new(SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs());
        let verified = verify_json(&json_str, &opts.expecting(&id.signing_did)).unwrap();
        assert_eq!(verified.issuer, id.signing_did);
    }

    #[tokio::test]
    async fn the_derived_key_matches_what_resolve_instance_identity_reports() {
        let node_id = Arc::new(Identity::generate().unwrap());
        let owner = Identity::generate().unwrap();
        let owner_did = derive_did_key(&owner.public_key());
        let registry = make_registry().await;
        registry.set_owner("svc1".to_string(), owner_did.clone()).await.unwrap();

        let signer = NodeRecordSigner::new(node_id.clone(), registry);
        let id_signer = signer.identity("svc1").unwrap();

        let expected_key = node_id.derive_service_identity(&owner_did, "svc1");
        let expected_did = derive_did_key(&expected_key.public_key());
        let expected_hex = hex::encode(expected_key.public_key().to_bytes());

        assert_eq!(id_signer.signing_did, expected_did);
        assert_eq!(id_signer.pubkey_hex, expected_hex);
        assert_eq!(id_signer.owner_did, Some(owner_did));
    }

    #[tokio::test]
    async fn a_delegated_certificate_over_another_key_is_refused() {
        let node_id = Arc::new(Identity::generate().unwrap());
        let master = Identity::generate().unwrap();
        let other_key = Identity::generate().unwrap();
        let registry = make_registry().await;
        let signer = NodeRecordSigner::new(node_id, registry);

        let cert = DelegationCertificate::issue(
            &master,
            other_key.public_key(),
            3600,
            SCOPE_RECORD_SIGNING.to_string(),
        )
        .unwrap();

        let err = signer
            .sign_record(
                "svc1",
                sample_draft(),
                &SigningPrincipal::Delegated { delegation_json: cert.to_json().unwrap() },
                CallerBinding::Internal,
            )
            .unwrap_err();

        assert!(matches!(err, SigningError::NoDelegation(_)));
    }

    #[tokio::test]
    async fn a_service_instance_scoped_certificate_is_refused_as_a_delegation() {
        let node_id = Arc::new(Identity::generate().unwrap());
        let master = Identity::generate().unwrap();
        let registry = make_registry().await;
        let signer = NodeRecordSigner::new(node_id, registry);

        let id = signer.identity("svc1").unwrap();
        let pubkey = resolve_did_key(&id.signing_did).unwrap();

        let cert =
            DelegationCertificate::issue(&master, pubkey, 3600, SCOPE_SERVICE_INSTANCE.to_string())
                .unwrap();

        let err = signer
            .sign_record(
                "svc1",
                sample_draft(),
                &SigningPrincipal::Delegated { delegation_json: cert.to_json().unwrap() },
                CallerBinding::Internal,
            )
            .unwrap_err();

        assert!(matches!(err, SigningError::NoDelegation(_)));
    }

    #[tokio::test]
    async fn an_already_expired_delegated_certificate_is_refused_at_signing_time() {
        let node_id = Arc::new(Identity::generate().unwrap());
        let master = Identity::generate().unwrap();
        let registry = make_registry().await;
        let signer = NodeRecordSigner::new(node_id, registry);

        let id = signer.identity("svc1").unwrap();
        let pubkey = resolve_did_key(&id.signing_did).unwrap();

        let cert =
            DelegationCertificate::issue(&master, pubkey, 0, SCOPE_RECORD_SIGNING.to_string())
                .unwrap();

        let err = signer
            .sign_record(
                "svc1",
                sample_draft(),
                &SigningPrincipal::Delegated { delegation_json: cert.to_json().unwrap() },
                CallerBinding::Internal,
            )
            .unwrap_err();

        assert!(matches!(err, SigningError::NoDelegation(_)));
    }

    #[tokio::test]
    async fn a_verified_caller_whose_did_does_not_match_the_certificates_master_is_refused() {
        let node_id = Arc::new(Identity::generate().unwrap());
        let master = Identity::generate().unwrap();
        let master_did = derive_did_key(&master.public_key());
        let registry = make_registry().await;
        let signer = NodeRecordSigner::new(node_id, registry);

        let id = signer.identity("svc1").unwrap();
        let pubkey = resolve_did_key(&id.signing_did).unwrap();

        let cert =
            DelegationCertificate::issue(&master, pubkey, 3600, SCOPE_RECORD_SIGNING.to_string())
                .unwrap();

        let err = signer
            .sign_record(
                "svc1",
                sample_draft(),
                &SigningPrincipal::Delegated { delegation_json: cert.to_json().unwrap() },
                CallerBinding::Verified("did:key:z6M_wrong_caller"),
            )
            .unwrap_err();

        assert!(matches!(err, SigningError::NoDelegation(msg) if msg.contains("does not match")));

        // Correct caller succeeds
        let res = signer.sign_record(
            "svc1",
            sample_draft(),
            &SigningPrincipal::Delegated { delegation_json: cert.to_json().unwrap() },
            CallerBinding::Verified(&master_did),
        );
        assert!(res.is_ok());
    }

    #[tokio::test]
    async fn an_internal_caller_presenting_any_valid_certificate_is_not_checked_against_a_caller_did()
     {
        let node_id = Arc::new(Identity::generate().unwrap());
        let master = Identity::generate().unwrap();
        let registry = make_registry().await;
        let signer = NodeRecordSigner::new(node_id, registry);

        let id = signer.identity("svc1").unwrap();
        let pubkey = resolve_did_key(&id.signing_did).unwrap();

        let cert =
            DelegationCertificate::issue(&master, pubkey, 3600, SCOPE_RECORD_SIGNING.to_string())
                .unwrap();

        let res = signer.sign_record(
            "svc1",
            sample_draft(),
            &SigningPrincipal::Delegated { delegation_json: cert.to_json().unwrap() },
            CallerBinding::Internal,
        );
        assert!(res.is_ok());
    }

    #[tokio::test]
    async fn a_float_payload_is_refused_as_invalid_record() {
        let node_id = Arc::new(Identity::generate().unwrap());
        let registry = make_registry().await;
        let signer = NodeRecordSigner::new(node_id, registry);

        let mut draft = sample_draft();
        draft.payload = json!({"amount": 10.5});

        let err = signer
            .sign_record("svc1", draft, &SigningPrincipal::Service, CallerBinding::Internal)
            .unwrap_err();

        assert!(matches!(err, SigningError::InvalidRecord(_)));
    }

    #[tokio::test]
    async fn two_signers_with_the_same_node_identity_and_owner_produce_identical_bytes() {
        let node_id = Arc::new(Identity::generate().unwrap());
        let owner = Identity::generate().unwrap();
        let owner_did = derive_did_key(&owner.public_key());

        let reg1 = make_registry().await;
        reg1.set_owner("svc1".to_string(), owner_did.clone()).await.unwrap();
        let signer1 = NodeRecordSigner::with_clock(
            node_id.clone(),
            reg1,
            RecordClock::Fixed(1_800_000_000),
            RecordSalts::Seeded(42),
        );

        let reg2 = make_registry().await;
        reg2.set_owner("svc1".to_string(), owner_did).await.unwrap();
        let signer2 = NodeRecordSigner::with_clock(
            node_id,
            reg2,
            RecordClock::Fixed(1_800_000_000),
            RecordSalts::Seeded(42),
        );

        let json1 = signer1
            .sign_record(
                "svc1",
                sample_draft(),
                &SigningPrincipal::Service,
                CallerBinding::Internal,
            )
            .unwrap();

        let json2 = signer2
            .sign_record(
                "svc1",
                sample_draft(),
                &SigningPrincipal::Service,
                CallerBinding::Internal,
            )
            .unwrap();

        assert_eq!(json1, json2);
    }

    #[tokio::test]
    async fn fresh_salts_are_sixteen_bytes_and_differ() {
        let node_id = Arc::new(Identity::generate().unwrap());
        let registry = make_registry().await;
        let signer = NodeRecordSigner::new(node_id, registry);

        let salts = signer.fresh_salts(5).unwrap();
        assert_eq!(salts.len(), 5);
        for s in &salts {
            assert_eq!(s.len(), 16);
        }
        for i in 0..salts.len() {
            for j in (i + 1)..salts.len() {
                assert_ne!(salts[i], salts[j]);
            }
        }
    }

    #[tokio::test]
    async fn seeded_salts_repeat_for_the_same_seed() {
        let node_id1 = Arc::new(Identity::generate().unwrap());
        let registry1 = make_registry().await;
        let signer1 = NodeRecordSigner::with_clock(
            node_id1,
            registry1,
            RecordClock::System,
            RecordSalts::Seeded(999),
        );

        let node_id2 = Arc::new(Identity::generate().unwrap());
        let registry2 = make_registry().await;
        let signer2 = NodeRecordSigner::with_clock(
            node_id2,
            registry2,
            RecordClock::System,
            RecordSalts::Seeded(999),
        );

        let salts1 = signer1.fresh_salts(10).unwrap();
        let salts2 = signer2.fresh_salts(10).unwrap();
        assert_eq!(salts1, salts2);
    }

    #[tokio::test]
    async fn count_zero_and_257_are_refused() {
        let node_id = Arc::new(Identity::generate().unwrap());
        let registry = make_registry().await;
        let signer = NodeRecordSigner::new(node_id, registry);

        assert!(matches!(signer.fresh_salts(0).unwrap_err(), SigningError::InvalidRecord(_)));
        assert!(matches!(signer.fresh_salts(257).unwrap_err(), SigningError::InvalidRecord(_)));
    }
}
