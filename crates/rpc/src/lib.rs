#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]
//! Syneroym RPC framing library
//!
//! Core module for RPC protocol compilation, providing framing,
//! serialization, type conversions, and transport adapters.

use std::result;

pub mod conversation;
mod converter;
mod dispatch_registry;
pub mod fdae_abac;
pub mod fdae_fetch;
pub mod framing;
mod native;
mod native_http;
mod proxy;
pub mod relationship_proof;
mod types;
mod websocket_senders;

pub use conversation::{
    Admission, ConversationChangePage, ConversationDeliveryState, ConversationError,
    ConversationExportChunk, ConversationGroupInfo, ConversationHistoryItem,
    ConversationHistoryPage, ConversationHost, ConversationKind, ConversationMembershipEvent,
    ConversationMessage, ConversationNameEvent, ConversationNotifier, ConversationSummary,
    ConversationTranscript, DropAnswer, NotifyOutcome,
};
pub use converter::JsonRpcConverter;
pub use dispatch_registry::{NativeDispatchRegistry, WeakNativeDispatchRegistry};
pub use fdae_abac::{
    AbacAuthContext, AbacError, CandidateRow, FDAE_ABAC_TIMEOUT, MAX_ABAC_ROWS, RowAuthorizer,
    RowDecision, apply_stage4, empty_row_authorizer, union_masked_fields,
};
pub use fdae_fetch::{FDAE_FETCH_TIMEOUT, FetchError, resolve_fetches};
pub use native::{
    AuthLevel, CallerContext, CallerProof, MailboxDelivery, NativeInvocation, NativeResponse,
    NativeService, OnBehalfProof, PreambleSignature,
};
pub use native_http::{NativeHttpRegistry, NativeHttpService};
pub use proxy::{
    CALL_RETRY_LATER_RPC_CODE, CallOrigin, DEFAULT_PROXY_CALL_TIMEOUT, DeadLetterInfo, Delivery,
    DepositStatus, DepositTicket, HOST_MISMATCH_RPC_CODE, NODE_LOCKED_RPC_CODE,
    NOT_HOSTED_HERE_RPC_CODE, PROXY_TRANSPORT_RPC_CODE, ProxyError, ProxyProtocol,
    ProxyQueueInspector, ProxyRequest, QueuedCall, QueuedCallInfo, QueuedState, QueuedStatus,
    QueuedTarget, ReceiverMailbox, SERVICE_NOT_FOUND_RPC_CODE, STREAM_UNAUTHENTICATED_RPC_CODE,
    SagaBegin, SagaInfo, SagaState, SagaStepRequest, ServiceProxy, UNSUPPORTED_PROTOCOL_RPC_CODE,
    UNSUPPORTED_TARGET_RPC_CODE, wasm_guest_error_code, wire_rpc_error,
};
pub use relationship_proof::{
    RELATIONSHIP_PROOF_TTL_SECS, RelationshipProof, RelationshipProofError,
};
use serde_json::Value;
pub use syneroym_ucan::{
    Ability, Capability, CapabilityToken, ChainVerifyOpts, ResourceUri, SessionContext,
    verify_chain,
};
use thiserror::Error;
pub use types::{
    JsonRpcError, JsonRpcErrorResponse, JsonRpcRequest, JsonRpcResponse, MESSAGING_MESSAGE_METHOD,
    MessagingNotification,
};
pub use websocket_senders::{WebSocketReceiver, WebSocketSender, WebSocketSenders};

/// JSON-RPC application error code for an authorization denial. Shared so a
/// caller can distinguish "denied" from "failed" without string-matching.
pub const PERMISSION_DENIED_CODE: i32 = -32010;

#[derive(Error, Debug)]
pub enum RpcError {
    #[error("Method not found: {0}")]
    MethodNotFound(String),
    #[error("Invalid parameters: {0}")]
    InvalidParams(String),
    #[error("Internal error: {0}")]
    InternalError(String),
    #[error("{1}")]
    Custom(i32, String, Option<Value>),
}

impl RpcError {
    #[must_use]
    pub const fn code(&self) -> i32 {
        match self {
            Self::MethodNotFound(_) => -32601,
            Self::InvalidParams(_) => -32602,
            Self::InternalError(_) => -32603,
            Self::Custom(code, _, _) => *code,
        }
    }

    #[must_use]
    pub fn data(&self) -> Option<Value> {
        match self {
            Self::Custom(_, _, data) => data.clone(),
            _ => None,
        }
    }
}

pub type RpcResult<T> = result::Result<T, RpcError>;
