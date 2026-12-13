use std::future::Future;

use syneroym_rpc::ReceiverMailbox;

use super::*;

/// The probe delivered a tracked call directly, so its status ends
/// `delivered` at once with whatever mailbox fact the probe resolved. A
/// failure to write the row does not change the answer: the call was
/// delivered.
async fn record_probe_delivery(outbox: &ProxyOutbox, call: &QueuedCall, mailbox: &ReceiverMailbox) {
    if !call.tracked {
        return;
    }
    if let Err(error) = outbox.record_direct(call, mailbox).await {
        warn!(error = %error, "could not record a tracked call the probe delivered");
    }
}

impl ProxyRouter {
    /// Writes a dead letter for a failed call that carried a fence.
    ///
    /// An **unkeyed** call writes nothing, and that is the rule rather
    /// than an omission: its caller is alive and holding the error, so
    /// this is not silent loss, and there would be nothing safe to replay
    /// -- a replayable dead letter for a call with no fence *is* a second
    /// delivery of an unfenced call.
    ///
    /// The recorded target is the DID this attempt actually resolved to,
    /// not the dependency name: this row describes one specific attempt an
    /// operator may choose to repeat, and the resolution already happened
    /// before the request existed.
    pub(super) async fn record_failed_call(&self, req: &ProxyRequest, error: &ProxyError) {
        let (Some(outbox), Some(key)) = (&self.outbox, req.idempotency_key.as_deref()) else {
            return;
        };
        let CallOrigin::Guest { service_id } = &req.origin else { return };

        // Only a failure the *target* produced earns a row. The fence's
        // own answers are not delivery failures at all:
        //
        // - "already running here" means the call is succeeding on another task right
        //   now, so a dead letter for it would be indistinguishable from a genuine
        //   exhausted delivery and would never be cleared when the real call finished;
        // - "already ran, result too large to retain" is a delivery;
        // - a fail-closed refusal (no store, anonymous caller, node-level target) means
        //   nothing was attempted, so there is nothing to replay -- and replaying would
        //   hit the same refusal.
        if !target_produced(error) {
            return;
        }

        // A queued item that failed is dead-lettered by the worker, which
        // owns its own retry history; this path is only for the caller
        // that is still holding the error.
        let call = QueuedCall {
            app_instance_id: None,
            caller_service_id: service_id.clone(),
            target: QueuedTarget::Service(req.target_service.clone()),
            routing_key: None,
            interface: req.interface.clone(),
            method: req.method.clone(),
            params: req.params.clone(),
            idempotency_key: key.to_string(),
            protocol: None,
            timeout_ms: req.timeout.map(|t| t.as_millis() as u64),
            tracked: false,
            deposit_first: false,
            retry_until_ms: None,
        };
        if let Err(e) = outbox.record_dead_letter(&call, &error.to_string()).await {
            warn!(error = %e, "could not record a dead letter for a failed keyed call");
        }
    }

    /// Delivers one queued item: re-resolve, then invoke. Split out so the
    /// worker and the immediate try-then-queue attempt cannot drift apart.
    /// Returns `Err` only when there is nothing to deliver *to* -- the
    /// stored dependency name no longer resolves to any member.
    ///
    /// Kept separate from the delivery itself because the two failures are
    /// not the same kind. "This name is bound to nobody" is settled: no
    /// number of retries invents a member, so it is terminal. "I could not
    /// reach the member it is bound to" is not settled at all, and is
    /// handled by the ordinary retry classification.
    ///
    /// is every call on the hot path today, and it is what keeps the
    /// fence off the existing call budget.
    pub(super) async fn invoke_local_guarded(
        &self,
        req: &ProxyRequest,
        endpoint: SubstrateEndpoint,
        canonical_iface: String,
    ) -> Result<Value, ProxyError> {
        let Some(guard) = &self.dedup_guard else {
            if req.idempotency_key.is_some() {
                return Err(ProxyError::Internal(
                    "this node keeps no per-service storage, so it cannot honour an idempotency \
                     key"
                    .to_string(),
                ));
            }
            return self.invoke_local(req, endpoint, canonical_iface).await;
        };
        // Keyed on the *resolved* endpoint's service id, not the id the
        // caller addressed. The wire entry point keys on the resolved one
        // too, and for a native channel registered under a different id
        // than it is addressed by the two disagree -- which would make
        // "one guard, both entry points" one guard reading two different
        // keys.
        let store_owner = match &endpoint {
            SubstrateEndpoint::NativeHostChannel { service_id }
            | SubstrateEndpoint::WasmChannel { service_id } => service_id.clone(),
            _ => req.target_service.clone(),
        };
        match guard
            .begin(
                &store_owner,
                &req.interface,
                Some(&req.caller.caller_did),
                req.idempotency_key.as_deref(),
            )
            .await
        {
            GuardOutcome::Refuse(e) => Err(e),
            GuardOutcome::Answer(outcome) => call_dedup::replay_as_result(outcome),
            GuardOutcome::Execute(claim) => {
                let outcome = self.invoke_local(req, endpoint, canonical_iface).await;
                if let Some(claim) = claim {
                    claim.settle(&outcome).await;
                }
                outcome
            }
        }
    }

    /// `data-layer`, `vault`, `app-config`, `blob-store`, `messaging`,
    /// `http-native` -- the reserved names every deployed service
    /// auto-registers (`syneroym_core::local_registry::
    /// NATIVE_CAPABILITY_INTERFACES`).
    ///
    /// TODO(FDAE): this is an interim, coarse, fail-closed gate -- "a
    /// guest may only reach its **own** service's native capabilities
    /// through the proxy." A full FDAE policy replaces it with real
    /// per-caller/per-row policy evaluated against `caller.session` at the
    /// data-owning node, at which point a guest-originated cross-service
    /// `data-layer` read becomes expressible (and filtered), not refused
    /// outright. Do not widen this gate before that policy exists.
    ///
    /// Applies to `CallOrigin::Guest` only. A substrate-internal
    /// (`CallOrigin::Native`) call to another service's `data-layer` is
    /// exactly what the relationship-proof fetch is, so gating
    /// it here would foreclose the scenario the proxy is explicitly
    /// supposed to co-design for. Native-origin calls are authorized at the
    /// **data-owning node** -- the destination re-verifies the caller's
    /// proof carried in `on_behalf` and, once the FDAE policy lands, runs it
    /// inside the callee's own `data-layer` dispatch.
    pub(super) fn check_native_capability_gate(
        &self,
        req: &ProxyRequest,
    ) -> Result<(), ProxyError> {
        let CallOrigin::Guest { service_id } = &req.origin else { return Ok(()) };

        // An empty interface is a convenience for a caller that
        // cannot know a remote service's interface names -- a gateway or
        // coordinator resolving an external hostname. A WASM guest is
        // never in that position: it always names the interface it wants.
        // Refused here, before `registry.lookup` gets a chance to resolve
        // it to "the one app-declared interface" of whatever
        // `target_service` names -- `matches_interface`
        // below can never match `""` against a real interface name, so
        // nothing past this point would otherwise have stopped it.
        if req.interface.is_empty() {
            return Err(ProxyError::PermissionDenied(format!(
                "component '{service_id}' must name an interface; the proxy does not resolve an \
                 empty interface for a guest call"
            )));
        }

        // `req.interface` may be the literal name or `EndpointRegistry`'s
        // short-hash of it (`local_registry::short_hash` is an unsalted
        // SHA-256 prefix -- guest-computable, and `lookup` canonicalizes it
        // right back to the literal name for dispatch). Matching only the
        // literal string here let a guest bypass this gate entirely by
        // passing the hash instead of the name.
        let matches_interface =
            |name: &&str| *name == req.interface || util::short_hash(name) == req.interface;

        // `orchestrator`/`security` are node-level, not service-scoped, so
        // the same-service exemption below (which only makes sense for an
        // interface a service can itself hold) does not apply -- denied
        // outright, for any target. Since ADR-0020 §1, a guest whose own
        // service holds an installed instance certificate presents a
        // *verified* identity on outbound calls (see `invoke_remote_at`);
        // without this, that verified identity would reach these two
        // node-owned interfaces exactly like a legitimate native caller --
        // a WASM guest was never able to present a verified identity to a
        // native interface at all before that certificate mechanism
        // existed. Both interfaces are gated now
        // (`orchestrator` since the deploy-grant admission gate, `security` on
        // `substrate/admin`, `control_plane::service`), but this
        // outright denial stays: a deployed service's own instance identity
        // should never reach node-owner-only interfaces at all, gated or
        // not.
        if NODE_NATIVE_INTERFACES.iter().any(matches_interface) {
            return Err(ProxyError::PermissionDenied(format!(
                "component '{service_id}' may not reach node-level interface '{}' through the \
                 proxy",
                req.interface
            )));
        }

        let is_native_capability = NATIVE_CAPABILITY_INTERFACES.iter().any(matches_interface);
        if !is_native_capability {
            return Ok(());
        }

        // Compare the guest's **raw** component_id against the target. NOT
        // `caller.caller_did`: `CallerContext::service_system` sets that to
        // `"system:<service_id>"`, which can never equal a plain service
        // id -- using it would reject a component's calls to its own
        // service too.
        if service_id == &req.target_service {
            return Ok(());
        }

        Err(ProxyError::PermissionDenied(format!(
            "component '{service_id}' may not reach native capability '{}' on service '{}' \
             through the proxy (cross-service native-capability policy is FDAE/M04B)",
            req.interface, req.target_service
        )))
    }

    /// Local-node dispatch: the endpoint registry is authoritative for
    /// services hosted on this node -- also the `<5ms p99` same-node path
    /// (in-process dispatch, no wire round trip).
    pub(super) async fn invoke_local(
        &self,
        req: &ProxyRequest,
        endpoint: SubstrateEndpoint,
        canonical_iface: String,
    ) -> Result<Value, ProxyError> {
        let call_timeout = req.timeout.unwrap_or(DEFAULT_PROXY_CALL_TIMEOUT);
        match endpoint {
            SubstrateEndpoint::NativeHostChannel { service_id } => {
                let table = self.native_dispatch.upgrade().ok_or_else(|| {
                    ProxyError::Internal("native dispatch registry gone".to_string())
                })?;
                let svc = table
                    .get(&service_id)
                    .as_deref()
                    .cloned()
                    .ok_or_else(|| ProxyError::ServiceNotFound(service_id.clone()))?;
                let invocation = NativeInvocation {
                    interface: canonical_iface,
                    method: req.method.clone(),
                    params: req.params.clone(),
                    caller: req.caller.clone(),
                };
                time::timeout(call_timeout, svc.dispatch(invocation))
                    .await
                    .map_err(|_| ProxyError::Timeout(call_timeout))?
                    .map(|r| r.payload)
                    .map_err(|e: RpcError| ProxyError::Callee {
                        code: e.code(),
                        message: e.to_string(),
                        data: e.data(),
                    })
            }
            // Identity threading through a proxied WASM call is "the callee
            // acts as itself": `caller: None` below always synthesizes
            // `service_system` (see `execute_wasm_json`'s own doc comment).
            // This is a *different* question from the two guest-originated-
            // read ingresses that thread a router-verified caller's own
            // identity into its own guest's reads (direct or via
            // self-proxy) -- this is one guest delegating to a *different*
            // service's guest-exported interface through the proxy, which
            // would need real caller-delegation (UCAN, not yet built) to
            // forward safely. Not an oversight.
            //
            // Known limitation, same boundary: any error from
            // `execute_wasm_json` -- including a callee's own typed
            // `result::err` -- collapses to `Callee{ code: -32603 }` below.
            // The structured `E` doesn't survive the WIT<->JSON boundary
            // here, so a caller can't distinguish a business rejection from
            // a host crash. Acceptable for now; a component-to-component
            // error channel that can carry typed errors is a follow-up.
            SubstrateEndpoint::WasmChannel { service_id } => {
                let engine = self.app_sandbox_engine.upgrade().ok_or_else(|| {
                    ProxyError::Internal("sandbox engine unavailable".to_string())
                })?;
                let request = JsonRpcRequest {
                    jsonrpc: "2.0".to_string(),
                    method: req.method.clone(),
                    params: req.params.clone(),
                    id: Some(Value::from(1)),
                    idempotency_key: req.idempotency_key.clone(),
                };
                time::timeout(
                    call_timeout,
                    engine.execute_wasm_json(&service_id, &canonical_iface, &request, None),
                )
                .await
                .map_err(|_| ProxyError::Timeout(call_timeout))?
                .map_err(|e| ProxyError::Callee {
                    code: -32603,
                    message: e.to_string(),
                    data: None,
                })
            }
            other @ (SubstrateEndpoint::TcpHostPort { .. }
            | SubstrateEndpoint::PodmanSocket { .. }) => {
                Err(ProxyError::UnsupportedTarget(format!("{other:?}")))
            }
        }
    }

    /// Resolves `req.target_service`'s Iroh address via the community
    /// registry / DHT and dispatches the call over [`RemoteHop`].
    #[cfg(test)]
    pub(super) async fn invoke_remote(&self, req: &ProxyRequest) -> Result<Value, ProxyError> {
        self.invoke_remote_with_mailbox(req).await.0
    }

    async fn invoke_remote_with_mailbox(
        &self,
        req: &ProxyRequest,
    ) -> (Result<Value, ProxyError>, ReceiverMailbox) {
        self.invoke_rehoming_with_mailbox(req, || {
            self.resolve_peer_target_with_mailbox(&req.target_service)
        })
        .await
    }

    pub(super) async fn resolve_peer_target(&self, target: &str) -> Result<RemotePeer, ProxyError> {
        self.resolve_peer_target_with_mailbox(target).await.map(|(peer, _)| peer)
    }

    async fn resolve_peer_target_with_mailbox(
        &self,
        target: &str,
    ) -> Result<(RemotePeer, ReceiverMailbox), ProxyError> {
        let peer =
            net_iroh::resolve_peer(&self.registry_client, self.peer_records.as_deref(), target)
                .await
                .map_err(|_| ProxyError::ServiceNotFound(target.to_string()))?;
        let mailbox = super::mailbox::receiver_mailbox_of(&peer);
        // A peer with a mailbox but no address cannot be called directly.
        let addr = peer.addr.ok_or_else(|| ProxyError::ServiceNotFound(target.to_string()))?;
        Ok((RemotePeer { addr, host_key: peer.host_key }, mailbox))
    }

    /// Calls the resolved address; on `not_hosted_here` or `host_mismatch`,
    /// resolves again and calls once more. The refusal comes before any
    /// dispatch, so this is safe for every call, idempotent or not.
    pub(super) async fn invoke_rehoming<F, Fut>(
        &self,
        req: &ProxyRequest,
        mut resolve: F,
    ) -> Result<Value, ProxyError>
    where
        F: FnMut() -> Fut,
        Fut: Future<Output = Result<RemotePeer, ProxyError>>,
    {
        self.invoke_rehoming_with_mailbox(req, || {
            let fut = resolve();
            async move { fut.await.map(|p| (p, ReceiverMailbox::Unknown)) }
        })
        .await
        .0
    }

    async fn invoke_rehoming_with_mailbox<F, Fut>(
        &self,
        req: &ProxyRequest,
        mut resolve: F,
    ) -> (Result<Value, ProxyError>, ReceiverMailbox)
    where
        F: FnMut() -> Fut,
        Fut: Future<Output = Result<(RemotePeer, ReceiverMailbox), ProxyError>>,
    {
        let (first, mailbox) = match resolve().await {
            Ok(pair) => pair,
            Err(e) => return (Err(e), ReceiverMailbox::Unknown),
        };
        match self.invoke_remote_at(&first, req).await {
            Err(e) if is_not_hosted_here(&e) || is_host_mismatch(&e) => {
                let (fresh, fresh_mailbox) = match resolve().await {
                    Ok(pair) => pair,
                    Err(e) => return (Err(e), ReceiverMailbox::Unknown),
                };
                let same = fresh.addr.id == first.addr.id && fresh.host_key == first.host_key;
                if same {
                    // A node that is not the host is not "missing": keep the error.
                    let err = if is_not_hosted_here(&e) {
                        ProxyError::ServiceNotFound(req.target_service.clone())
                    } else {
                        e
                    };
                    return (Err(err), fresh_mailbox);
                }
                let res = self.invoke_remote_at(&fresh, req).await.map_err(|e| {
                    if is_not_hosted_here(&e) {
                        ProxyError::ServiceNotFound(req.target_service.clone())
                    } else {
                        e
                    }
                });
                (res, fresh_mailbox)
            }
            other => (other, mailbox),
        }
    }

    /// Who this node presents on an outbound call (ADR-0016 Amendment 2).
    /// A node never presents another party's proof as its own identity. A
    /// native call made for a caller passes that caller's proof on in
    /// `on_behalf`; a guest call never does, because the guest chooses the
    /// call and must not travel under the caller's authority.
    ///
    /// What a guest *may* present is its own service's certified instance
    /// key (ADR-0020 §1): that grants no privilege the guest didn't
    /// already have as itself, since the guest still chooses the call --
    /// only the identity it travels under changes, from anonymous to the
    /// member master this substrate derived and was certified for. `None`
    /// for either the certificate or the recorded owner falls back to
    /// presenting nothing.
    pub(super) fn outbound_identity(&self, req: &ProxyRequest) -> Option<OutboundIdentity> {
        match &req.origin {
            CallOrigin::Native { service_id } => {
                let mut id = service_id
                    .as_deref()
                    .and_then(|sid| self.instance_identity(sid))
                    .unwrap_or_else(|| OutboundIdentity::key_only(self.node_identity.clone()));
                id.on_behalf = req.caller.proof.as_ref().and_then(CallerProof::to_pass_on);
                Some(id)
            }
            CallOrigin::Guest { service_id } => self.instance_identity(service_id),
        }
    }

    /// The certified instance identity of `service_id`: its derived key and
    /// unexpired certificate. `None` without both a certificate and an owner.
    /// An expired certificate is worse than none: the destination
    /// hard-rejects any connection whose delegation fails to verify
    /// (`route_handler/io.rs`), where a `None` pubkey instead falls back to
    /// anonymous.
    pub(super) fn instance_identity(&self, service_id: &str) -> Option<OutboundIdentity> {
        let cert = self.registry.instance_cert(service_id).filter(|c| !c.is_expired())?;
        let owner = self.registry.owner_of(service_id)?;
        let key = self.node_identity.derive_service_identity(&owner, service_id);
        Some(OutboundIdentity { key: Arc::new(key), delegation: Some(cert), on_behalf: None })
    }

    /// The JSON-RPC request every remote call sends.
    fn outbound_request(req: &ProxyRequest) -> JsonRpcRequest {
        JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            method: req.method.clone(),
            params: req.params.clone(),
            id: Some(Value::from(1)),
            idempotency_key: req.idempotency_key.clone(),
        }
    }

    /// Exactly one call to `peer`: no retry and no re-homing, bounded by
    /// `timeout`. It presents the same identity as any remote call, and the
    /// hop signs it when it writes the preamble.
    pub(super) async fn invoke_remote_once(
        &self,
        peer: &RemotePeer,
        req: &ProxyRequest,
        timeout: Duration,
    ) -> Result<Value, ProxyError> {
        let route = RoutePreamble::binary_json_rpc(&req.target_service, &req.interface);
        let identity = self.outbound_identity(req);
        self.hop.call(peer, &route, identity.as_ref(), &Self::outbound_request(req), timeout).await
    }

    /// `invoke_remote` for a peer the caller has already resolved: the same
    /// retry loop and re-homing, without a second lookup first.
    pub(super) async fn invoke_remote_resolved(
        &self,
        first: RemotePeer,
        req: &ProxyRequest,
    ) -> Result<Value, ProxyError> {
        let mut first = Some(first);
        self.invoke_rehoming(req, || {
            let ready = first.take();
            async move {
                match ready {
                    Some(peer) => Ok(peer),
                    None => self.resolve_peer_target(&req.target_service).await,
                }
            }
        })
        .await
    }

    /// The retry loop and preamble construction, split out from
    /// [`Self::invoke_remote`] so unit tests can drive it against a
    /// pre-resolved (synthetic) address without a live registry/DHT.
    pub(super) async fn invoke_remote_at(
        &self,
        peer: &RemotePeer,
        req: &ProxyRequest,
    ) -> Result<Value, ProxyError> {
        let route = RoutePreamble::binary_json_rpc(&req.target_service, &req.interface);
        let identity = self.outbound_identity(req);
        let json_rpc_request = Self::outbound_request(req);
        let call_timeout = req.timeout.unwrap_or(DEFAULT_PROXY_CALL_TIMEOUT);

        // Retry loop. Only *transport* failures are retried; a
        // callee-returned error is a definitive answer and is never
        // retried. Retry-eligible means the caller declared the call
        // idempotent, or supplied an idempotency key -- a key is a
        // strictly stronger fence than the caller's own assertion, since
        // the receiver enforces it.
        //
        // Exhausting the budget always fails the caller directly. It
        // additionally writes a dead letter *only* when the call carried a
        // key (`record_failed_call`): a dead letter exists to be replayed,
        // and replaying a call with no fence would be a second delivery of
        // something nothing can deduplicate.
        let retry_eligible = req.idempotent || req.idempotency_key.is_some();
        let attempts: u8 = if retry_eligible { self.retry_policy.max_attempts.max(1) } else { 1 };
        let mut backoff = self.retry_policy.initial_backoff_ms;
        let mut attempt: u8 = 1;
        loop {
            match self
                .hop
                .call(peer, &route, identity.as_ref(), &json_rpc_request, call_timeout)
                .await
            {
                Ok(v) => return Ok(v),
                Err(e)
                    if attempt >= attempts
                        || !matches!(e, ProxyError::Transport(_) | ProxyError::Timeout(_)) =>
                {
                    return Err(e);
                }
                Err(e) => {
                    warn!(attempt, max = attempts, error = %e, "proxy call failed; retrying");
                    metrics::counter!("substrate.proxy.retries").increment(1);
                    time::sleep(Duration::from_millis(retry::calculate_jittered_backoff(backoff)))
                        .await;
                    backoff = ((backoff as f64 * self.retry_policy.backoff_multiplier) as u64)
                        .min(self.retry_policy.max_backoff_ms);
                    attempt += 1;
                }
            }
        }
    }

    /// The dispatch itself, with no dead-letter side effect.
    ///
    /// Split from the trait method so the two callers that own their own
    /// failure record -- the outbox worker, which dead-letters through the
    /// queue's retry history, and `enqueue`'s immediate attempt, which
    /// either queues the item or hands the error back -- cannot also
    /// produce a second row through `record_failed_call`.
    pub(super) async fn invoke_inner(&self, req: &ProxyRequest) -> Result<Value, ProxyError> {
        self.invoke_inner_with_mailbox(req).await.0
    }

    async fn invoke_inner_with_mailbox(
        &self,
        req: &ProxyRequest,
    ) -> (Result<Value, ProxyError>, ReceiverMailbox) {
        // Protocol gate: the minimal `[LFC-VER]` behavior kept from the
        // deferred protocol-negotiation slice (A.7). `ProxyProtocol` has
        // exactly one variant today, so this is a no-op in practice; it
        // stays as the seam a future wRPC variant plugs into.
        if req.protocol != ProxyProtocol::JsonRpcV1 {
            return (
                Err(ProxyError::UnsupportedProtocol(format!("{:?}", req.protocol))),
                ReceiverMailbox::Unknown,
            );
        }

        // Capability gate: a WASM guest must not reach another service's
        // native capabilities through the proxy.
        if let Err(e) = self.check_native_capability_gate(req) {
            return (Err(e), ReceiverMailbox::Unknown);
        }

        metrics::counter!("substrate.proxy.calls").increment(1);
        let started = Instant::now();
        let (outcome, mailbox) = self.dispatch_call_with_mailbox(req).await;
        record_call_outcome(started, &outcome);
        (outcome, mailbox)
    }

    /// The dispatch of one call, with no gate and no metrics: local first,
    /// since the endpoint registry is authoritative for services hosted on
    /// this node (this is also the <5ms same-node path), else remote.
    pub(super) async fn dispatch_call(&self, req: &ProxyRequest) -> Result<Value, ProxyError> {
        self.dispatch_call_with_mailbox(req).await.0
    }

    async fn dispatch_call_with_mailbox(
        &self,
        req: &ProxyRequest,
    ) -> (Result<Value, ProxyError>, ReceiverMailbox) {
        match self.registry.lookup(&req.target_service, &req.interface) {
            Some((endpoint, canonical_iface)) => (
                self.invoke_local_guarded(req, endpoint, canonical_iface).await,
                ReceiverMailbox::Unknown,
            ),
            None => self.invoke_remote_with_mailbox(req).await,
        }
    }

    /// "Deposit first" skips the probe when the receiver is remote: the
    /// probe would deliver directly and leave no third-party time. A
    /// same-node receiver is always reachable and never deposits, so it
    /// keeps the probe and is delivered at once.
    pub(super) fn skip_probe(&self, call: &QueuedCall, target: &str) -> bool {
        call.tracked
            && call.deposit_first
            && self.registry.lookup(target, &call.interface).is_none()
    }

    /// Try-then-queue. A reachable target costs one call and zero queue
    /// writes; only a retryable failure puts the item on disk.
    ///
    /// The three refusals all happen before anything is written, and all
    /// for the same reason: each names a condition every later delivery
    /// attempt would hit too, so failing now is the same answer given
    /// hours sooner, to a caller that is still alive to read it.
    pub(super) async fn enqueue_call(&self, call: QueuedCall) -> Result<(), ProxyError> {
        let Some(outbox) = &self.outbox else {
            return Err(ProxyError::Internal(
                "this node keeps no per-service storage, so it has no durable outbox".to_string(),
            ));
        };

        // A node-level interface keeps no record to fence a key with, so
        // it could never honour the guarantee a queued call depends on.
        if local_registry::is_node_level_interface(&call.interface) {
            return Err(ProxyError::PermissionDenied(format!(
                "node-level interface '{}' cannot be reached through the durable outbox: it keeps \
                 no record to deduplicate a redelivery against",
                call.interface
            )));
        }

        // Without an unexpired instance certificate every delivery attempt
        // would present as anonymous, and the receiver refuses a keyed
        // call it cannot scope to a caller. Queuing it would mean ten
        // hours of retries ending in a dead letter, to say the same "no".
        let certified = self
            .registry
            .instance_cert(&call.caller_service_id)
            .is_some_and(|cert| !cert.is_expired());
        if !certified {
            return Err(ProxyError::PermissionDenied(format!(
                "service '{}' holds no unexpired instance certificate, so a queued call from it \
                 would be refused as anonymous at every delivery attempt",
                call.caller_service_id
            )));
        }

        let target = outbox.resolve_target(&call)?;

        // The one caller identity that cannot be rebuilt at delivery is a
        // guest's own forwarded caller, which is exactly what a self-call
        // uses. It is also local and by definition running, so durability
        // buys it nothing.
        if target == call.caller_service_id {
            return Err(ProxyError::UnsupportedTarget(format!(
                "service '{}' cannot enqueue a call to itself: it is local and already running, \
                 so there is nothing for a durable queue to survive",
                call.caller_service_id
            )));
        }

        if self.skip_probe(&call, &target) {
            return outbox.store(&call).await;
        }

        // The immediate attempt is a *probe*, not a delivery, so it runs
        // under its own tight bound rather than the call's full budget.
        //
        // Without this the guest waits out a doomed connect and every
        // retry underneath it -- comfortably past the sandbox's own
        // `dispatch_epoch_timeout_secs` (5s), which interrupts the guest
        // mid-call and turns a successful "accepted for delivery" into a
        // trap. That is the opposite of what a fire-and-forget verb owes
        // its caller, and the outbox already *is* the retry mechanism, so
        // there is nothing to gain by waiting longer here.
        let probe = time::timeout(
            ENQUEUE_PROBE_BUDGET,
            self.invoke_inner_with_mailbox(&self.request_from(&call, target)),
        )
        .await;
        match probe {
            Ok((Ok(_), mailbox)) => {
                record_probe_delivery(outbox, &call, &mailbox).await;
                Ok(())
            }
            // The probe ran out of its own budget: nothing is known about
            // the target, which is exactly the retryable case.
            Err(_) => {
                warn!("proxy enqueue probe timed out; queueing");
                outbox.store(&call).await
            }
            // Matched on the enum rather than compared against one
            // variant, so a future third disposition is a compile error
            // here instead of silently falling through to "terminal" --
            // which is exactly how `Delivered` slipped past this arm when
            // it was added for the worker.
            Ok((Err(e), mailbox)) => match proxy_outbox::disposition_of(&e) {
                // The receiver already ran this call and could not hand
                // its result back. Reporting that to the guest as a
                // failure would be the same confusion the queued path was
                // fixed for, one layer up: the call succeeded.
                Disposition::Delivered => {
                    record_probe_delivery(outbox, &call, &mailbox).await;
                    Ok(())
                }
                Disposition::Retry => {
                    warn!(error = %e, "proxy enqueue could not deliver now; queueing");
                    outbox.store(&call).await
                }
                // Terminal on the very first attempt: the caller is still
                // here to be told, which is a better answer than a dead
                // letter it cannot read.
                Disposition::Terminal => Err(e),
            },
        }
    }
}

#[async_trait::async_trait]
impl ServiceProxy for ProxyRouter {
    /// Dispatches a call, and -- when it fails and carried a fence --
    /// records it for an operator. See [`Self::record_failed_call`] for
    /// why an unkeyed failure writes nothing.
    async fn invoke(&self, req: ProxyRequest) -> Result<Value, ProxyError> {
        let outcome = self.invoke_inner(&req).await;
        if let Err(error) = &outcome {
            self.record_failed_call(&req, error).await;
        }
        outcome
    }

    async fn enqueue(&self, call: QueuedCall) -> Result<(), ProxyError> {
        ProxyRouter::enqueue_call(self, call).await
    }

    async fn deliver_or_deposit(
        &self,
        request: ProxyRequest,
        max_wait_secs: u64,
    ) -> Result<Delivery, ProxyError> {
        self.deliver_or_deposit_inner(&request, max_wait_secs).await
    }

    async fn poll_deposits(
        &self,
        sender_service_id: &str,
        contexts: Vec<Vec<u8>>,
    ) -> Vec<DepositStatus> {
        self.poll_deposits_inner(sender_service_id, &contexts).await
    }

    async fn queued_status(
        &self,
        service_id: &str,
        idempotency_key: &str,
    ) -> Result<Option<QueuedStatus>, ProxyError> {
        let Some(outbox) = &self.outbox else {
            return Err(ProxyError::Internal(
                "this node keeps no per-service storage, so it has no durable outbox".to_string(),
            ));
        };
        outbox.queued_status(service_id, idempotency_key).await
    }

    async fn saga_begin(&self, req: SagaBegin) -> Result<String, ProxyError> {
        ProxyRouter::saga_begin_impl(self, req).await
    }

    async fn saga_step(&self, req: SagaStepRequest) -> Result<Value, ProxyError> {
        ProxyRouter::saga_step_impl(self, req).await
    }

    async fn saga_commit(&self, service_id: &str, saga_id: &str) -> Result<(), ProxyError> {
        ProxyRouter::saga_commit_impl(self, service_id, saga_id).await
    }

    async fn saga_compensate(&self, service_id: &str, saga_id: &str) -> Result<(), ProxyError> {
        ProxyRouter::saga_compensate_impl(self, service_id, saga_id).await
    }

    async fn saga_status(&self, service_id: &str, saga_id: &str) -> Result<SagaInfo, ProxyError> {
        ProxyRouter::saga_status_impl(self, service_id, saga_id).await
    }
}

/// The duration and error metrics every delivery records, whichever way it
/// is made.
pub(super) fn record_call_outcome<T>(started: Instant, outcome: &Result<T, ProxyError>) {
    metrics::histogram!("substrate.proxy.duration_ms")
        .record(started.elapsed().as_secs_f64() * 1000.0);
    if outcome.is_err() {
        metrics::counter!("substrate.proxy.errors").increment(1);
    }
}

fn is_not_hosted_here(e: &ProxyError) -> bool {
    matches!(e, ProxyError::Callee { code, .. } if *code == NOT_HOSTED_HERE_RPC_CODE)
}

fn is_host_mismatch(e: &ProxyError) -> bool {
    matches!(e, ProxyError::HostMismatch(_))
}
