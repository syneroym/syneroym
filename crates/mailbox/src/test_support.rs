//! Shared test fixtures for the mailbox crate.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use anyhow::anyhow;
use serde_json::{Map, Value};
use syneroym_core::{
    dht_registry::{
        EndpointInfo, EndpointMailbox, EndpointType, MasterAnchorPayload, MasterAnchorResolver,
        RevocationReason, RevokedKey, SignedEndpointInfo,
    },
    host_identity::HostIdentity,
    mailbox::QueueLimits,
};
use syneroym_identity::{
    DelegationCertificate, Identity,
    delegation::SCOPE_SERVICE_INSTANCE,
    substrate,
    substrate::{SubstrateIdentityState, SubstrateIdentityStatus},
};
use syneroym_mailbox_format::{
    MailboxPublicKey, MailboxSecretKey, MessageContent, Receipt, Recipient, Sealed, Sender, seal,
};
use syneroym_passport::{
    CapabilityToken, Lease, LeaseStore, MAILBOX_USE, Proof, Registrar, SignerBinding, child_token,
    issue_passport,
};
use syneroym_rpc::{AuthLevel, CallerContext, CallerProof, SessionContext};

use crate::{caller::Instance, limits::Limits};

pub(crate) struct Member {
    pub master: Identity,
    pub instance: Identity,
    pub cert: DelegationCertificate,
    pub mailbox: MailboxSecretKey,
    pub mailbox_public: MailboxPublicKey,
}

impl Member {
    pub(crate) fn new(lifetime_secs: u64) -> Self {
        let master = Identity::generate().unwrap();
        let instance = Identity::generate().unwrap();
        let cert = DelegationCertificate::issue(
            &master,
            instance.public_key(),
            lifetime_secs,
            SCOPE_SERVICE_INSTANCE.to_string(),
        )
        .unwrap();
        let mailbox = MailboxSecretKey::generate().unwrap();
        let mailbox_public = mailbox.public_key();
        Self { master, instance, cert, mailbox, mailbox_public }
    }

    pub(crate) fn service_id(&self) -> String {
        substrate::derive_did_key(&self.master.public_key())
    }

    pub(crate) fn caller(&self) -> CallerContext {
        CallerContext {
            caller_did: self.service_id(),
            app_instance: None,
            session: SessionContext {
                subject_did: self.service_id(),
                capabilities: Vec::new(),
                ..Default::default()
            },

            auth: AuthLevel::Delegated,
            proof: Some(CallerProof {
                pubkey_hex: hex::encode(self.instance.public_key().to_bytes()),
                delegation_json: Some(self.cert.to_json().unwrap()),
                ..Default::default()
            }),
            on_behalf_did: None,
            delivery: None,
        }
    }

    pub(crate) fn instance(&self) -> Instance {
        Instance {
            master_did: self.service_id(),
            instance_did: self.cert.temporary_did.clone(),
            issued_at_secs: self.cert.issued_at_secs,
        }
    }
}

pub(crate) fn record(member: &Member, mailbox_did: &str) -> SignedEndpointInfo {
    let now = syneroym_passport::now_secs();
    let info = EndpointInfo {
        service_id: member.service_id(),
        substrate_id: member.service_id(),
        endpoint_type: EndpointType::Service,
        mechanisms: Vec::new(),
        nickname: None,
        is_private: false,
        ttl: None,
        not_after: now + 30 * 24 * 3600,
        generation: 0,
        mailbox: Some(EndpointMailbox {
            service_id: mailbox_did.to_string(),
            key: member.mailbox_public,
        }),
    };
    info.sign(&member.master).unwrap()
}

pub(crate) fn sealed_deposit(from: &Member, to: &Member, ttl: u64, now: u64) -> Sealed {
    let content = MessageContent {
        interface: "marker-interface".to_string(),
        method: "marker-method".to_string(),
        params: serde_json::json!({"marker-param-7f3a": "secret-payload-99"}),
        idempotency_key: "test-idem-key".to_string(),
    };
    let sender = Sender { instance: &from.instance, certificate: &from.cert };
    let to_service_id = to.service_id();
    let recipient = Recipient { service_id: &to_service_id, mailbox_key: &to.mailbox_public };
    seal(&content, recipient, sender, ttl, now).unwrap()
}

#[derive(Debug, Default)]
pub(crate) struct Anchors {
    anchors: Mutex<HashMap<String, MasterAnchorPayload>>,
    fail: Mutex<bool>,
}

impl Anchors {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn publish(&self, master_did: &str) {
        let mut map = self.anchors.lock().unwrap();
        map.entry(master_did.to_string()).or_insert_with(|| MasterAnchorPayload {
            revoked_keys: Vec::new(),
            ..Default::default()
        });
    }

    pub(crate) fn revoke(&self, master_did: &str, key_did: &str) {
        self.revoke_entry(
            master_did,
            RevokedKey::new(key_did.to_string(), 0, 0, RevocationReason::Retired).unwrap(),
        );
    }

    pub(crate) fn revoke_entry(&self, master_did: &str, entry: RevokedKey) {
        let mut map = self.anchors.lock().unwrap();
        let payload = map.entry(master_did.to_string()).or_insert_with(|| MasterAnchorPayload {
            revoked_keys: Vec::new(),
            ..Default::default()
        });
        if !payload.lists_key(&entry.key) {
            payload.revoked_keys.push(entry);
        }
    }

    pub(crate) fn set_fail(&self, fail: bool) {
        *self.fail.lock().unwrap() = fail;
    }
}

#[async_trait::async_trait]
impl MasterAnchorResolver for Anchors {
    async fn resolve_master_anchor(
        &self,
        master_id: &str,
    ) -> Result<MasterAnchorPayload, anyhow::Error> {
        if *self.fail.lock().unwrap() {
            return Err(anyhow!("simulated resolver failure"));
        }
        let map = self.anchors.lock().unwrap();
        map.get(master_id).cloned().ok_or_else(|| anyhow!("no anchor for {master_id}"))
    }
}

pub(crate) fn small_limits() -> Limits {
    Limits {
        queue: QueueLimits { max_bytes: 200 * 1024, max_messages: 3, max_ttl_secs: 604_800 },
        receipt_keep_secs: 100,
        max_settled_receipts: 1_000,
        visibility_secs: 10,
        queue_lifetime_secs: 1_000,
        max_total_bytes: 10 * 1024 * 1024,
        max_queues: 4,
    }
}

pub(crate) fn store_with(limits: Limits) -> crate::store::MailboxStore {
    crate::store::MailboxStore::open_in_memory(limits).unwrap()
}

/// A node key for a store opened on disk. Its DID is that store's mailbox DID.
pub(crate) fn test_key() -> Arc<Identity> {
    Arc::new(Identity::generate().unwrap())
}

/// A `stored` receipt at `at` that the mailbox signed.
pub(crate) fn assert_stored_at(receipt: &Receipt, at: u64) {
    match receipt {
        Receipt::Stored { at_secs, proof: Some(_) } => assert_eq!(*at_secs, at),
        other => panic!("expected a signed stored receipt at {at}, got {other:?}"),
    }
}

/// A mailbox host whose passport root is a key the test holds. The node key
/// signs every `stored` receipt, so it is kept next to the host.
pub(crate) struct Operator {
    pub root: Identity,
    pub host: HostIdentity,
    pub node: Arc<Identity>,
}

impl Operator {
    /// A host with no controller: the node key is the passport root.
    pub(crate) fn unowned() -> Self {
        let root = Identity::generate().unwrap();
        let node = Arc::new(Identity::from_bytes(&root.to_bytes()));
        let host = HostIdentity::unowned(substrate::derive_did_key(&root.public_key()));
        Self { root, host, node }
    }

    /// A host with a verified controller: the controller is the passport
    /// root, and the node DID is another key.
    pub(crate) fn controlled() -> Self {
        let root = Identity::generate().unwrap();
        let node = Identity::generate().unwrap();
        let state = SubstrateIdentityState {
            did: substrate::derive_did_key(&node.public_key()),
            status: SubstrateIdentityStatus::Verified,
            controller: Some(substrate::derive_did_key(&root.public_key())),
        };
        Self { root, host: HostIdentity::new(&state), node: Arc::new(node) }
    }

    /// A mailbox passport for `owner`, with the given facts.
    pub(crate) fn passport(
        &self,
        owner: &Identity,
        facts: &[(&str, u64)],
        life_secs: u64,
        now: u64,
    ) -> CapabilityToken {
        let limits: Map<String, Value> =
            facts.iter().map(|&(k, v)| (k.to_string(), Value::from(v))).collect();
        issue_passport(
            &self.root,
            &self.host.node_did,
            &MAILBOX_USE,
            &substrate::derive_did_key(&owner.public_key()),
            limits,
            life_secs,
            now,
        )
        .unwrap()
    }
}

/// The owner's child token for `member`, as JSON.
pub(crate) fn child_for(
    owner: &Identity,
    passport: &CapabilityToken,
    member: &Member,
    life_secs: u64,
    now: u64,
) -> String {
    let token = child_token(owner, passport, &member.service_id(), life_secs, now).unwrap();
    serde_json::to_string(&token).unwrap()
}

/// Writes leases without the network: the offline checks and the grant of a
/// `Registrar`, for tests of the store.
pub(crate) struct LeaseFixture {
    operator: Operator,
    owner: Identity,
    registrar: Registrar,
}

impl LeaseFixture {
    pub(crate) fn new() -> Self {
        let operator = Operator::unowned();
        let registrar = Registrar::new(
            MAILBOX_USE,
            operator.host.node_did.clone(),
            vec![operator.host.passport_root().to_string()],
            LeaseStore::open_in_memory(&MAILBOX_USE).unwrap(),
        )
        .unwrap();
        Self { operator, owner: Identity::generate().unwrap(), registrar }
    }

    pub(crate) fn leases(&self) -> LeaseStore {
        self.registrar.leases().clone()
    }

    /// A lease for `member` that lives `life_secs` from `now`.
    pub(crate) fn grant(
        &self,
        member: &Member,
        facts: &[(&str, u64)],
        life_secs: u64,
        now: u64,
    ) -> Lease {
        let passport = self.operator.passport(&self.owner, facts, life_secs, now);
        let token =
            child_token(&self.owner, &passport, &member.service_id(), life_secs, now).unwrap();
        let proof = Proof::Transport { verified_did: member.cert.temporary_did.clone() };
        let binding = SignerBinding::InstanceCertificate(member.cert.clone());
        let checked = self.registrar.check(&token, &proof, &binding, now).unwrap();
        self.registrar.grant(checked, now).unwrap()
    }
}
