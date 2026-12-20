#![cfg(target_arch = "wasm32")]
//! The `wit-bindgen` implementation of the traits. Every call here is
//! synchronous at the ABI, so every future returned is already complete --
//! see `block_on`.
//!
//! Calls `syneroym-wit-interfaces`'s pre-generated import bindings directly
//! rather than regenerating them here, and every app's own `generate!` must
//! do the same (remap these three interfaces onto this crate's `guest`
//! bindings via wit-bindgen's `with:` option, `generate` only its own
//! export-side interfaces) -- a *second* `generate!` pass over the same
//! import interfaces, linked into the same component, fails to encode
//! (confirmed against the real toolchain: `wasm-component-ld` cannot
//! reconcile two independent copies of the same imports into one
//! component-type section).

use core::fmt;

use syneroym_wit_interfaces::{
    app_config::syneroym::app_config::app_config as cfg,
    blob_store::syneroym::blob_store::blob_store as bs,
    conversation::syneroym::conversation::conversation as conv,
    data_layer::syneroym::data_layer::store as dl,
    events::syneroym::events::events as evt,
    http_guest::syneroym::http::{websocket as ws, websocket_types as wst},
    invocation::syneroym::invocation::invocation as inv,
    messaging::syneroym::messaging::host_api as msg,
    proxy::syneroym::proxy::{proxy as px, queued as qd},
    signing::syneroym::signing::{deposit_proofs as dp, revocations as rv, signing as sgn},
    translation::syneroym::translation::translation as tr,
    vault::syneroym::vault::vault as vlt,
};

use crate::{
    AppAppConfig, AppBlobReader, AppBlobStore, AppBlobWriter, AppConversation, AppDataLayer,
    AppDepositProofs, AppEvents, AppInvocation, AppMessaging, AppProxy, AppQueued, AppRevocations,
    AppSigning, AppTranslation, AppVault, AppWebSocket,
    types::{
        app_config::ConfigError,
        blob_store::BlobError,
        conversation::{ChangePage, ConversationError, ExportChunk, Message, Transcript},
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
    },
};

/// The app's handle to the host in the WASM build. Zero-sized: the component
/// model already binds the imports.
#[derive(Debug, Clone, Copy, Default)]
pub struct GuestHost;

impl AppDataLayer for GuestHost {
    async fn create_collection(&self, schema: CollectionSchema) -> Result<(), DataLayerError> {
        dl::create_collection(&schema)
    }

    async fn drop_collection(&self, name: String) -> Result<(), DataLayerError> {
        dl::drop_collection(&name)
    }

    async fn put(&self, collection: String, value: RecordWriteValue) -> Result<(), DataLayerError> {
        dl::put(&collection, &value)
    }

    async fn patch(
        &self,
        collection: String,
        id: String,
        patch_json: Vec<u8>,
    ) -> Result<(), DataLayerError> {
        dl::patch(&collection, &id, &patch_json)
    }

    async fn get(
        &self,
        collection: String,
        id: String,
    ) -> Result<Option<RecordReadValue>, DataLayerError> {
        dl::get(&collection, &id)
    }

    async fn query(
        &self,
        collection: String,
        opts: QueryOptions,
    ) -> Result<QueryResult, DataLayerError> {
        dl::query(&collection, &opts)
    }

    async fn query_ranked(
        &self,
        collection: String,
        opts: RankedOptions,
    ) -> Result<Vec<RankedRecord>, DataLayerError> {
        dl::query_ranked(&collection, &opts)
    }

    async fn aggregate(
        &self,
        collection: String,
        pipeline: String,
    ) -> Result<RawQueryResult, DataLayerError> {
        dl::aggregate(&collection, &pipeline)
    }

    async fn delete(&self, collection: String, id: String) -> Result<(), DataLayerError> {
        dl::delete(&collection, &id)
    }

    async fn delete_many(&self, collection: String, filter: String) -> Result<u64, DataLayerError> {
        dl::delete_many(&collection, &filter)
    }

    async fn batch_mutate(
        &self,
        collection: String,
        mutations: Vec<Mutation>,
    ) -> Result<(), DataLayerError> {
        dl::batch_mutate(&collection, &mutations)
    }

    async fn create(
        &self,
        collection: String,
        values: Vec<RecordWriteValue>,
    ) -> Result<Option<String>, DataLayerError> {
        dl::create(&collection, &values)
    }

    async fn execute_ddl(&self, sql: String) -> Result<(), DataLayerError> {
        dl::execute_ddl(&sql)
    }

    async fn query_raw(
        &self,
        sql: String,
        params: Vec<SqlValue>,
    ) -> Result<RawQueryResult, DataLayerError> {
        dl::query_raw(&sql, &params)
    }

    async fn check_access(
        &self,
        collection: String,
        id: String,
        operation: String,
    ) -> Result<bool, DataLayerError> {
        dl::check_access(&collection, &id, &operation)
    }
}

impl AppBlobStore for GuestHost {
    type Writer = GuestBlobWriter;
    type Reader = GuestBlobReader;

    async fn put_blob(&self, data: Vec<u8>) -> Result<String, BlobError> {
        bs::put_blob(&data)
    }

    async fn get_blob(&self, hash: String) -> Result<Vec<u8>, BlobError> {
        bs::get_blob(&hash)
    }

    async fn open_upload(&self) -> Result<GuestBlobWriter, BlobError> {
        bs::open_upload().map(GuestBlobWriter)
    }

    async fn open_download(&self, hash: String, offset: u64) -> Result<GuestBlobReader, BlobError> {
        bs::open_download(&hash, offset).map(GuestBlobReader)
    }

    async fn delete_blob(&self, hash: String) -> Result<(), BlobError> {
        bs::delete_blob(&hash)
    }

    async fn signed_url(&self, hash: String, ttl_secs: u32) -> Result<String, BlobError> {
        bs::signed_url(&hash, ttl_secs)
    }
}

pub struct GuestBlobWriter(bs::BlobWriter);

/// Hand-written: the generated `bs::BlobWriter` resource handle has no
/// `Debug` impl of its own.
impl fmt::Debug for GuestBlobWriter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GuestBlobWriter").finish_non_exhaustive()
    }
}

impl AppBlobWriter for GuestBlobWriter {
    async fn write(&mut self, chunk: Vec<u8>) -> Result<(), BlobError> {
        self.0.write(&chunk)
    }

    async fn finish(self) -> Result<String, BlobError> {
        self.0.finish() // `self` dropped here: no second call possible
    }

    async fn abort(self) {
        self.0.abort();
    }
}

pub struct GuestBlobReader(bs::BlobReader);

/// Hand-written: the generated `bs::BlobReader` resource handle has no
/// `Debug` impl of its own.
impl fmt::Debug for GuestBlobReader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GuestBlobReader").finish_non_exhaustive()
    }
}

impl AppBlobReader for GuestBlobReader {
    async fn read(&mut self, max_bytes: u32) -> Result<Vec<u8>, BlobError> {
        self.0.read(max_bytes)
    }
}

impl AppMessaging for GuestHost {
    async fn publish(&self, topic: String, payload: Vec<u8>) -> Result<(), MessagingError> {
        msg::publish(&topic, &payload)
    }

    async fn subscribe(&self, topic: String) -> Result<(), MessagingError> {
        msg::subscribe(&topic)
    }

    async fn unsubscribe(&self, topic: String) -> Result<(), MessagingError> {
        msg::unsubscribe(&topic)
    }
}

impl AppConversation for GuestHost {
    async fn open_direct(&self, peer_address: String) -> Result<String, ConversationError> {
        conv::open_direct(&peer_address)
    }

    async fn conversations(
        &self,
    ) -> Result<Vec<crate::types::conversation::ConversationSummary>, ConversationError> {
        conv::conversations()
    }

    async fn send(
        &self,
        conversation: String,
        content_type: String,
        languages: Vec<String>,
        body: Vec<u8>,
    ) -> Result<String, ConversationError> {
        conv::send(&conversation, &content_type, &languages, &body)
    }

    async fn history(
        &self,
        conversation: String,
        limit: u32,
        cursor: Option<String>,
    ) -> Result<crate::types::conversation::HistoryPage, ConversationError> {
        conv::history(&conversation, limit, cursor.as_deref())
    }

    async fn delivery_status(
        &self,
        message: String,
    ) -> Result<crate::types::conversation::DeliveryState, ConversationError> {
        conv::delivery_status(&message)
    }

    async fn outbox(&self) -> Result<Vec<Message>, ConversationError> {
        conv::outbox()
    }

    async fn retry(&self, message: String) -> Result<(), ConversationError> {
        conv::retry(&message)
    }

    async fn create_group(&self) -> Result<String, ConversationError> {
        conv::create_group()
    }

    async fn add_member(
        &self,
        conversation: String,
        member_address: String,
    ) -> Result<(), ConversationError> {
        conv::add_member(&conversation, &member_address)
    }

    async fn remove_member(
        &self,
        conversation: String,
        member_address: String,
    ) -> Result<(), ConversationError> {
        conv::remove_member(&conversation, &member_address)
    }

    async fn members(&self, conversation: String) -> Result<Vec<String>, ConversationError> {
        conv::members(&conversation)
    }

    async fn sync_now(&self, conversation: String) -> Result<(), ConversationError> {
        conv::sync_now(&conversation)
    }

    async fn group_info(
        &self,
        conversation: String,
    ) -> Result<crate::types::conversation::GroupInfo, ConversationError> {
        conv::get_group_info(&conversation)
    }

    async fn get_message(&self, message: String) -> Result<Message, ConversationError> {
        conv::get_message(&message)
    }

    async fn delete_message(
        &self,
        message: String,
        ask_others: bool,
    ) -> Result<(), ConversationError> {
        conv::delete_message(&message, ask_others)
    }

    async fn readmit(
        &self,
        conversation: String,
        reasons: Vec<String>,
    ) -> Result<u32, ConversationError> {
        conv::readmit(&conversation, &reasons)
    }

    async fn changes(
        &self,
        conversation: String,
        after_seq: u64,
        limit: u32,
    ) -> Result<ChangePage, ConversationError> {
        conv::changes(&conversation, after_seq, limit)
    }

    async fn search(
        &self,
        query: String,
        conversation: Option<String>,
        limit: u32,
    ) -> Result<Vec<Message>, ConversationError> {
        conv::search(&query, conversation.as_deref(), limit)
    }

    async fn set_group_name(
        &self,
        conversation: String,
        name: String,
    ) -> Result<(), ConversationError> {
        conv::set_group_name(&conversation, &name)
    }

    async fn transcript_digest(
        &self,
        conversation: String,
    ) -> Result<Transcript, ConversationError> {
        conv::transcript_digest(&conversation)
    }

    async fn export_history(
        &self,
        cursor: Option<String>,
    ) -> Result<ExportChunk, ConversationError> {
        conv::export_history(cursor.as_deref())
    }

    async fn import_history(&self, data: Vec<u8>) -> Result<u32, ConversationError> {
        conv::import_history(&data)
    }
}

impl AppProxy for GuestHost {
    async fn call(
        &self,
        target: CallTarget,
        interface: String,
        method: String,
        params: String,
        options: Option<CallOptions>,
    ) -> Result<String, ProxyError> {
        px::call(&target, &interface, &method, &params, options.as_ref())
    }

    async fn call_all(
        &self,
        calls: Vec<CallRequest>,
    ) -> Result<Vec<Result<String, ProxyError>>, ProxyError> {
        px::call_all(&calls)
    }

    async fn enqueue(
        &self,
        target: CallTarget,
        interface: String,
        method: String,
        params: String,
        options: Option<CallOptions>,
    ) -> Result<(), ProxyError> {
        px::enqueue(&target, &interface, &method, &params, options.as_ref())
    }
}

impl AppAppConfig for GuestHost {
    async fn get(&self, key: String) -> Result<Option<String>, ConfigError> {
        cfg::get(&key)
    }

    async fn get_section(&self, prefix: String) -> Result<Vec<(String, String)>, ConfigError> {
        cfg::get_section(&prefix)
    }
}

impl AppVault for GuestHost {
    async fn reveal(&self, key: String) -> Result<Vec<u8>, VaultError> {
        vlt::reveal(&key)
    }
}

impl AppInvocation for GuestHost {
    async fn caller(&self) -> CallerOrigin {
        inv::caller()
    }

    async fn delivery(&self) -> Option<DeliveryInfo> {
        inv::delivery()
    }

    async fn service_id(&self) -> String {
        inv::service_id()
    }
}

impl AppQueued for GuestHost {
    async fn enqueue_tracked(
        &self,
        target: CallTarget,
        interface: String,
        method: String,
        params: String,
        options: Option<CallOptions>,
        queue: QueueOptions,
    ) -> Result<(), ProxyError> {
        qd::enqueue_tracked(&target, &interface, &method, &params, options.as_ref(), queue)
    }

    async fn queued_status(
        &self,
        idempotency_key: String,
    ) -> Result<Option<CallStatus>, ProxyError> {
        qd::queued_status(&idempotency_key)
    }
}

impl AppSigning for GuestHost {
    async fn sign_record(
        &self,
        draft: RecordDraft,
        as_principal: Principal,
    ) -> Result<String, SigningError> {
        sgn::sign_record(&draft, &as_principal)
    }

    async fn fresh_salts(&self, count: u32) -> Result<Vec<Vec<u8>>, SigningError> {
        sgn::fresh_salts(count)
    }

    async fn signing_identity(&self) -> Result<SigningIdentity, SigningError> {
        sgn::identity()
    }
}

impl AppRevocations for GuestHost {
    async fn revoked_keys(&self, master: String) -> Result<AnchorRevocations, RevocationReadError> {
        rv::revoked_keys(&master)
    }
}

impl AppDepositProofs for GuestHost {
    async fn check_deposit_proof(
        &self,
        proof: String,
        interface_name: String,
    ) -> Result<CheckedDeposit, String> {
        dp::check(&proof, &interface_name)
    }
}

fn frame_kind_out(kind: FrameKind) -> wst::FrameKind {
    match kind {
        FrameKind::Text => wst::FrameKind::Text,
        FrameKind::Binary => wst::FrameKind::Binary,
    }
}

impl AppWebSocket for GuestHost {
    async fn send(&self, conn: String, frame: Vec<u8>, kind: FrameKind) -> Result<(), String> {
        ws::send(&conn, &frame, frame_kind_out(kind))
    }
}

impl AppEvents for GuestHost {
    async fn record_event(
        &self,
        kind: String,
        subject: String,
        item: Option<String>,
    ) -> Result<String, EventsError> {
        evt::record(&kind, &subject, item.as_deref())
    }

    async fn read_events(
        &self,
        after: Option<String>,
        limit: u32,
    ) -> Result<ReadResult, EventsError> {
        evt::read(after.as_deref(), limit)
    }
}

impl AppTranslation for GuestHost {
    async fn supported_targets(&self) -> Vec<String> {
        tr::supported_targets()
    }

    async fn detect_language(&self, text: String) -> Result<Vec<Detected>, TranslationError> {
        tr::detect_language(&text)
    }

    async fn translate(
        &self,
        text: String,
        source_lang: Option<String>,
        target_lang: String,
    ) -> Result<Translated, TranslationError> {
        tr::translate(&text, source_lang.as_deref(), &target_lang)
    }
}

/// Drives an already-complete future to its value.
///
/// Correct only because every future this crate's guest implementations
/// return is complete on first poll: each wraps one synchronous component-
/// model call. A `Pending` here means an app awaited something that is not a
/// host call, which the WASM build cannot support -- so it panics loudly
/// rather than spinning.
pub fn block_on<F: core::future::Future>(fut: F) -> F::Output {
    use core::{pin::pin, task::Poll};
    let waker = core::task::Waker::noop();
    match pin!(fut).poll(&mut core::task::Context::from_waker(waker)) {
        Poll::Ready(v) => v,
        // Asserts an invariant this crate's own guest impls guarantee
        // (every returned future is complete on first poll), not a
        // reachable runtime error -- see the doc comment above.
        #[allow(clippy::panic)]
        Poll::Pending => panic!(
            "guest future pended: the WASM build can only await host calls, which never pend"
        ),
    }
}
