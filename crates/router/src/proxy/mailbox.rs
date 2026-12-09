//! The sender side of a receiver's mailbox (ADR-0026).
//!
//! A call that may wait makes one direct attempt. If the receiver cannot be
//! reached, the call is sealed and handed to the mailbox its signed record
//! names. The outbox then stops sending direct attempts and only asks the
//! mailbox about the deposit (`poll`).

use std::time::Duration;

use serde::{Deserialize, Serialize};
use syneroym_core::{
    dht_registry::EndpointMailbox,
    mailbox::{self as wire, MAILBOX_INTERFACE, codes},
};
use syneroym_identity::DelegationCertificate;
use syneroym_mailbox_format::{
    DEPOSIT_PROOF_VERSION, DepositProof, MessageContent, OPEN_MAX_TTL_SECS, Receipt, Recipient,
    SealError, Sender, SentDeposit, StoredFacts, seal, seal_seeded,
};
use syneroym_rpc::{
    AuthLevel, Delivery, DepositTicket, ReceiverMailbox, STREAM_UNAUTHENTICATED_RPC_CODE,
};

use super::{router::record_call_outcome, *};
use crate::{handshake::now_secs, net_iroh::ResolvedPeer};

pub(in crate::proxy) mod poll;

/// One direct attempt at a receiver that has a mailbox. Short: if it fails,
/// the message waits at the mailbox instead. It covers connect, the
/// end-to-end handshake on an indirect connection, the request and the
/// answer together.
const MAILBOX_DIRECT_ATTEMPT_TIMEOUT: Duration = Duration::from_secs(5);
/// Every call to a mailbox (`deposit`, `status`). Well under the outbox
/// visibility timeout, so a slow mailbox never lets a second claim start.
const MAILBOX_CALL_TIMEOUT: Duration = Duration::from_secs(10);
/// How often a sender asks about a deposit. The receiver pulls about this
/// often, so asking more often learns nothing new.
const DEPOSIT_POLL_INTERVAL: Duration = Duration::from_secs(60);
/// Time after a deposit's time-to-live before a deposit that still reads
/// `stored` is treated as lost. The mailbox sweeps expired messages on its
/// own schedule.
const DEPOSIT_DEADLINE_GRACE_MS: i64 = 3_600_000;

/// What the sender keeps in the parked row: the mailbox and what is needed
/// to check the receipt. Never the sealed bytes.
#[derive(Debug, Serialize, Deserialize)]
pub(super) struct DepositContext {
    pub(super) mailbox: String,
    pub(super) sent: SentDeposit,
    /// The call keeps a status row and a proof for each deposit.
    #[serde(default)]
    pub(super) tracked: bool,
}

/// What a resolved receiver record says about its mailbox.
pub(super) fn receiver_mailbox_of(peer: &ResolvedPeer) -> ReceiverMailbox {
    match &peer.mailbox {
        Some(mailbox) => ReceiverMailbox::Mailbox(mailbox.service_id.clone()),
        None => ReceiverMailbox::NoMailbox,
    }
}

/// How a queued call may use the receiver's mailbox.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::proxy) struct SendMode {
    /// Seal from a seed and keep a deposit proof.
    pub keep_proof: bool,
    /// Deposit without a direct attempt when the receiver has a mailbox.
    /// Set only for the call's first deposit.
    pub deposit_first: bool,
}

/// One attempt, and what it learned.
pub(in crate::proxy) struct Attempt {
    pub outcome: Result<Delivery, ProxyError>,
    pub receiver_mailbox: ReceiverMailbox,
    pub proof: Option<DepositProof>,
}

/// A hosted service's instance: the key it signs with and the certificate
/// that ties the key to its master. The sender seals with it and the
/// receiver shows it to the mailbox.
pub(crate) struct ServiceInstance {
    pub(crate) service_id: String,
    pub(crate) key: Arc<Identity>,
    pub(crate) certificate: DelegationCertificate,
}

#[derive(Debug, thiserror::Error)]
enum DepositFailure {
    #[error("cannot seal: {0}")]
    Seal(SealError),
    #[error("cannot encode: {0}")]
    Encode(String),
    #[error("mailbox call failed: {0}")]
    Call(ProxyError),
    #[error("mailbox refused with code {0}")]
    Refused(i32),
}

/// Only an error that says "not delivered, and nothing ran" is worth a
/// deposit: the receiver could not be reached, or it refused the stream
/// before any dispatch. Anything else is an answer, and the outbox handles
/// it as before. The match names every variant, so a new `ProxyError`
/// variant is a compile error here instead of silently "not worth a
/// deposit".
fn worth_a_deposit(error: &ProxyError) -> bool {
    match error {
        ProxyError::Transport(_)
        | ProxyError::Timeout(_)
        | ProxyError::ServiceNotFound(_)
        | ProxyError::HostMismatch(_) => true,
        ProxyError::Callee { code, .. } => matches!(
            *code,
            SERVICE_NOT_FOUND_RPC_CODE | NOT_HOSTED_HERE_RPC_CODE | STREAM_UNAUTHENTICATED_RPC_CODE
        ),
        ProxyError::UnsupportedProtocol(_)
        | ProxyError::UnsupportedTarget(_)
        | ProxyError::PermissionDenied(_)
        | ProxyError::Internal(_) => false,
    }
}

/// `data.max_ttl_secs` of a `ttl_too_long` answer, when it is above zero
/// and shorter than what was asked.
fn shorter_ttl(data: Option<&Value>, asked: u64) -> Option<u64> {
    let limit = data?.get("max_ttl_secs")?.as_u64()?;
    (limit > 0 && limit < asked).then_some(limit)
}

impl ProxyRouter {
    /// The sending service of `req`, when `req` may use a mailbox at all.
    fn deposit_sender(&self, req: &ProxyRequest) -> Option<ServiceInstance> {
        req.idempotency_key.as_ref()?;
        // A call made for a person passes that person's proof on. A sealed
        // message cannot carry it, so the receiver would lose the person.
        if req.caller.proof.is_some() {
            return None;
        }
        let service_id = match &req.origin {
            CallOrigin::Guest { service_id } => service_id,
            CallOrigin::Native { service_id: Some(id) } => id,
            CallOrigin::Native { service_id: None } => return None,
        };
        self.service_instance(service_id)
    }

    /// The same key and certificate a remote call of `service_id` presents,
    /// so the seal and the transport always agree.
    pub(crate) fn service_instance(&self, service_id: &str) -> Option<ServiceInstance> {
        let identity = self.instance_identity(service_id)?;
        let certificate = identity.delegation?;
        Some(ServiceInstance { service_id: service_id.to_string(), key: identity.key, certificate })
    }

    /// Whether `mailbox_did`, when it is hosted on this node, is the native
    /// mailbox. The receiver names the mailbox in its own signed record, and
    /// the caller of a mailbox call is a context the router built, so no
    /// other kind of service may receive one.
    pub(in crate::proxy) fn is_native_mailbox(&self, mailbox_did: &str) -> bool {
        match self.registry.lookup(mailbox_did, MAILBOX_INTERFACE) {
            Some((endpoint, _)) => matches!(endpoint, SubstrateEndpoint::NativeHostChannel { .. }),
            None => true,
        }
    }

    /// The caller every mailbox call carries. A same-node mailbox reads the
    /// proof from this context, because there is no stream to sign. On a
    /// remote call the proof is unsigned, so it is never passed on: the hop
    /// presents the instance identity of the origin and signs it.
    fn instance_caller(sender: &ServiceInstance) -> CallerContext {
        let mut caller = CallerContext::verified(
            &sender.certificate.master_did,
            AuthLevel::Delegated,
            Vec::new(),
        );
        caller.proof = Some(CallerProof {
            pubkey_hex: hex::encode(sender.key.public_key().to_bytes()),
            delegation_json: sender.certificate.to_json().ok(),
            ..Default::default()
        });
        caller
    }

    pub(in crate::proxy) fn mailbox_request(
        sender: &ServiceInstance,
        mailbox: &str,
        method: &str,
        params: Value,
    ) -> ProxyRequest {
        ProxyRequest {
            target_service: mailbox.to_string(),
            interface: MAILBOX_INTERFACE.to_string(),
            method: method.to_string(),
            params,
            caller: Self::instance_caller(sender),
            origin: CallOrigin::Native { service_id: Some(sender.service_id.clone()) },
            protocol: ProxyProtocol::JsonRpcV1,
            idempotent: false,
            idempotency_key: None,
            timeout: Some(MAILBOX_CALL_TIMEOUT),
        }
    }

    /// One mailbox call made as `instance`. Refused unless the mailbox, when
    /// it is on this node, is the native one.
    pub(crate) async fn call_mailbox(
        &self,
        instance: &ServiceInstance,
        mailbox: &str,
        method: &str,
        params: Value,
    ) -> Result<Value, ProxyError> {
        if !self.is_native_mailbox(mailbox) {
            return Err(ProxyError::PermissionDenied(format!(
                "'{mailbox}' is not the native mailbox of its node"
            )));
        }
        self.dispatch_call(&Self::mailbox_request(instance, mailbox, method, params)).await
    }

    /// Delivers `req` directly, or seals it and deposits it at the
    /// receiver's mailbox when the receiver cannot be reached.
    pub(super) async fn deliver_or_deposit_inner(
        &self,
        req: &ProxyRequest,
        max_wait_secs: u64,
    ) -> Result<Delivery, ProxyError> {
        self.send(req, max_wait_secs, SendMode::default()).await.outcome
    }

    /// One delivery attempt, and what it learned about the receiver's
    /// mailbox. The one path every queued call and the conversation outbox
    /// share.
    pub(in crate::proxy) async fn send(
        &self,
        req: &ProxyRequest,
        max_wait_secs: u64,
        mode: SendMode,
    ) -> Attempt {
        // The same gates as `invoke_inner`, in the same order.
        if req.protocol != ProxyProtocol::JsonRpcV1 {
            return Attempt {
                outcome: Err(ProxyError::UnsupportedProtocol(format!("{:?}", req.protocol))),
                receiver_mailbox: ReceiverMailbox::Unknown,
                proof: None,
            };
        }
        if let Err(error) = self.check_native_capability_gate(req) {
            return Attempt {
                outcome: Err(error),
                receiver_mailbox: ReceiverMailbox::Unknown,
                proof: None,
            };
        }
        metrics::counter!("substrate.proxy.calls").increment(1);
        let started = Instant::now();
        let (outcome, receiver_mailbox, proof) =
            self.deliver_resolved(req, max_wait_secs, mode).await;
        record_call_outcome(started, &outcome);
        Attempt { outcome, receiver_mailbox, proof }
    }

    /// Finds the receiver, then delivers or deposits.
    async fn deliver_resolved(
        &self,
        req: &ProxyRequest,
        max_wait_secs: u64,
        mode: SendMode,
    ) -> (Result<Delivery, ProxyError>, ReceiverMailbox, Option<DepositProof>) {
        // A receiver on this node is never asleep, and no record was read.
        if let Some((endpoint, interface)) =
            self.registry.lookup(&req.target_service, &req.interface)
        {
            let outcome =
                self.invoke_local_guarded(req, endpoint, interface).await.map(Delivery::Direct);
            return (outcome, ReceiverMailbox::Unknown, None);
        }
        let peer = match net_iroh::resolve_peer(
            &self.registry_client,
            self.peer_records.as_deref(),
            &req.target_service,
        )
        .await
        {
            Ok(peer) => peer,
            Err(_) => {
                return (
                    Err(ProxyError::ServiceNotFound(req.target_service.clone())),
                    ReceiverMailbox::Unknown,
                    None,
                );
            }
        };
        let receiver_mailbox = receiver_mailbox_of(&peer);
        let (outcome, proof) = self.deliver_to_peer_inner(req, peer, max_wait_secs, mode).await;
        (outcome, receiver_mailbox, proof)
    }

    /// Split out so tests can pass a synthetic `ResolvedPeer`.
    #[cfg(test)]
    pub(super) async fn deliver_to_peer(
        &self,
        req: &ProxyRequest,
        peer: ResolvedPeer,
        max_wait_secs: u64,
        mode: SendMode,
    ) -> Result<Delivery, ProxyError> {
        self.deliver_to_peer_inner(req, peer, max_wait_secs, mode).await.0
    }

    async fn deliver_to_peer_inner(
        &self,
        req: &ProxyRequest,
        peer: ResolvedPeer,
        max_wait_secs: u64,
        mode: SendMode,
    ) -> (Result<Delivery, ProxyError>, Option<DepositProof>) {
        let remote = peer.addr.map(|addr| RemotePeer { addr, host_key: peer.host_key });

        // No mailbox, or a call that may not use one: today's path, with
        // its retry loop and its re-homing.
        let (Some(mailbox), Some(sender)) = (peer.mailbox.as_ref(), self.deposit_sender(req))
        else {
            let result = match remote {
                Some(remote) => {
                    self.invoke_remote_resolved(remote, req).await.map(Delivery::Direct)
                }
                None => Err(ProxyError::ServiceNotFound(req.target_service.clone())),
            };
            return (result, None);
        };

        let record_json = serde_json::to_string(&peer.record).ok();
        let ttl_secs = OPEN_MAX_TTL_SECS.min(max_wait_secs).max(1);

        // "Deposit first" skips the short direct attempt. When the deposit
        // fails, delivery matters more than evidence, so the attempt follows
        // in the same pass.
        if mode.deposit_first {
            match self
                .deposit(req, &sender, mailbox, ttl_secs, mode.keep_proof, record_json.as_deref())
                .await
            {
                Ok((ticket, proof)) => {
                    metrics::counter!("substrate.proxy.mailbox.deposited").increment(1);
                    return (Ok(Delivery::Deposited(ticket)), proof);
                }
                Err(why) => {
                    metrics::counter!("substrate.proxy.mailbox.deposit_failed").increment(1);
                    warn!(
                        target = %req.target_service,
                        error = %why,
                        "could not deposit at the receiver's mailbox; trying directly"
                    );
                    let result = match remote {
                        Some(remote) => self
                            .invoke_remote_once(&remote, req, MAILBOX_DIRECT_ATTEMPT_TIMEOUT)
                            .await
                            .map(Delivery::Direct),
                        None => Err(ProxyError::ServiceNotFound(req.target_service.clone())),
                    };
                    return (result, None);
                }
            }
        }

        let direct_error = match &remote {
            Some(remote) => {
                match self.invoke_remote_once(remote, req, MAILBOX_DIRECT_ATTEMPT_TIMEOUT).await {
                    Ok(value) => return (Ok(Delivery::Direct(value)), None),
                    Err(e) if !worth_a_deposit(&e) => return (Err(e), None),
                    Err(e) => e,
                }
            }
            None => ProxyError::ServiceNotFound(req.target_service.clone()),
        };

        match self
            .deposit(req, &sender, mailbox, ttl_secs, mode.keep_proof, record_json.as_deref())
            .await
        {
            Ok((ticket, proof)) => {
                metrics::counter!("substrate.proxy.mailbox.deposited").increment(1);
                (Ok(Delivery::Deposited(ticket)), proof)
            }
            Err(why) => {
                metrics::counter!("substrate.proxy.mailbox.deposit_failed").increment(1);
                warn!(
                    target = %req.target_service,
                    error = %why,
                    "could not deposit at the receiver's mailbox; will try directly again"
                );
                (Err(direct_error), None)
            }
        }
    }

    /// Seals `req` for its receiver and hands it to the receiver's mailbox.
    /// Each call seals again, with a new deposit id and send time. With
    /// `keep_proof` the seal comes from a seed, and a verified `stored`
    /// receipt becomes a deposit proof.
    async fn deposit(
        &self,
        req: &ProxyRequest,
        sender: &ServiceInstance,
        mailbox: &EndpointMailbox,
        mut ttl_secs: u64,
        keep_proof: bool,
        record_json: Option<&str>,
    ) -> Result<(DepositTicket, Option<DepositProof>), DepositFailure> {
        let content = MessageContent {
            interface: req.interface.clone(),
            method: req.method.clone(),
            params: req.params.clone(),
            idempotency_key: req.idempotency_key.clone().unwrap_or_default(),
        };
        let recipient = Recipient { service_id: &req.target_service, mailbox_key: &mailbox.key };
        let seal_as = Sender { instance: &sender.key, certificate: &sender.certificate };
        // At most two tries: the second only for a mailbox that allows a
        // shorter time-to-live than asked.
        for _ in 0..2 {
            let (sealed, kept) = if keep_proof {
                let seeded = seal_seeded(&content, recipient, seal_as, ttl_secs, now_secs())
                    .map_err(DepositFailure::Seal)?;
                let kept = Some((seeded.seal_seed, seeded.plaintext));
                (seeded.sealed, kept)
            } else {
                (
                    seal(&content, recipient, seal_as, ttl_secs, now_secs())
                        .map_err(DepositFailure::Seal)?,
                    None,
                )
            };
            let params = serde_json::to_value(&sealed.deposit)
                .map_err(|e| DepositFailure::Encode(e.to_string()))?;
            match self.call_mailbox(sender, &mailbox.service_id, wire::METHOD_DEPOSIT, params).await
            {
                // Any answer means the mailbox took it; `status` tells the
                // rest. Only a signed `stored` receipt earns a proof.
                Ok(answer) => {
                    let proof = kept.and_then(|(seal_seed, plaintext)| {
                        let record = record_json?;
                        let receipt: Receipt = match serde_json::from_value(answer) {
                            Ok(receipt) => receipt,
                            Err(_) => {
                                metrics::counter!("substrate.proxy.mailbox.stored_unverified")
                                    .increment(1);
                                return None;
                            }
                        };
                        let facts = StoredFacts::for_deposit(
                            &mailbox.service_id,
                            &sealed.sent.sender_master_did,
                            &sealed.deposit,
                        );
                        if receipt.verify_stored(&facts).is_err() {
                            metrics::counter!("substrate.proxy.mailbox.stored_unverified")
                                .increment(1);
                            return None;
                        }
                        Some(DepositProof {
                            proof_version: DEPOSIT_PROOF_VERSION,
                            receiver_record: record.to_string(),
                            destination: sealed.deposit.destination.clone(),
                            sender: sealed.sent.sender_master_did.clone(),
                            deposit_id: sealed.deposit.deposit_id,
                            ttl_secs: sealed.deposit.ttl_secs,
                            seal_seed,
                            plaintext,
                            stored_receipt: receipt,
                            final_receipt: None,
                        })
                    });
                    return Ok((
                        Self::ticket(&mailbox.service_id, sealed.sent, ttl_secs, keep_proof)?,
                        proof,
                    ));
                }
                Err(ProxyError::Callee { code, data, .. }) if code == codes::TTL_TOO_LONG => {
                    ttl_secs = shorter_ttl(data.as_ref(), ttl_secs)
                        .ok_or(DepositFailure::Refused(code))?;
                }
                Err(e) => return Err(DepositFailure::Call(e)),
            }
        }
        Err(DepositFailure::Refused(codes::TTL_TOO_LONG))
    }

    fn ticket(
        mailbox: &str,
        sent: SentDeposit,
        ttl_secs: u64,
        tracked: bool,
    ) -> Result<DepositTicket, DepositFailure> {
        let ends_at_secs =
            i64::try_from(sent.sent_at_secs.saturating_add(ttl_secs)).unwrap_or(i64::MAX);
        let deadline_at_ms =
            ends_at_secs.saturating_mul(1000).saturating_add(DEPOSIT_DEADLINE_GRACE_MS);
        let context =
            serde_json::to_vec(&DepositContext { mailbox: mailbox.to_string(), sent, tracked })
                .map_err(|e| DepositFailure::Encode(e.to_string()))?;
        Ok(DepositTicket { context, poll_interval: DEPOSIT_POLL_INTERVAL, deadline_at_ms })
    }
}
