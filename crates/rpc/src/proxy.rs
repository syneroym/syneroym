//! Transport-agnostic service-proxy contract.
//!
//! [`ServiceProxy`] is the Universal Proxy's outbound-call interface: a typed
//! `(service, interface, method, params)` call routed to a local native
//! service, a local WASM component, or a remote node over Iroh QUIC +
//! JSON-RPC. `syneroym-router`'s `ProxyRouter` is the only implementation;
//! this crate only defines the contract, so both `router` (the impl) and
//! `sandbox-wasm` (the guest-facing host function, which needs the trait
//! object without depending on `router`) can share it.

use std::{fmt::Debug, time::Duration};

use serde_json::Value;

use crate::{CallerContext, RpcError};

/// Reserved wire tag: only `JsonRpcV1` exists today. A future wRPC wire
/// adds a variant here plus a `RemoteHop` impl in `syneroym-router` -- no
/// other type changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProxyProtocol {
    #[default]
    JsonRpcV1,
}

impl ProxyProtocol {
    pub const JSON_RPC_V1_TAG: &'static str = "json-rpc/v1";

    /// `None`/`"json-rpc/v1"` decode to [`Self::JsonRpcV1`]; anything else
    /// is `Err(tag)` -- the caller turns that into
    /// [`ProxyError::UnsupportedProtocol`]. Protocol negotiation does not
    /// exist: a node either speaks the tag or refuses it.
    pub fn parse(tag: Option<&str>) -> Result<Self, String> {
        match tag {
            None | Some(Self::JSON_RPC_V1_TAG) => Ok(Self::JsonRpcV1),
            Some(other) => Err(other.to_string()),
        }
    }
}

/// Who originated a proxy call. **Host-set, never guest-settable**: the guest
/// host function (`syneroym-sandbox-wasm`'s `proxy::Host::call`) always
/// constructs `Guest`, so a component cannot claim `Native` to slip past the
/// guest native-capability gate (`ProxyRouter::check_native_capability_gate`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CallOrigin {
    /// A WASM component calling out through `syneroym:proxy`. `service_id` is
    /// the guest's own raw component id -- not the `"system:"`-prefixed
    /// synthetic DID `CallerContext::service_system` puts in `caller_did`.
    Guest { service_id: String },
    /// Substrate-internal: the FDAE policy engine's relationship-proof
    /// fetch, control-plane internals, tests. Not subject to the guest
    /// native-capability gate -- enforcement for these lives at the
    /// data-owning node (ADR-0016 §6).
    Native {
        /// The deployed service this call is made *on behalf of*, when there
        /// is one -- the FDAE relationship-proof fetch, which must travel as
        /// that service rather than as the node. `None` for node-level
        /// internals and tests.
        service_id: Option<String>,
    },
}

/// A cross-service call. Locally constructed; `caller` is **never**
/// wire-serialized (ADR-0016 §6) -- only `caller.proof` (signed material)
/// crosses a hop as an `on_behalf` chain, and the destination re-verifies it
/// to build a fresh `CallerContext`.
#[derive(Clone, Debug)]
pub struct ProxyRequest {
    pub target_service: String,
    pub interface: String,
    pub method: String,
    pub params: Value,
    pub caller: CallerContext,
    pub origin: CallOrigin,
    pub protocol: ProxyProtocol,
    /// Retry eligibility asserted by the caller. Transport failures are
    /// retried with backoff only when `true` (or when
    /// [`Self::idempotency_key`] is set, which is a strictly stronger
    /// fence); a callee-returned error is never retried.
    pub idempotent: bool,
    /// The receiver-side fence for at-least-once delivery (ADR-0023 §4).
    /// Present means the receiving node records the call's first outcome
    /// under `(caller, key)` and answers any duplicate from that record,
    /// which is what makes a retry -- and a dead letter's later replay --
    /// safe. Absent means the call has no fence, so it is never queued for
    /// redelivery and never written to a dead-letter table: the caller is
    /// alive and holding the error, and there is nothing safe to replay.
    pub idempotency_key: Option<String>,
    /// Per-call deadline. `None` uses [`DEFAULT_PROXY_CALL_TIMEOUT`].
    pub timeout: Option<Duration>,
}

#[derive(Debug, thiserror::Error)]
pub enum ProxyError {
    #[error("unknown service: {0}")]
    ServiceNotFound(String),
    #[error("unsupported protocol '{0}' (this node speaks json-rpc/v1)")]
    UnsupportedProtocol(String),
    #[error("target endpoint kind is not callable over the proxy: {0}")]
    UnsupportedTarget(String),
    #[error("permission denied: {0}")]
    PermissionDenied(String),
    #[error("transport error: {0}")]
    Transport(String),
    /// The callee answered with a JSON-RPC error -- definitive, never
    /// retried.
    #[error("callee error {code}: {message}")]
    Callee { code: i32, message: String, data: Option<Value> },
    #[error("timed out after {0:?}")]
    Timeout(Duration),
    /// The node that answered the end-to-end handshake is not the host the
    /// record names. Built only from the local handshake check, never from
    /// a wire answer, so a service that answers `-32098` cannot make the
    /// caller look the service up again and send the call twice.
    #[error("host mismatch: {0}")]
    HostMismatch(String),
    #[error("internal proxy error: {0}")]
    Internal(String),
}

impl ProxyError {
    /// JSON-RPC code for surfacing this over a wire/HTTP boundary.
    #[must_use]
    pub fn code(&self) -> i32 {
        match self {
            Self::ServiceNotFound(_) => SERVICE_NOT_FOUND_RPC_CODE,
            Self::UnsupportedProtocol(_) => UNSUPPORTED_PROTOCOL_RPC_CODE,
            Self::UnsupportedTarget(_) => UNSUPPORTED_TARGET_RPC_CODE,
            Self::PermissionDenied(_) => -32010, // same shape as data-layer denial
            Self::Transport(_) | Self::Timeout(_) => PROXY_TRANSPORT_RPC_CODE,
            Self::Callee { code, .. } => *code,
            Self::HostMismatch(_) => HOST_MISMATCH_RPC_CODE,
            Self::Internal(_) => -32603,
        }
    }
}

/// Reserved JSON-RPC error code for a caller declaring a protocol scheme this
/// node does not speak (minimal `[LFC-VER]` behavior; full protocol
/// negotiation is deferred).
/// JSON-RPC code a node answers with when it does not host the service a
/// call named. Named rather than inlined because a *caller* has to
/// recognise it on the wire: it is the one "the callee answered" code that
/// can mean "not yet" rather than "no".
pub const SERVICE_NOT_FOUND_RPC_CODE: i32 = -32601;
/// JSON-RPC code a node that is not a coordinator answers with when it
/// does not host the service a stream names. It comes before any
/// dispatch, so a caller may look the service up again and retry, for
/// any call.
pub const NOT_HOSTED_HERE_RPC_CODE: i32 = -32096;
/// JSON-RPC code for a stream whose caller identity the router refused:
/// a missing or wrong signature, a time outside the window, or a bad
/// certificate.
pub const STREAM_UNAUTHENTICATED_RPC_CODE: i32 = -32097;
/// JSON-RPC code a node answers with when it holds no key yet (no KEK has
/// been injected after a start), so it cannot open the per-service store that
/// the receiver-side fence needs. It is not a refusal of the call: the node
/// only needs its operator, so a caller may try the call again later.
pub const NODE_LOCKED_RPC_CODE: i32 = -32099;
/// JSON-RPC code a client gives itself when the node that answered the
/// end-to-end handshake is not the host its record names (ADR-0002 A1).
/// No router sends it; it is local to the SDK and Universal Proxy.
pub const HOST_MISMATCH_RPC_CODE: i32 = -32098;
/// Reserved JSON-RPC error code: the callee asked the sender to try again
/// later without recording the refusal in the dedup fence or marking the queued
/// call terminal. A service may answer this code only when it made no lasting
/// change.
pub const CALL_RETRY_LATER_RPC_CODE: i32 = -32089;

/// Reads the inner JSON-RPC error code from a WASM guest's `Err(body)` wrapper,
/// forwarding only [`CALL_RETRY_LATER_RPC_CODE`] so every other guest error
/// stays `-32603`.
#[must_use]
pub fn wasm_guest_error_code(msg: &str) -> i32 {
    let Some(rest) = msg.strip_prefix("component returned error: ") else {
        return -32603;
    };
    let text = serde_json::from_str::<String>(rest).unwrap_or_else(|_| rest.to_string());
    let Ok(resp) = serde_json::from_str::<Value>(&text) else {
        return -32603;
    };
    let code = resp.get("error").and_then(|e| e.get("code")).and_then(Value::as_i64);
    if code == Some(i64::from(CALL_RETRY_LATER_RPC_CODE)) {
        CALL_RETRY_LATER_RPC_CODE
    } else {
        -32603
    }
}

/// The native form of [`wasm_guest_error_code`]: the error for the body of a
/// refused wire call, with the retry-later code kept.
#[must_use]
pub fn wire_rpc_error(body: String) -> RpcError {
    let code = serde_json::from_str::<Value>(&body)
        .ok()
        .and_then(|resp| resp.get("error")?.get("code")?.as_i64());
    if code == Some(i64::from(CALL_RETRY_LATER_RPC_CODE)) {
        RpcError::Custom(CALL_RETRY_LATER_RPC_CODE, body, None)
    } else {
        RpcError::InternalError(body)
    }
}
/// Reserved JSON-RPC error code: the callee's protocol scheme is unsupported.
pub const UNSUPPORTED_PROTOCOL_RPC_CODE: i32 = -32091;
/// Reserved JSON-RPC error code for a proxy transport failure (connect
/// failure, malformed response, or exhausted retries).
pub const PROXY_TRANSPORT_RPC_CODE: i32 = -32092;
/// Reserved JSON-RPC error code for a proxy target endpoint kind that isn't
/// callable over the proxy (e.g. a TCP/Podman passthrough target).
pub const UNSUPPORTED_TARGET_RPC_CODE: i32 = -32093;
/// Default per-call deadline when [`ProxyRequest::timeout`] is `None`.
pub const DEFAULT_PROXY_CALL_TIMEOUT: Duration = Duration::from_secs(30);

/// What a queued call is addressed to, stored as the caller *named* it.
///
/// A dependency is deliberately not resolved before storage: resolution
/// happens host-side on every attempt precisely so a caller can never
/// snapshot the resolved DID past a re-pushed binding (ADR-0021 §2), and a
/// queued call that stored the resolved DID would snapshot exactly that --
/// for hours, which is longer than any caller could manage on its own.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum QueuedTarget {
    /// A declared dependency name, re-resolved at each delivery attempt.
    Dependency(String),
    /// A DID (or registry alias) the caller named directly.
    Service(String),
}

/// One durable, fire-and-forget call, as it waits in a service's outbox.
///
/// Carries everything a delivery attempt needs long after the calling
/// component instance that produced it is gone: `app_instance_id` because
/// dependency resolution is scoped to an app instance and the host reads it
/// from the live instance rather than from the caller, and
/// `caller_service_id` because the identity the call travels under has to be
/// rebuilt identically to the live path or authorization at the receiver
/// would silently diverge between the two.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct QueuedCall {
    pub app_instance_id: Option<String>,
    pub caller_service_id: String,
    pub target: QueuedTarget,
    pub routing_key: Option<String>,
    pub interface: String,
    pub method: String,
    pub params: Value,
    /// Always present: a queued call with no fence could not be retried
    /// safely, let alone replayed out of a dead-letter table, so
    /// `enqueue` refuses one outright rather than storing it.
    pub idempotency_key: String,
    /// [`ProxyProtocol`]'s wire tag, stored as text so the payload does not
    /// depend on a Rust enum's shape.
    pub protocol: Option<String>,
    pub timeout_ms: Option<u64>,
    /// Only a tracked call keeps a status row the caller can read later.
    #[serde(default)]
    pub tracked: bool,
    /// Deposit at once when the receiver's record names a mailbox, without
    /// the short direct attempt. Applies to the call's first deposit only.
    #[serde(default)]
    pub deposit_first: bool,
    /// Keep retrying a receiver that cannot be reached past the attempt
    /// budget until this time, in Unix ms. No new attempt starts after it.
    #[serde(default)]
    pub retry_until_ms: Option<i64>,
}

/// One queued call, as an operator listing shows it.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct QueuedCallInfo {
    pub id: u64,
    pub idempotency_key: String,
    pub attempts: u32,
    /// A sealed copy of the call waits at the receiver's mailbox, and the
    /// outbox sends no direct attempt for it meanwhile.
    pub deposited: bool,
}

/// What a delivery that may use the receiver's mailbox did.
#[derive(Debug, Clone, PartialEq)]
pub enum Delivery {
    /// The receiver answered a direct attempt.
    Direct(Value),
    /// The receiver could not be reached; a sealed copy waits at its mailbox.
    Deposited(DepositTicket),
}

/// How an outbox waits for a deposit. `context` is opaque to the outbox: it
/// stores it and gives it back to [`ServiceProxy::poll_deposits`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DepositTicket {
    pub context: Vec<u8>,
    pub poll_interval: Duration,
    /// Unix ms. After this, a deposit that still waits is treated as lost,
    /// and the message goes back to direct attempts.
    pub deadline_at_ms: i64,
}

/// What the receiver's mailbox says about one deposit, already checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DepositStatus {
    /// Still at the mailbox, or the mailbox could not be asked now.
    Waiting,
    /// The receiver signed a delivery.
    Delivered,
    /// The receiver signed a final rejection.
    Rejected { code: String },
    /// Expired, unknown, unsigned, or an answer that cannot be trusted:
    /// deliver directly again.
    Retry { reason: String },
}

/// What the status read knows about the receiver's mailbox. The router
/// keeps the last value an attempt learned, so [`Self::Unknown`] means no
/// attempt has learned anything yet; a later failed lookup does not erase an
/// earlier value.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ReceiverMailbox {
    /// A valid record named this mailbox (the mailbox node DID).
    Mailbox(String),
    /// A valid record named no mailbox.
    NoMailbox,
    /// No attempt has learned anything yet.
    Unknown,
}

/// The state of one tracked queued call.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum QueuedState {
    /// Waiting for its next attempt.
    Pending,
    /// A sealed copy waits at the receiver's mailbox.
    Deposited,
    /// The receiver ran the call.
    Delivered,
    /// The receiver answered an error, or its signed `rejected` receipt said
    /// so.
    Rejected {
        code: String,
        /// True only for a `rejected` receipt the receiver signed.
        signed: bool,
    },
    /// The call ended without an answer.
    GivenUp,
}

/// What one tracked queued call's status read answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueuedStatus {
    pub state: QueuedState,
    /// What the status read knows about the receiver's mailbox; see
    /// [`ReceiverMailbox`].
    pub receiver_mailbox: ReceiverMailbox,
    /// One `DepositProof` JSON text per kept deposit, oldest first.
    pub deposit_proofs: Vec<String>,
}

/// One terminally failed queued call, as an operator listing shows it.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct DeadLetterInfo {
    pub id: u64,
    pub idempotency_key: String,
    pub attempts: u32,
    pub last_error: String,
    pub created_at: i64,
}

/// What `syneroym:proxy/saga.begin` hands the host.
#[derive(Clone, Debug)]
pub struct SagaBegin {
    pub caller_service_id: String,
    pub app_instance_id: Option<String>,
    pub name: String,
    pub deadline_secs: Option<u64>,
}

/// One forward step, as the host hands it to the proxy. Mirrors
/// [`QueuedCall`]'s field set for the same reason: the undo it will one day
/// produce has to be rebuildable long after the caller is gone.
#[derive(Clone, Debug)]
pub struct SagaStepRequest {
    pub caller_service_id: String,
    pub app_instance_id: Option<String>,
    pub saga_id: String,
    pub target: QueuedTarget,
    pub routing_key: Option<String>,
    pub interface: String,
    pub method: String,
    pub params: Value,
    pub idempotency_key: Option<String>,
    pub protocol: Option<String>,
    pub timeout_ms: Option<u64>,
}

/// A saga's own lifecycle state, mirrored from `syneroym-async-queue` so
/// this crate need not depend on it for one enum.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SagaState {
    Open,
    Compensating,
    Compensated,
    Failed,
}

/// One saga, as an operator or guest listing shows it.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct SagaInfo {
    pub saga_id: String,
    pub name: String,
    pub state: SagaState,
    pub steps: u32,
    pub compensated_steps: u32,
    pub created_at: i64,
    pub deadline_at: i64,
    pub last_error: Option<String>,
}

/// Read-and-replay access to a service's durable proxy queues, for the
/// operator verbs.
///
/// Defined here rather than on the outbox itself because the control plane
/// exposes those verbs and the router owns the queues, and the dependency
/// runs router -> control-plane. Same shape and same reason as
/// [`ServiceProxy`]: the contract lives in the crate both sides already
/// share.
#[async_trait::async_trait]
pub trait ProxyQueueInspector: Send + Sync + Debug {
    async fn queued_calls(&self, service_id: &str) -> Result<Vec<QueuedCallInfo>, String>;
    async fn dead_letters(&self, service_id: &str) -> Result<Vec<DeadLetterInfo>, String>;
    /// Re-enqueues a dead letter. Never executes inline.
    async fn replay_dead_letter(&self, service_id: &str, id: u64) -> Result<(), String>;
    /// Every saga `service_id`'s own log holds, oldest first.
    async fn sagas(&self, service_id: &str) -> Result<Vec<SagaInfo>, String>;
    /// Re-arms a `failed` saga back to `compensating`, with the current
    /// step's attempts reset. Never walks inline.
    async fn rearm_saga(&self, service_id: &str, saga_id: &str) -> Result<(), String>;
}

#[async_trait::async_trait]
pub trait ServiceProxy: Send + Sync + Debug {
    /// Returns the callee's JSON-RPC `result` value on success.
    async fn invoke(&self, request: ProxyRequest) -> Result<Value, ProxyError>;

    /// A delivery for an outbox row that may wait at the receiver's
    /// mailbox. `max_wait_secs` is how much longer the row may live. The
    /// default body delivers directly: a proxy with no mailbox support
    /// never has a deposit to poll.
    async fn deliver_or_deposit(
        &self,
        request: ProxyRequest,
        max_wait_secs: u64,
    ) -> Result<Delivery, ProxyError> {
        let _ = max_wait_secs;
        self.invoke(request).await.map(Delivery::Direct)
    }

    /// One status per context, in the same order. `sender_service_id` is
    /// the service that made the deposits.
    async fn poll_deposits(
        &self,
        sender_service_id: &str,
        contexts: Vec<Vec<u8>>,
    ) -> Vec<DepositStatus> {
        let _ = sender_service_id;
        contexts
            .iter()
            .map(|_| DepositStatus::Retry {
                reason: "this proxy cannot read a mailbox".to_string(),
            })
            .collect()
    }

    /// Hands a call to the calling service's durable outbox: delivery
    /// survives an unreachable target and a process restart, and the caller
    /// never sees the outcome.
    ///
    /// Try-then-queue: a reachable target costs one call and zero queue
    /// writes, and only a transport failure puts the item on disk. The
    /// default body refuses -- a proxy with no per-service storage behind
    /// it has nowhere to keep the item, and pretending otherwise would drop
    /// a call the caller believes is durable.
    async fn enqueue(&self, call: QueuedCall) -> Result<(), ProxyError> {
        let _ = call;
        Err(ProxyError::Internal("this proxy has no durable outbox behind it".to_string()))
    }

    /// The status of `service_id`'s tracked call with this idempotency key.
    /// `None` when there is no such call, or its row was removed 14 days
    /// after the call ended.
    ///
    /// The default body refuses, the same shape `enqueue` uses: a proxy with
    /// no durable outbox behind it cannot answer, and `None` would read as
    /// "no such call".
    async fn queued_status(
        &self,
        service_id: &str,
        idempotency_key: &str,
    ) -> Result<Option<QueuedStatus>, ProxyError> {
        let _ = (service_id, idempotency_key);
        Err(ProxyError::Internal("this proxy has no durable outbox behind it".to_string()))
    }

    /// Opens a saga and returns its host-minted id. The default body
    /// refuses, the same shape `enqueue` uses: a proxy with no per-service
    /// saga log behind it cannot durably record a step, and pretending
    /// otherwise would drop one silently.
    async fn saga_begin(&self, req: SagaBegin) -> Result<String, ProxyError> {
        let _ = req;
        Err(ProxyError::Internal("this proxy has no durable saga log behind it".to_string()))
    }

    /// Takes one forward step and records it durably before dispatching
    /// the call.
    async fn saga_step(&self, req: SagaStepRequest) -> Result<Value, ProxyError> {
        let _ = req;
        Err(ProxyError::Internal("this proxy has no durable saga log behind it".to_string()))
    }

    async fn saga_commit(&self, service_id: &str, saga_id: &str) -> Result<(), ProxyError> {
        let _ = (service_id, saga_id);
        Err(ProxyError::Internal("this proxy has no durable saga log behind it".to_string()))
    }

    /// Marks the saga for compensation; the walk itself runs on the async
    /// worker's next tick, never inline.
    async fn saga_compensate(&self, service_id: &str, saga_id: &str) -> Result<(), ProxyError> {
        let _ = (service_id, saga_id);
        Err(ProxyError::Internal("this proxy has no durable saga log behind it".to_string()))
    }

    async fn saga_status(&self, service_id: &str, saga_id: &str) -> Result<SagaInfo, ProxyError> {
        let _ = (service_id, saga_id);
        Err(ProxyError::Internal("this proxy has no durable saga log behind it".to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protocol_parse_accepts_none_and_the_reserved_tag() {
        assert_eq!(ProxyProtocol::parse(None), Ok(ProxyProtocol::JsonRpcV1));
        assert_eq!(ProxyProtocol::parse(Some("json-rpc/v1")), Ok(ProxyProtocol::JsonRpcV1));
    }

    #[test]
    fn protocol_parse_rejects_unknown_tag() {
        assert_eq!(ProxyProtocol::parse(Some("wrpc")), Err("wrpc".to_string()));
    }

    #[test]
    fn error_code_mapping() {
        assert_eq!(ProxyError::ServiceNotFound("x".into()).code(), -32601);
        assert_eq!(ProxyError::UnsupportedProtocol("x".into()).code(), -32091);
        assert_eq!(ProxyError::UnsupportedTarget("x".into()).code(), -32093);
        assert_eq!(ProxyError::PermissionDenied("x".into()).code(), -32010);
        assert_eq!(ProxyError::Transport("x".into()).code(), -32092);
        assert_eq!(ProxyError::Timeout(Duration::from_secs(1)).code(), -32092);
        assert_eq!(
            ProxyError::Callee { code: -32010, message: "x".into(), data: None }.code(),
            -32010
        );
        assert_eq!(ProxyError::Internal("x".into()).code(), -32603);
    }

    #[test]
    fn wasm_guest_error_code_forwards_only_the_retry_later_code() {
        let retry_json = serde_json::json!({
            "jsonrpc": "2.0",
            "error": { "code": CALL_RETRY_LATER_RPC_CODE, "message": "retry-later" }
        })
        .to_string();
        let quoted = serde_json::to_string(&retry_json).unwrap();
        assert_eq!(
            wasm_guest_error_code(&format!("component returned error: {quoted}")),
            CALL_RETRY_LATER_RPC_CODE
        );

        let domain_json = serde_json::json!({
            "jsonrpc": "2.0",
            "error": { "code": -32602, "message": "eep-unknown" }
        })
        .to_string();
        let quoted_domain = serde_json::to_string(&domain_json).unwrap();
        assert_eq!(
            wasm_guest_error_code(&format!("component returned error: {quoted_domain}")),
            -32603
        );
    }
}
