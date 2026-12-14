//! Local endpoint stream dispatcher
//!
//! Hooks active streams up to their target local services (e.g. WASM sandbox
//! input, native services, or TCP socket).

use std::{future::Future, pin::Pin, sync::Arc, time::Instant};

use anyhow::{Result, anyhow};
use serde_json::Value;
use syneroym_async_queue::FirstOutcome;
use syneroym_control_plane::SUPERVISOR_RESERVED_SERVICE_ID;
use syneroym_core::local_registry::SubstrateEndpoint;
use syneroym_mqtt_broker::{namespace_topic, namespace_topic_for_publish};
use syneroym_rpc::{
    CallerContext, JsonRpcConverter, JsonRpcErrorResponse, JsonRpcRequest, JsonRpcResponse,
    MESSAGING_MESSAGE_METHOD, MessagingNotification, NativeService, ProxyError,
    UNSUPPORTED_PROTOCOL_RPC_CODE, framing, wasm_guest_error_code,
};
use tokio::{
    io::{AsyncRead, AsyncWrite, BufReader},
    sync::oneshot,
};
use tracing::{debug, error};

use super::RouteHandler;
use crate::{
    call_dedup::{CallDedupGuard, GuardOutcome, replay_as_result},
    preamble::{RoutePreamble, RouteProtocol, RouteTransport},
    routing::{AdaptationStage, RoutePipeline, ServiceStage},
};

/// A native-capability `(interface, method)` pair that needs to hold a
/// binary stream's writer open across multiple pushed frames instead of
/// returning after a single response (ADR-0010 Finding A2) -- declared
/// here as a single reusable lookup rather than an ad-hoc condition, so
/// the `stream-cursor`/`stream-sink` methods add a variant +
/// [`Self::lookup`] entry + match arm in
/// `handle_binary_stream`, not another hand-rolled "read the first frame,
/// check interface/method, dispatch" special-case.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LongLivedStreamMethod {
    MessagingSubscribe,
}

impl LongLivedStreamMethod {
    const REGISTRY: &'static [(&'static str, &'static str, Self)] =
        &[("messaging", "subscribe", Self::MessagingSubscribe)];

    fn lookup(interface: &str, method: &str) -> Option<Self> {
        Self::REGISTRY
            .iter()
            .find(|(i, m, _)| *i == interface && *m == method)
            .map(|(_, _, kind)| *kind)
    }
}

/// The two members the fence needs out of an incoming frame, without
/// paying a full parse for the overwhelming majority of frames that carry
/// no key at all.
struct KeyProbe {
    key: String,
    id: Option<Value>,
}

impl KeyProbe {
    fn of(body: &[u8]) -> Option<Self> {
        const MARKER: &[u8] = b"\"idempotency_key\"";
        if body.len() < MARKER.len() || !body.windows(MARKER.len()).any(|w| w == MARKER) {
            return None;
        }
        let request: JsonRpcRequest = serde_json::from_slice(body).ok()?;
        Some(Self { key: request.idempotency_key?, id: request.id })
    }
}

/// What the fence decided for one keyed call, and the answer if it ran.
pub(crate) enum Fenced {
    /// The fence would not take the call, so nothing ran.
    Refused(ProxyError),
    /// The call ran before; this is its stored first answer.
    Replayed(FirstOutcome),
    /// The call ran now. `Err` means the dispatch itself failed.
    Ran(Result<Vec<u8>>),
}

/// Reads what a dispatched frame answered, so the fence can remember it.
/// A dispatch that failed outright answered nothing definitive, so it
/// records nothing and the claim is released.
pub(super) fn frame_as_outcome(response: &Result<Vec<u8>>) -> Result<Value, ProxyError> {
    let Ok(bytes) = response else {
        return Err(ProxyError::Transport("dispatch failed".to_string()));
    };
    if let Ok(ok) = serde_json::from_slice::<JsonRpcResponse>(bytes) {
        return Ok(ok.result);
    }
    match serde_json::from_slice::<JsonRpcErrorResponse>(bytes) {
        Ok(err) => Err(ProxyError::Callee {
            code: err.error.code,
            message: err.error.message,
            data: err.error.data,
        }),
        Err(_) => Err(ProxyError::Transport("unreadable response frame".to_string())),
    }
}

/// Rebuilds the response frame a duplicate gets from the first call's
/// stored outcome, under the *duplicate's* own request id.
fn replay_frame(id: Option<Value>, outcome: FirstOutcome) -> Result<Vec<u8>> {
    match replay_as_result(outcome) {
        Ok(result) => {
            let response = JsonRpcResponse { jsonrpc: "2.0".to_string(), result, id };
            serde_json::to_vec(&response).map_err(Into::into)
        }
        Err(e) => JsonRpcConverter::json_error(id, e.code(), e.to_string()),
    }
}

impl RouteHandler {
    /// Looks up a native service by its channel ID.
    fn native_service(&self, channel_id: &str) -> Option<Arc<dyn NativeService>> {
        self.inner.native_dispatch.get(channel_id).as_deref().cloned()
    }

    /// Dispatches a single JSON-RPC request based on the provided routing
    /// pipeline.
    ///
    /// This handles Native, Wasm, and Adapted execution modes.
    ///
    /// `caller` is `None` for a connection with no verifiable identity
    /// (ADR-0016 §3). The Native-service arm below rejects it before
    /// dispatch; the WASM arm forwards it into the guest's `HostState.caller`
    /// instead of rejecting or ignoring it -- a WASM guest still admits an
    /// anonymous (`None`) caller.
    pub async fn dispatch_json_rpc_once(
        &self,
        pipeline: &RoutePipeline,
        preamble: &RoutePreamble,
        caller: Option<&CallerContext>,
        body: &[u8],
    ) -> Result<Vec<u8>> {
        // Almost no frame carries a key, and parsing every body a second
        // time to discover that would put a real cost on the hot path. A
        // scan for the member name rejects the common case before any
        // parse happens.
        let Some(probe) = KeyProbe::of(body) else {
            return self.dispatch_json_rpc_unfenced(pipeline, preamble, caller, body).await;
        };

        let Some(guard) = &self.inner.dedup_guard else {
            return JsonRpcConverter::json_error(
                probe.id,
                -32603,
                "this node keeps no per-service storage, so it cannot honour an idempotency key"
                    .to_string(),
            );
        };

        match self.dispatch_fenced(guard, pipeline, preamble, caller, body, &probe.key).await {
            Fenced::Refused(e) => {
                metrics::counter!("substrate.request.errors").increment(1);
                JsonRpcConverter::json_error(probe.id, e.code(), e.to_string())
            }
            Fenced::Replayed(outcome) => replay_frame(probe.id, outcome),
            Fenced::Ran(response) => response,
        }
    }

    /// Asks the fence about a keyed call and, when the call is new, runs it
    /// and records its answer. Keeps the three results apart (refused,
    /// replayed, ran), which a response frame alone cannot: a refusal and a
    /// service's own error can carry the same code.
    pub(super) async fn dispatch_fenced(
        &self,
        guard: &CallDedupGuard,
        pipeline: &RoutePipeline,
        preamble: &RoutePreamble,
        caller: Option<&CallerContext>,
        body: &[u8],
        key: &str,
    ) -> Fenced {
        let target_service = match &pipeline.service {
            ServiceStage::NativeService { service_id }
            | ServiceStage::WasmComponent { service_id } => service_id.as_str(),
            _ => preamble.service_id.as_str(),
        };
        let outcome = guard
            .begin(
                target_service,
                &preamble.interface,
                caller.map(|c| c.caller_did.as_str()),
                Some(key),
            )
            .await;
        match outcome {
            GuardOutcome::Refuse(e) => Fenced::Refused(e),
            GuardOutcome::Answer(outcome) => Fenced::Replayed(outcome),
            GuardOutcome::Execute(claim) => {
                let response =
                    self.dispatch_json_rpc_unfenced(pipeline, preamble, caller, body).await;
                if let Some(claim) = claim {
                    claim.settle(&frame_as_outcome(&response)).await;
                }
                Fenced::Ran(response)
            }
        }
    }

    /// The dispatch itself, with no fence applied -- the body of the
    /// former `dispatch_json_rpc_once`.
    async fn dispatch_json_rpc_unfenced(
        &self,
        pipeline: &RoutePipeline,
        preamble: &RoutePreamble,
        caller: Option<&CallerContext>,
        body: &[u8],
    ) -> Result<Vec<u8>> {
        let start = Instant::now();
        metrics::counter!("substrate.request.total").increment(1);

        let result = match (&pipeline.adaptation, &pipeline.service) {
            (AdaptationStage::None, ServiceStage::NativeService { service_id }) => {
                let service = self
                    .native_service(service_id)
                    .ok_or_else(|| anyhow!("Native service not found for {service_id}"))?;

                // TODO: the identity gate only proves *an* identity is
                // present. "May this caller touch this service at all?" is
                // Tier 1 -- a µs-scale grant-layer capability check, NOT an
                // FDAE policy question (ADR-0017 Open). It is
                // implemented for `orchestrator`; `security` is also
                // gated on `substrate/admin`. The five data
                // native-capability interfaces remain open -- today any
                // verified identity reaches any native service there.
                // FDAE owns Tier 3 (rows/columns) only.
                // The `None` rejection below is correct and settled:
                // native interfaces reject anonymous callers, WASM
                // guests admit them.
                let caller = caller.cloned().ok_or_else(|| {
                    anyhow!("unauthenticated caller for native interface '{}'", preamble.interface)
                })?;

                let (request, invocation) =
                    JsonRpcConverter::json_to_native(&preamble.interface, caller, body)
                        .map_err(|e| anyhow!("JSON parse error: {e}"))?;

                match service.dispatch(invocation).await {
                    Ok(native_response) => {
                        JsonRpcConverter::native_to_json(&request, native_response)
                    }
                    Err(e) => {
                        error!("Native service error: {}", e);
                        metrics::counter!("substrate.request.errors").increment(1);
                        JsonRpcConverter::json_error_with_data(
                            request.id.clone(),
                            e.code(),
                            e.to_string(),
                            e.data(),
                        )
                    }
                }
            }
            (AdaptationStage::JsonRpcToWasm, ServiceStage::WasmComponent { service_id }) => {
                let request: JsonRpcRequest =
                    serde_json::from_slice(body).map_err(|e| anyhow!("JSON parse error: {e}"))?;

                if let Some(app_sandbox_engine) = &self.inner.app_sandbox_engine {
                    // Forward the router-verified caller (or `None` for an
                    // unauthenticated connection, which WASM guests admit)
                    // into `HostState.caller`, so the guest's own host-function
                    // reads/writes see who is actually asking instead of the
                    // synthesized `service_system` every prior phase left
                    // in place here.
                    //
                    // `_from_wire`: this is the one production path that is
                    // off-node, so `syneroym:invocation/invocation.caller`
                    // reports `verified(did)` or `anonymous` here rather
                    // than `internal`. A component can now decide for
                    // itself whether to admit the call; the substrate's own
                    // Tier-1 gate (the TODO above) is still absent, so a
                    // deployed component that declines to check still
                    // admits an anonymous wire caller.
                    match app_sandbox_engine
                        .execute_wasm_json_from_wire(
                            service_id,
                            &preamble.interface,
                            &request,
                            caller.cloned(),
                        )
                        .await
                    {
                        Ok(wasm_result) => {
                            let json_response = JsonRpcResponse {
                                jsonrpc: "2.0".to_string(),
                                result: wasm_result,
                                id: request.id.clone(),
                            };
                            serde_json::to_vec(&json_response).map_err(Into::into)
                        }
                        Err(e) => {
                            error!("WASM execution error: {}", e);
                            metrics::counter!("substrate.request.errors").increment(1);
                            let code = wasm_guest_error_code(&e.to_string());
                            JsonRpcConverter::json_error(request.id.clone(), code, e.to_string())
                        }
                    }
                } else {
                    let message = "App sandbox engine not available in coordinator mode";
                    metrics::counter!("substrate.request.errors").increment(1);
                    JsonRpcConverter::json_error(request.id.clone(), -32603, message.to_string())
                }
            }
            // Reserved (A.5): `plan_pipeline` no longer produces this
            // combination (see `ServiceStage::UnsupportedProtocol` below for
            // the real inbound-protocol-mismatch path), but the variant
            // itself stays reserved for a future wRPC wire, so this arm
            // stays as a typed guard rather than falling into the generic
            // `_` diagnostic below.
            (AdaptationStage::JsonRpcToWrpc, ServiceStage::WasmComponent { .. }) => {
                let message = "JSON-RPC to wRPC component bridging is not implemented yet";
                metrics::counter!("substrate.request.errors").increment(1);
                JsonRpcConverter::json_error(None, -32601, message.to_string())
            }
            (_, ServiceStage::UnsupportedProtocol) => {
                metrics::counter!("substrate.request.errors").increment(1);
                let id = serde_json::from_slice::<JsonRpcRequest>(body).ok().and_then(|r| r.id);
                let message = format!(
                    "unsupported protocol '{}'; this node speaks json-rpc/v1",
                    preamble.protocol
                );
                JsonRpcConverter::json_error(id, UNSUPPORTED_PROTOCOL_RPC_CODE, message)
            }
            _ => {
                metrics::counter!("substrate.request.errors").increment(1);
                Err(anyhow!(
                    "Execution stage {:?} with adaptation {:?} not supported in request-response \
                     mode",
                    pipeline.service,
                    pipeline.adaptation
                ))
            }
        };

        metrics::histogram!("substrate.request.duration_ms")
            .record(start.elapsed().as_secs_f64() * 1000.0);
        result
    }

    /// Creates a `RoutePipeline` for a given preamble and endpoint.
    #[must_use]
    pub fn plan_pipeline(
        &self,
        preamble: &RoutePreamble,
        endpoint: &SubstrateEndpoint,
    ) -> RoutePipeline {
        use crate::routing::{EncryptionStage, TransportStage};

        let encryption = if preamble.wants_e2e() {
            EncryptionStage::TerminateEcdhP256
        } else {
            EncryptionStage::None
        };

        let (adaptation, service) = match (&preamble.protocol, endpoint) {
            (RouteProtocol::JsonRpc, SubstrateEndpoint::NativeHostChannel { service_id }) => (
                AdaptationStage::None,
                ServiceStage::NativeService { service_id: service_id.clone() },
            ),
            (RouteProtocol::JsonRpc, SubstrateEndpoint::WasmChannel { service_id }) => (
                AdaptationStage::JsonRpcToWasm,
                ServiceStage::WasmComponent { service_id: service_id.clone() },
            ),
            // Stream-protocol requests (ADR-0014): without
            // this arm, `raw://<protocol>|<service_id>` against a
            // `WasmChannel` endpoint falls through to `Unsupported` --
            // `wrpc://` is the only other route that reaches
            // `WasmComponent` under `Raw` transport, and it force-overrides
            // transport separately below.
            (RouteProtocol::Raw, SubstrateEndpoint::WasmChannel { service_id }) => (
                AdaptationStage::None,
                ServiceStage::WasmComponent { service_id: service_id.clone() },
            ),
            (_, SubstrateEndpoint::TcpHostPort { host, port }) => {
                (AdaptationStage::None, ServiceStage::TcpProxy { host: host.clone(), port: *port })
            }
            // Reserved but unimplemented (A.5): fail fast with a typed
            // error instead of falling into the ADR-0014 raw-stream path
            // (which would report a nonsense "missing dir=" error) --
            // protocol negotiation is deferred (A.7); the callee simply
            // says "I don't speak that".
            (RouteProtocol::Wrpc | RouteProtocol::Other(_), _) => {
                (AdaptationStage::None, ServiceStage::UnsupportedProtocol)
            }
            _ => (AdaptationStage::None, ServiceStage::Unsupported),
        };

        let mut transport = match preamble.transport {
            RouteTransport::Http => TransportStage::Http,
            RouteTransport::Binary => TransportStage::Binary,
            RouteTransport::Raw => TransportStage::Raw,
        };

        // Passthrough services (TcpProxy) do not perform substrate-level
        // wire framing; they bypass transport decoding and stream raw bytes
        // directly.
        if let ServiceStage::TcpProxy { .. } = &service {
            transport = TransportStage::Raw;
        }

        RoutePipeline { encryption, transport, adaptation, service }
    }

    /// Dispatches one JSON-RPC frame and writes the response -- or a
    /// JSON-RPC error frame, on dispatch failure -- back to `writer`.
    /// Shared by `handle_binary_stream`'s first frame and
    /// `handle_json_rpc_loop`'s per-frame body.
    async fn dispatch_and_write_frame<W>(
        &self,
        writer: &mut W,
        pipeline: &RoutePipeline,
        preamble: &RoutePreamble,
        caller: Option<&CallerContext>,
        frame: &[u8],
    ) -> Result<()>
    where
        W: AsyncWrite + Unpin + Send,
    {
        match self.dispatch_json_rpc_once(pipeline, preamble, caller, frame).await {
            Ok(payload) => framing::write_frame(writer, &payload).await?,
            Err(e) => {
                error!("JSON-RPC dispatch error: {}", e);
                let error_payload = JsonRpcConverter::json_error(None, -32603, e.to_string())?;
                framing::write_frame(writer, &error_payload).await?;
            }
        }
        Ok(())
    }

    /// Runs a loop that reads JSON-RPC frames from the reader and dispatches
    /// them.
    ///
    /// This is used for binary streams where multiple requests can be sent
    /// sequentially.
    pub async fn handle_json_rpc_loop<R, W>(
        &self,
        mut reader: BufReader<R>,
        writer: &mut W,
        preamble: &RoutePreamble,
        pipeline: &RoutePipeline,
        caller: Option<&CallerContext>,
    ) -> Result<()>
    where
        R: AsyncRead + Unpin + Send + 'static,
        W: AsyncWrite + Unpin + Send,
    {
        loop {
            let frame = framing::read_frame(&mut reader).await?;
            if frame.is_empty() {
                break;
            }
            self.dispatch_and_write_frame(writer, pipeline, preamble, caller, &frame).await?;
        }
        Ok(())
    }

    /// Entry point for `TransportStage::Binary` streams. Reads the first
    /// frame itself (rather than re-implementing frame reading inside
    /// `handle_json_rpc_loop` too) so it can special-case the small set of
    /// native-capability methods in [`LongLivedStreamMethod`] that need
    /// to hold the writer open across multiple pushed frames instead of
    /// returning after a single response (`NativeService::dispatch`'s
    /// one-request-one-response shape can't express this; see ADR-0010
    /// Finding A2). Every other method falls through into the unchanged
    /// generic per-frame loop.
    pub async fn handle_binary_stream<R, W>(
        &self,
        mut reader: BufReader<R>,
        mut writer: W,
        preamble: &RoutePreamble,
        pipeline: &RoutePipeline,
        caller: Option<CallerContext>,
        stop_signal: Pin<Box<dyn Future<Output = ()> + Send>>,
    ) -> Result<()>
    where
        R: AsyncRead + Unpin + Send + 'static,
        W: AsyncWrite + Unpin + Send + 'static,
    {
        let frame = framing::read_frame(&mut reader).await?;
        if frame.is_empty() {
            return Ok(());
        }

        if let ServiceStage::NativeService { service_id } = &pipeline.service
            && let Ok(request) = serde_json::from_slice::<JsonRpcRequest>(&frame)
            && let Some(method) =
                LongLivedStreamMethod::lookup(&preamble.interface, &request.method)
        {
            return match method {
                LongLivedStreamMethod::MessagingSubscribe => {
                    // `messaging/subscribe` is a native-capability call
                    // reached outside `dispatch_json_rpc_once` (it never
                    // returns a single response), so it needs its own
                    // `None`-caller gate to close the enforcement gap
                    // uniformly (ADR-0016 §3).
                    if caller.is_none() {
                        let error_payload = JsonRpcConverter::json_error(
                            request.id.clone(),
                            -32603,
                            "unauthenticated caller for native interface 'messaging'",
                        )?;
                        framing::write_frame(&mut writer, &error_payload).await?;
                        return Ok(());
                    }
                    #[derive(serde::Deserialize)]
                    struct SubscribeParams {
                        topic: String,
                    }
                    let params: SubscribeParams = serde_json::from_value(request.params)
                        .map_err(|e| anyhow!("messaging/subscribe: invalid params: {e}"))?;
                    self.handle_messaging_subscribe(
                        reader,
                        writer,
                        service_id.clone(),
                        params.topic,
                        request.id,
                        stop_signal,
                    )
                    .await
                }
            };
        }

        self.dispatch_and_write_frame(&mut writer, pipeline, preamble, caller.as_ref(), &frame)
            .await?;
        self.handle_json_rpc_loop(reader, &mut writer, preamble, pipeline, caller.as_ref()).await
    }

    /// Which namespacing rule a `messaging` subscribe uses, by service id.
    /// Every *deployed service*'s
    /// `messaging` endpoint namespaces with `namespace_topic`, whose
    /// subscribe-side cross-service opt-in (a literal `svc/` prefix
    /// passed through unchanged) is deliberate -- ADR-0010's Topic
    /// Namespace Isolation section. The supervisor's own `messaging`
    /// endpoint (`SUPERVISOR_RESERVED_SERVICE_ID`, registered under the
    /// node's own DID, not a deployed service) is the one exception:
    /// registering it under that opt-in would hand any verified caller a
    /// subscribe handle for *any* `svc/<id>/#` topic on this node, not
    /// just the alert topic it is meant to expose -- new reach on a
    /// supervisor-only node, which hosts no deployed services to share
    /// that reach with already. So this one service id is namespaced with
    /// the **publish**-side rule instead (`namespace_topic_for_publish`,
    /// unconditional prefix), which is also what `SupervisorService::
    /// publish_opened_alerts` uses to build the matching string.
    ///
    /// This is a deliberate divergence, not an oversight -- do not
    /// "correct" it back to `namespace_topic` for every service id; test
    /// `a_subscribe_naming_another_services_topic_stays_inside_the_
    /// supervisors_namespace` (`crates/router`) fails the moment it is.
    /// Pulled out of `handle_messaging_subscribe` as its own function so
    /// that test can exercise the branch directly, with no live broker or
    /// stream needed.
    fn subscribe_namespaced_topic(service_id: &str, topic: &str) -> String {
        if service_id == SUPERVISOR_RESERVED_SERVICE_ID {
            namespace_topic_for_publish(service_id, topic)
        } else {
            namespace_topic(service_id, topic)
        }
    }

    /// Holds `writer` open across the connection's lifetime, forwarding
    /// every message the broker delivers as a `messaging/message`
    /// notification frame (`id: null`). A native subscriber has no
    /// separate stream to send an explicit `unsubscribe` request on, so
    /// either client-initiated stream closure (detected on its own task,
    /// rather than raced per-loop-iteration against `receiver.recv()`, so
    /// a partially-read frame can never be silently dropped mid-
    /// cancellation) or the transport signaling it no longer wants data
    /// pushed to it (`stop_signal`, e.g. QUIC `STOP_SENDING` -- see
    /// `crate::stop_signal`) is treated as the unsubscribe signal.
    async fn handle_messaging_subscribe<R, W>(
        &self,
        mut reader: BufReader<R>,
        mut writer: W,
        service_id: String,
        topic: String,
        request_id: Option<Value>,
        mut stop_signal: Pin<Box<dyn Future<Output = ()> + Send>>,
    ) -> Result<()>
    where
        R: AsyncRead + Unpin + Send + 'static,
        W: AsyncWrite + Unpin + Send + 'static,
    {
        let namespaced = Self::subscribe_namespaced_topic(&service_id, &topic);
        let (handle, mut receiver) = self
            .inner
            .messaging_broker
            .subscribe(namespaced)
            .await
            .map_err(|e| anyhow!("broker subscribe failed: {e}"))?;

        let ack = JsonRpcResponse {
            jsonrpc: "2.0".to_string(),
            result: Value::String("subscribed".to_string()),
            id: request_id,
        };
        framing::write_frame(&mut writer, &serde_json::to_vec(&ack)?).await?;

        let (closed_tx, mut closed_rx) = oneshot::channel::<()>();
        let reader_task = tokio::spawn(async move {
            loop {
                match framing::read_frame(&mut reader).await {
                    Ok(f) if f.is_empty() => break,
                    Ok(_) => continue,
                    Err(_) => break,
                }
            }
            let _ = closed_tx.send(());
        });

        loop {
            tokio::select! {
                notification = receiver.recv() => {
                    let Some((topic, payload)) = notification else { break };
                    let Ok(params) = serde_json::to_value(MessagingNotification { topic, payload })
                    else {
                        continue;
                    };
                    let notify = JsonRpcRequest {
                        jsonrpc: "2.0".to_string(),
                        method: MESSAGING_MESSAGE_METHOD.to_string(),
                        params,
                        id: None,
                        idempotency_key: None,
                    };
                    let Ok(bytes) = serde_json::to_vec(&notify) else { continue };
                    if framing::write_frame(&mut writer, &bytes).await.is_err() {
                        break;
                    }
                }
                _ = &mut closed_rx => break,
                () = &mut stop_signal => break,
            }
        }

        reader_task.abort();
        drop(handle);
        Ok(())
    }
}

/// Logs information about the planned route pipeline.
pub fn log_pipeline(
    preamble: &RoutePreamble,
    pipeline: &RoutePipeline,
    endpoint: &SubstrateEndpoint,
) {
    debug!(
        protocol = %preamble.protocol,
        interface = preamble.interface.as_str(),
        service_id = preamble.service_id.as_str(),
        encryption = ?pipeline.encryption,
        transport = ?pipeline.transport,
        adaptation = ?pipeline.adaptation,
        service = ?pipeline.service,
        endpoint = ?endpoint,
        "router planned stream handling"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A subscribe naming a topic
    /// that already looks like another service's fully-qualified topic
    /// would, under the ordinary subscribe-side rule (`namespace_topic`),
    /// pass through unchanged -- the deliberate cross-service opt-in every
    /// *deployed service*'s `messaging` endpoint honours. The supervisor's
    /// own endpoint must not: it is registered under the node's own DID,
    /// hosts no deployed services to share that opt-in with, and holds
    /// member master keys, so a caller must stay confined to
    /// `svc/supervisor/...` regardless of what topic string it supplies.
    #[test]
    fn a_subscribe_naming_another_services_topic_stays_inside_the_supervisors_namespace() {
        let namespaced = RouteHandler::subscribe_namespaced_topic(
            SUPERVISOR_RESERVED_SERVICE_ID,
            "svc/some-other-service/topic",
        );
        assert_eq!(
            namespaced,
            format!("svc/{SUPERVISOR_RESERVED_SERVICE_ID}/svc/some-other-service/topic"),
            "the supervisor's own subscribe must not honour the cross-service opt-in"
        );
    }

    /// The boundary: an ordinary deployed service's subscribe must keep
    /// the cross-service opt-in unchanged -- this fix is scoped to the
    /// supervisor's one reserved service id, not every `messaging`
    /// endpoint on the node.
    #[test]
    fn an_ordinary_services_subscribe_keeps_the_cross_service_opt_in() {
        let namespaced = RouteHandler::subscribe_namespaced_topic(
            "did:key:zOrdinaryService",
            "svc/some-other-service/topic",
        );
        assert_eq!(namespaced, "svc/some-other-service/topic");
    }
}
