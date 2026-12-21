#![cfg_attr(target_arch = "wasm32", allow(clippy::future_not_send))]
//! One trait per host interface. Two implementations: `guest` (this crate,
//! `wasm32` only) over `wit-bindgen` bindings, and `syneroym-app-host-native`
//! over the substrate's own host-capability implementations. An app is
//! written once against these traits and built both ways.
//!
//! **Every app's own `generate!` must remap `data-layer`/`blob-store`/
//! `messaging`'s import interfaces onto this crate's `guest` bindings**
//! (wit-bindgen's `with: { "...": syneroym_app_host::guest::wit_bindings... }`
//! -- see `guest.rs`'s own doc comment) rather than regenerating them. A
//! *second* `generate!` pass over the same import interfaces, linked into
//! the same wasm32 component, fails to encode: confirmed against the real
//! toolchain, not by inspection -- `wasm-component-ld` cannot reconcile two
//! independent copies of the same imports into one component-type section.

use core::future::Future;

#[cfg(target_arch = "wasm32")]
pub mod guest;
pub mod types;

use types::{
    app_config::ConfigError,
    blob_store::BlobError,
    conversation::{
        Admission, ChangePage, ConversationError, ConversationSummary, DeliveryState, ExportChunk,
        GroupInfo, HistoryPage, Message, Transcript,
    },
    data_layer::*,
    deposit_proofs::CheckedDeposit,
    events::{EventsError, ReadResult},
    http::FrameKind,
    invocation::{CallerOrigin, DeliveryInfo},
    messaging::MessagingError,
    proxy::{CallOptions, CallRequest, CallTarget, ProxyError},
    queued::{CallStatus, QueueOptions},
    revocations::{AnchorRevocations, RevocationReadError},
    signing::{Principal, RecordDraft, SigningError, SigningIdentity},
    translation::{Detected, Translated, TranslationError},
    vault::VaultError,
};

/// Everything an app may reach. One bound for an app to be generic over.
pub trait AppHost:
    AppDataLayer
    + AppBlobStore
    + AppMessaging
    + AppConversation
    + AppProxy
    + AppAppConfig
    + AppVault
    + AppSigning
    + AppRevocations
    + AppDepositProofs
    + AppQueued
    + AppInvocation
    + AppWebSocket
    + AppEvents
    + AppTranslation
    + Send
    + Sync
{
}
impl<T> AppHost for T where
    T: AppDataLayer
        + AppBlobStore
        + AppMessaging
        + AppConversation
        + AppProxy
        + AppAppConfig
        + AppVault
        + AppSigning
        + AppRevocations
        + AppDepositProofs
        + AppQueued
        + AppInvocation
        + AppWebSocket
        + AppEvents
        + AppTranslation
        + Send
        + Sync
{
}

/// Mirrors `syneroym:proxy/proxy@0.1.0`, function for function. `saga` is
/// deliberately absent: no consumer drives a multi-service workflow, and
/// an untested trait is worse than a missing one.
pub trait AppProxy {
    fn call(
        &self,
        target: CallTarget,
        interface: String,
        method: String,
        params: String,
        options: Option<CallOptions>,
    ) -> impl Future<Output = Result<String, ProxyError>> + Send;

    fn call_all(
        &self,
        calls: Vec<CallRequest>,
    ) -> impl Future<Output = Result<Vec<Result<String, ProxyError>>, ProxyError>> + Send;

    fn enqueue(
        &self,
        target: CallTarget,
        interface: String,
        method: String,
        params: String,
        options: Option<CallOptions>,
    ) -> impl Future<Output = Result<(), ProxyError>> + Send;
}

/// Mirrors `syneroym:app-config/app-config@0.1.0`.
pub trait AppAppConfig {
    fn get(&self, key: String) -> impl Future<Output = Result<Option<String>, ConfigError>> + Send;
    fn get_section(
        &self,
        prefix: String,
    ) -> impl Future<Output = Result<Vec<(String, String)>, ConfigError>> + Send;
}

/// Mirrors `syneroym:vault/vault@0.1.0`. One function, and it stays one:
/// `reveal` must never be used to hand a signing key to an app.
pub trait AppVault {
    fn reveal(&self, key: String) -> impl Future<Output = Result<Vec<u8>, VaultError>> + Send;
}

/// Mirrors `syneroym:signing/signing@0.1.0`, function for function.
pub trait AppSigning {
    fn sign_record(
        &self,
        draft: RecordDraft,
        as_principal: Principal,
    ) -> impl Future<Output = Result<String, SigningError>> + Send;

    fn fresh_salts(
        &self,
        count: u32,
    ) -> impl Future<Output = Result<Vec<Vec<u8>>, SigningError>> + Send;

    fn signing_identity(
        &self,
    ) -> impl Future<Output = Result<SigningIdentity, SigningError>> + Send;
}

/// Mirrors `syneroym:signing/revocations@0.1.0`.
pub trait AppRevocations {
    fn revoked_keys(
        &self,
        master: String,
    ) -> impl Future<Output = Result<AnchorRevocations, RevocationReadError>> + Send;
}

/// Mirrors `syneroym:signing/deposit-proofs@0.1.0`.
pub trait AppDepositProofs {
    fn check_deposit_proof(
        &self,
        proof: String,
        interface_name: String,
    ) -> impl Future<Output = Result<CheckedDeposit, String>> + Send;
}

/// Mirrors `syneroym:invocation/invocation@0.1.0`. One function, and the
/// only host surface outside inbound HTTP that says anything about who is
/// calling: a sibling's proxy call and an unauthenticated inbound stream
/// otherwise reach a component with the identical synthesized caller.
pub trait AppInvocation {
    fn caller(&self) -> impl Future<Output = CallerOrigin> + Send;
    /// Where and when a mailbox stored the message that carried this call,
    /// or `None` for every other call.
    fn delivery(&self) -> impl Future<Output = Option<DeliveryInfo>> + Send;
    /// The member master DID of the service this guest runs as. A fact the
    /// node owns, so a guest can name its own address without storing it.
    fn service_id(&self) -> impl Future<Output = String> + Send;
}

/// Mirrors `syneroym:proxy/queued@0.1.0`.
pub trait AppQueued {
    fn enqueue_tracked(
        &self,
        target: CallTarget,
        interface: String,
        method: String,
        params: String,
        options: Option<CallOptions>,
        queue: QueueOptions,
    ) -> impl Future<Output = Result<(), ProxyError>> + Send;

    fn queued_status(
        &self,
        idempotency_key: String,
    ) -> impl Future<Output = Result<Option<CallStatus>, ProxyError>> + Send;
}

/// Mirrors `syneroym:http/websocket@0.1.0` -- the *outbound* half of the
/// WebSocket surface (the app pushing a frame to a live connection).
pub trait AppWebSocket {
    fn send(
        &self,
        conn: String,
        frame: Vec<u8>,
        kind: FrameKind,
    ) -> impl Future<Output = Result<(), String>> + Send;
}

/// Mirrors `syneroym:events/events@0.1.0`.
pub trait AppEvents {
    fn record_event(
        &self,
        kind: String,
        subject: String,
        item: Option<String>,
    ) -> impl Future<Output = Result<String, EventsError>> + Send;
    fn read_events(
        &self,
        after: Option<String>,
        limit: u32,
    ) -> impl Future<Output = Result<ReadResult, EventsError>> + Send;
}

/// Mirrors `syneroym:translation/translation@0.1.0`.
pub trait AppTranslation {
    fn supported_targets(&self) -> impl Future<Output = Vec<String>> + Send;
    fn detect_language(
        &self,
        text: String,
    ) -> impl Future<Output = Result<Vec<Detected>, TranslationError>> + Send;
    fn translate(
        &self,
        text: String,
        source_lang: Option<String>,
        target_lang: String,
    ) -> impl Future<Output = Result<Translated, TranslationError>> + Send;
}

/// Mirrors `syneroym:data-layer/store@0.1.0`, function for function.
pub trait AppDataLayer {
    fn create_collection(
        &self,
        schema: CollectionSchema,
    ) -> impl Future<Output = Result<(), DataLayerError>> + Send;

    fn drop_collection(
        &self,
        name: String,
    ) -> impl Future<Output = Result<(), DataLayerError>> + Send;

    fn put(
        &self,
        collection: String,
        value: RecordWriteValue,
    ) -> impl Future<Output = Result<(), DataLayerError>> + Send;

    fn patch(
        &self,
        collection: String,
        id: String,
        patch_json: Vec<u8>,
    ) -> impl Future<Output = Result<(), DataLayerError>> + Send;

    fn get(
        &self,
        collection: String,
        id: String,
    ) -> impl Future<Output = Result<Option<RecordReadValue>, DataLayerError>> + Send;

    fn query(
        &self,
        collection: String,
        opts: QueryOptions,
    ) -> impl Future<Output = Result<QueryResult, DataLayerError>> + Send;

    fn query_ranked(
        &self,
        collection: String,
        opts: RankedOptions,
    ) -> impl Future<Output = Result<Vec<RankedRecord>, DataLayerError>> + Send;

    fn aggregate(
        &self,
        collection: String,
        pipeline: String,
    ) -> impl Future<Output = Result<RawQueryResult, DataLayerError>> + Send;

    fn delete(
        &self,
        collection: String,
        id: String,
    ) -> impl Future<Output = Result<(), DataLayerError>> + Send;

    fn delete_many(
        &self,
        collection: String,
        filter: String,
    ) -> impl Future<Output = Result<u64, DataLayerError>> + Send;

    fn batch_mutate(
        &self,
        collection: String,
        mutations: Vec<Mutation>,
    ) -> impl Future<Output = Result<(), DataLayerError>> + Send;

    fn create(
        &self,
        collection: String,
        values: Vec<RecordWriteValue>,
    ) -> impl Future<Output = Result<Option<String>, DataLayerError>> + Send;

    fn execute_ddl(&self, sql: String) -> impl Future<Output = Result<(), DataLayerError>> + Send;

    fn query_raw(
        &self,
        sql: String,
        params: Vec<SqlValue>,
    ) -> impl Future<Output = Result<RawQueryResult, DataLayerError>> + Send;

    fn check_access(
        &self,
        collection: String,
        id: String,
        operation: String,
    ) -> impl Future<Output = Result<bool, DataLayerError>> + Send;
}

/// Mirrors `syneroym:blob-store/blob-store@0.1.0`. The two resources become
/// associated types: a guest holds a wit-bindgen handle, the native shim
/// holds a `ResourceTable` index plus a handle back to its host.
pub trait AppBlobStore {
    type Writer: AppBlobWriter;
    type Reader: AppBlobReader;

    fn put_blob(&self, data: Vec<u8>) -> impl Future<Output = Result<String, BlobError>> + Send;

    fn get_blob(&self, hash: String) -> impl Future<Output = Result<Vec<u8>, BlobError>> + Send;

    fn open_upload(&self) -> impl Future<Output = Result<Self::Writer, BlobError>> + Send;

    fn open_download(
        &self,
        hash: String,
        offset: u64,
    ) -> impl Future<Output = Result<Self::Reader, BlobError>> + Send;

    fn delete_blob(&self, hash: String) -> impl Future<Output = Result<(), BlobError>> + Send;

    fn signed_url(
        &self,
        hash: String,
        ttl_secs: u32,
    ) -> impl Future<Output = Result<String, BlobError>> + Send;
}

pub trait AppBlobWriter: Send {
    fn write(&mut self, chunk: Vec<u8>) -> impl Future<Output = Result<(), BlobError>> + Send;
    /// Consumes the writer: a finished upload cannot be written to again on
    /// either build (the host deletes its table entry; the guest's handle is
    /// dropped here rather than left dangling).
    fn finish(self) -> impl Future<Output = Result<String, BlobError>> + Send;
    fn abort(self) -> impl Future<Output = ()> + Send;
}

pub trait AppBlobReader: Send {
    fn read(&mut self, max_bytes: u32) -> impl Future<Output = Result<Vec<u8>, BlobError>> + Send;
}

/// Mirrors `syneroym:messaging/host-api@0.1.0`, minus
/// `register-stream-protocol`, whose only implementation registers a WASM
/// endpoint and so has no native counterpart.
pub trait AppMessaging {
    fn publish(
        &self,
        topic: String,
        payload: Vec<u8>,
    ) -> impl Future<Output = Result<(), MessagingError>> + Send;
    fn subscribe(&self, topic: String) -> impl Future<Output = Result<(), MessagingError>> + Send;
    fn unsubscribe(&self, topic: String)
    -> impl Future<Output = Result<(), MessagingError>> + Send;
}

/// The host -> app direction. The WASM build's equivalent is the exported
/// `syneroym:messaging/guest-api@0.1.0#handle-message`.
///
/// Defined here, not in the native shim crate: it is part of the app-facing
/// contract (it is how an app *receives*), and the fixture must not depend
/// on the shim crate. `syneroym-app-host-native` re-exports it. `async_trait`
/// rather than an `impl Future` return because this one is used as
/// `dyn MessageSink`.
#[async_trait::async_trait]
pub trait MessageSink: Send + Sync + core::fmt::Debug {
    async fn handle_message(&self, topic: String, payload: Vec<u8>) -> Result<(), String>;
}

/// Mirrors `syneroym:conversation/conversation@0.1.0`, function for
/// function.
pub trait AppConversation {
    fn open_direct(
        &self,
        peer_address: String,
    ) -> impl Future<Output = Result<String, ConversationError>> + Send;
    fn conversations(
        &self,
    ) -> impl Future<Output = Result<Vec<ConversationSummary>, ConversationError>> + Send;
    fn send(
        &self,
        conversation: String,
        content_type: String,
        languages: Vec<String>,
        body: Vec<u8>,
    ) -> impl Future<Output = Result<String, ConversationError>> + Send;
    fn history(
        &self,
        conversation: String,
        limit: u32,
        cursor: Option<String>,
    ) -> impl Future<Output = Result<HistoryPage, ConversationError>> + Send;
    fn delivery_status(
        &self,
        message: String,
    ) -> impl Future<Output = Result<DeliveryState, ConversationError>> + Send;
    fn outbox(&self) -> impl Future<Output = Result<Vec<Message>, ConversationError>> + Send;
    fn retry(&self, message: String) -> impl Future<Output = Result<(), ConversationError>> + Send;
    fn create_group(&self) -> impl Future<Output = Result<String, ConversationError>> + Send;
    fn add_member(
        &self,
        conversation: String,
        member_address: String,
    ) -> impl Future<Output = Result<(), ConversationError>> + Send;
    fn remove_member(
        &self,
        conversation: String,
        member_address: String,
    ) -> impl Future<Output = Result<(), ConversationError>> + Send;
    fn members(
        &self,
        conversation: String,
    ) -> impl Future<Output = Result<Vec<String>, ConversationError>> + Send;
    fn sync_now(
        &self,
        conversation: String,
    ) -> impl Future<Output = Result<(), ConversationError>> + Send;
    fn group_info(
        &self,
        conversation: String,
    ) -> impl Future<Output = Result<GroupInfo, ConversationError>> + Send;
    fn get_message(
        &self,
        message: String,
    ) -> impl Future<Output = Result<Message, ConversationError>> + Send;
    fn delete_message(
        &self,
        message: String,
        ask_others: bool,
    ) -> impl Future<Output = Result<(), ConversationError>> + Send;
    fn readmit(
        &self,
        conversation: String,
        reasons: Vec<String>,
    ) -> impl Future<Output = Result<u32, ConversationError>> + Send;
    fn changes(
        &self,
        conversation: String,
        after_seq: u64,
        limit: u32,
    ) -> impl Future<Output = Result<ChangePage, ConversationError>> + Send;
    fn search(
        &self,
        query: String,
        conversation: Option<String>,
        limit: u32,
    ) -> impl Future<Output = Result<Vec<Message>, ConversationError>> + Send;
    fn set_group_name(
        &self,
        conversation: String,
        name: String,
    ) -> impl Future<Output = Result<(), ConversationError>> + Send;
    fn transcript_digest(
        &self,
        conversation: String,
    ) -> impl Future<Output = Result<Transcript, ConversationError>> + Send;
    fn export_history(
        &self,
        cursor: Option<String>,
    ) -> impl Future<Output = Result<ExportChunk, ConversationError>> + Send;
    fn import_history(
        &self,
        data: Vec<u8>,
    ) -> impl Future<Output = Result<u32, ConversationError>> + Send;
}

/// The host -> app direction for conversations.
/// `MessageSink`'s shape, for the same reason: part of the app-facing
/// contract, and used as `dyn`.
#[async_trait::async_trait]
pub trait ConversationSink: Send + Sync + core::fmt::Debug {
    async fn on_message(&self, msg: Message) -> Result<Admission, String>;
    async fn on_delivery_state(&self, message: String, state: DeliveryState) -> Result<(), String>;
}
