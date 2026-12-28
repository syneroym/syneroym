//! Shared test host stub for unit and integration testing of Roym services.

use std::{
    collections::{HashMap, VecDeque},
    fmt,
    ops::Deref,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

use syneroym_app_host::{
    AppDepositProofs, AppInvocation, AppProxy, AppQueued, AppRevocations, AppSigning,
    types::{
        data_layer::{DataLayerError, QueryOptions, QueryResult, RankedOptions, RankedRecord},
        deposit_proofs::CheckedDeposit,
        events::{Event, EventsError, ReadResult},
        invocation::{CallerOrigin, DeliveryInfo},
        proxy::{CallOptions, CallRequest, CallTarget, ProxyError},
        queued::{CallStatus, QueueOptions},
        revocations::{AnchorRevocations, RevocationReadError},
        signing::{Principal, RecordDraft, SigningError, SigningIdentity},
    },
};
use syneroym_signed_record::disclosure;

mod aggregate;
pub mod data_layer;
pub mod deal;
pub mod sd;
pub mod stubs;
#[cfg(test)]
mod tests;

pub use stubs::{DummyReader, DummyWriter};

/// One `enqueue_tracked` as the test host received it.
#[derive(Debug, Clone)]
pub struct RecordedTrackedCall {
    pub target: CallTarget,
    pub interface: String,
    pub method: String,
    pub params: String,
    pub options: Option<CallOptions>,
    pub queue: QueueOptions,
}

#[derive(Debug, Clone)]
pub struct RecordedCall {
    pub target: CallTarget,
    pub interface: String,
    pub method: String,
    pub params: String,
    pub options: Option<CallOptions>,
}

/// Which host call a test observed: one plain `call`, or one `call_all`
/// with this many requests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostCallKind {
    Single,
    Batch(usize),
}

/// One host call in order, with every request it carried.
#[derive(Debug, Clone)]
pub struct LoggedHostCall {
    pub kind: HostCallKind,
    pub calls: Vec<RecordedCall>,
}

type SignerFn =
    Box<dyn Fn(RecordDraft, Principal, u64) -> Result<String, SigningError> + Send + Sync>;
type DepositProofCheckFn = Box<dyn Fn(&str, &str) -> Result<CheckedDeposit, String> + Send + Sync>;
type CallHandler = Arc<dyn Fn(String) -> Result<String, ProxyError> + Send + Sync>;

/// In-memory `AppHost` test implementation with storage and fault injection.
#[derive(Clone, Default)]
pub struct TestHost {
    pub(crate) inner: Arc<TestHostInner>,
}

impl Deref for TestHost {
    type Target = TestHostInner;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

#[derive(Default)]
pub struct TestHostInner {
    pub(crate) storage: Mutex<HashMap<String, HashMap<String, Vec<u8>>>>,
    pub(crate) signing_id: Mutex<Option<SigningIdentity>>,
    pub(crate) caller_origin: Mutex<Option<CallerOrigin>>,
    pub(crate) service_id: Mutex<Option<String>>,
    pub(crate) delivery: Mutex<Option<DeliveryInfo>>,
    pub(crate) tracked_calls: Mutex<Vec<RecordedTrackedCall>>,
    pub(crate) queued_statuses: Mutex<HashMap<String, Option<CallStatus>>>,
    pub(crate) query_pages: Mutex<VecDeque<QueryResult>>,
    pub(crate) queries: Mutex<Vec<(String, QueryOptions)>>,
    pub(crate) ranked_pages: Mutex<VecDeque<Vec<RankedRecord>>>,
    pub(crate) ranked_queries: Mutex<Vec<(String, RankedOptions)>>,
    pub(crate) reads: Mutex<Vec<(String, String)>>,
    pub(crate) proxy_response: Mutex<Option<Result<String, ProxyError>>>,
    pub(crate) last_call: Mutex<Option<RecordedCall>>,
    pub(crate) call_log: Mutex<Vec<LoggedHostCall>>,
    pub(crate) fail_call_all: Mutex<Option<ProxyError>>,
    pub(crate) now_secs: Mutex<u64>,
    pub(crate) record_signer: Mutex<Option<SignerFn>>,
    pub(crate) crash_prefix: Mutex<Option<(String, String, usize)>>,
    pub(crate) is_crashed: Mutex<bool>,
    pub(crate) crashed_write_hit: Mutex<bool>,
    pub(crate) fail_prefix: Mutex<Option<(String, String)>>,
    pub(crate) failed_write_hit: Mutex<bool>,
    pub(crate) fail_read_prefix: Mutex<Option<(String, String)>>,
    pub(crate) fail_enqueue_key: Mutex<Option<String>>,
    pub(crate) call_handlers: Mutex<HashMap<(String, String), CallHandler>>,
    pub(crate) sent_cards: Mutex<Vec<String>>,
    pub(crate) salt_seed: Mutex<u64>,
    pub(crate) anchors: Mutex<HashMap<String, Result<AnchorRevocations, RevocationReadError>>>,
    pub(crate) anchor_reads: AtomicU64,
    pub(crate) deposit_proof_check: Mutex<Option<DepositProofCheckFn>>,
    pub(crate) salt_counter: AtomicU64,
    pub(crate) events: Mutex<Vec<Event>>,
    pub(crate) enqueue_advance_secs: Mutex<u64>,
    pub(crate) read_events_override: Mutex<Option<Result<ReadResult, EventsError>>>,
}

impl fmt::Debug for TestHostInner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TestHostInner")
            .field("storage", &self.storage)
            .field("signing_id", &self.signing_id)
            .field("caller_origin", &self.caller_origin)
            .field("queries", &self.queries)
            .field("last_call", &self.last_call)
            .field("now_secs", &self.now_secs)
            .finish()
    }
}

impl fmt::Debug for TestHost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.inner.fmt(f)
    }
}

/// Registers the `inbox.address` sibling handler on a test host, answering
/// this node's inbox routing id for a catalog `intent.set` that saves a want.
pub fn register_inbox_address(host: &TestHost, address: impl Into<String>) {
    let address = address.into();
    host.on_call("inbox", "inbox.address", move |_params: String| {
        Ok(serde_json::json!({ "address": address }).to_string())
    });
}

impl TestHost {
    pub fn set_storage_row<T: serde::Serialize>(&self, collection: &str, id: &str, val: &T) {
        let payload = serde_json::to_vec(val).expect("serialize value");
        self.storage
            .lock()
            .unwrap()
            .entry(collection.to_string())
            .or_default()
            .insert(id.to_string(), payload);
    }
    pub fn set_signing_id(&self, id: SigningIdentity) {
        *self.signing_id.lock().unwrap() = Some(id);
    }

    pub fn set_caller_origin(&self, origin: CallerOrigin) {
        *self.caller_origin.lock().unwrap() = Some(origin);
    }

    pub fn set_service_id(&self, service_id: impl Into<String>) {
        *self.service_id.lock().unwrap() = Some(service_id.into());
    }

    pub fn set_delivery(&self, delivery: Option<DeliveryInfo>) {
        *self.delivery.lock().unwrap() = delivery;
    }

    pub fn tracked_calls(&self) -> Vec<RecordedTrackedCall> {
        self.tracked_calls.lock().unwrap().clone()
    }

    pub fn set_queued_status(&self, key: impl Into<String>, status: Option<CallStatus>) {
        self.queued_statuses.lock().unwrap().insert(key.into(), status);
    }

    pub fn push_query_page(&self, page: QueryResult) {
        self.query_pages.lock().unwrap().push_back(page);
    }

    pub fn queries(&self) -> Vec<(String, QueryOptions)> {
        self.queries.lock().unwrap().clone()
    }

    pub fn push_ranked_page(&self, page: Vec<RankedRecord>) {
        self.ranked_pages.lock().unwrap().push_back(page);
    }

    pub fn ranked_queries(&self) -> Vec<(String, RankedOptions)> {
        self.ranked_queries.lock().unwrap().clone()
    }

    pub fn reads(&self) -> Vec<(String, String)> {
        self.reads.lock().unwrap().clone()
    }

    pub fn clear_reads(&self) {
        self.reads.lock().unwrap().clear();
    }

    pub fn last_call(&self) -> Option<RecordedCall> {
        self.last_call.lock().unwrap().clone()
    }

    pub fn call_log(&self) -> Vec<LoggedHostCall> {
        self.call_log.lock().unwrap().clone()
    }

    /// Makes the next `call_all` fail as a whole, then clears the fault.
    pub fn fail_call_all(&self, error: ProxyError) {
        *self.fail_call_all.lock().unwrap() = Some(error);
    }

    pub fn set_proxy_response(&self, res: Result<String, ProxyError>) {
        *self.proxy_response.lock().unwrap() = Some(res);
    }

    pub fn on_call<F>(&self, service: &str, method: &str, handler: F)
    where
        F: Fn(String) -> Result<String, ProxyError> + Send + Sync + 'static,
    {
        self.call_handlers
            .lock()
            .unwrap()
            .insert((service.to_string(), method.to_string()), Arc::new(handler));
    }

    pub fn set_record_signer<F>(&self, f: F)
    where
        F: Fn(RecordDraft, Principal, u64) -> Result<String, SigningError> + Send + Sync + 'static,
    {
        *self.record_signer.lock().unwrap() = Some(Box::new(f));
    }

    pub fn set_anchor(
        &self,
        master: impl Into<String>,
        result: Result<AnchorRevocations, RevocationReadError>,
    ) {
        self.anchors.lock().unwrap().insert(master.into(), result);
    }

    /// How many times a service asked for a master's revocation anchor.
    pub fn anchor_reads(&self) -> u64 {
        self.anchor_reads.load(Ordering::SeqCst)
    }

    pub fn set_deposit_proof_check<F>(&self, f: F)
    where
        F: Fn(&str, &str) -> Result<CheckedDeposit, String> + Send + Sync + 'static,
    {
        *self.deposit_proof_check.lock().unwrap() = Some(Box::new(f));
    }

    pub fn set_now(&self, secs: u64) {
        *self.now_secs.lock().unwrap() = secs;
    }

    /// Advances the test clock by this many seconds on each tracked enqueue.
    pub fn set_enqueue_advance_secs(&self, secs: u64) {
        *self.enqueue_advance_secs.lock().unwrap() = secs;
    }

    pub fn now(&self) -> u64 {
        *self.now_secs.lock().unwrap()
    }

    pub fn crash_on_write(&self, collection: impl Into<String>, key_prefix: impl Into<String>) {
        *self.crash_prefix.lock().unwrap() = Some((collection.into(), key_prefix.into(), 0));
    }

    pub fn crash_on_write_skip(
        &self,
        collection: impl Into<String>,
        key_prefix: impl Into<String>,
        skip: usize,
    ) {
        *self.crash_prefix.lock().unwrap() = Some((collection.into(), key_prefix.into(), skip));
    }

    pub fn restart(&self) {
        *self.is_crashed.lock().unwrap() = false;
        *self.crash_prefix.lock().unwrap() = None;
        *self.fail_prefix.lock().unwrap() = None;
        *self.fail_read_prefix.lock().unwrap() = None;
    }

    pub fn is_crashed(&self) -> bool {
        *self.is_crashed.lock().unwrap()
    }

    pub fn was_crashed_write_hit(&self) -> bool {
        *self.crashed_write_hit.lock().unwrap()
    }

    pub fn fail_write(&self, collection: impl Into<String>, key_prefix: impl Into<String>) {
        *self.fail_prefix.lock().unwrap() = Some((collection.into(), key_prefix.into()));
    }

    pub fn fail_read(&self, collection: impl Into<String>, key_prefix: impl Into<String>) {
        *self.fail_read_prefix.lock().unwrap() = Some((collection.into(), key_prefix.into()));
    }

    /// Makes `enqueue_tracked` refuse a call with this idempotency key once,
    /// so a caller's "the queue said no" path can be tested.
    pub fn fail_enqueue(&self, key: impl Into<String>) {
        *self.fail_enqueue_key.lock().unwrap() = Some(key.into());
    }

    pub fn was_failed_write_hit(&self) -> bool {
        *self.failed_write_hit.lock().unwrap()
    }

    pub fn sent_cards(&self) -> Vec<String> {
        self.sent_cards.lock().unwrap().clone()
    }

    pub fn push_event(&self, kind: impl Into<String>, subject: impl Into<String>) {
        let mut evts = self.events.lock().unwrap();
        let idx = evts.len() + 1;
        evts.push(Event {
            cursor: format!("0000000000000000-{idx}"),
            kind: kind.into(),
            service: "test".to_string(),
            subject: subject.into(),
            item: None,
            at_ms: self.now() as i64 * 1000,
        });
    }

    pub fn set_read_events_override(&self, res: Result<ReadResult, EventsError>) {
        *self.read_events_override.lock().unwrap() = Some(res);
    }

    pub fn events(&self) -> Vec<Event> {
        self.events.lock().unwrap().clone()
    }

    pub fn set_salt_seed(&self, seed: u64) {
        *self.salt_seed.lock().unwrap() = seed;
        self.salt_counter.store(0, Ordering::Relaxed);
    }

    /// Removes one row, so a test can model a lost write or a restore.
    pub fn remove_storage_row(&self, collection: &str, id: &str) {
        if let Some(rows) = self.storage.lock().unwrap().get_mut(collection) {
            rows.remove(id);
        }
    }

    /// Every row of one collection as `(id, payload)`, sorted by id, so a
    /// test can read what the service stored.
    pub fn stored_rows(&self, collection: &str) -> Vec<(String, Vec<u8>)> {
        let storage = self.storage.lock().unwrap();
        let mut rows: Vec<(String, Vec<u8>)> = storage
            .get(collection)
            .map(|rows| rows.iter().map(|(id, payload)| (id.clone(), payload.clone())).collect())
            .unwrap_or_default();
        rows.sort_by(|a, b| a.0.cmp(&b.0));
        rows
    }

    pub(crate) fn check_read_fault(
        &self,
        collection: &str,
        id: &str,
    ) -> Result<(), DataLayerError> {
        let mut fail = self.fail_read_prefix.lock().unwrap();
        if let Some((target_col, target_prefix)) = fail.as_ref()
            && collection == target_col
            && (target_prefix == "*" || id.starts_with(target_prefix.as_str()))
        {
            *fail = None;
            return Err(DataLayerError::Internal(format!(
                "injected read failure to {collection}/{id}"
            )));
        }
        Ok(())
    }

    pub(crate) fn check_write_fault(
        &self,
        collection: &str,
        id: &str,
    ) -> Result<(), DataLayerError> {
        if *self.is_crashed.lock().unwrap() {
            return Err(DataLayerError::Internal("test host crashed".to_string()));
        }
        let mut fail = self.fail_prefix.lock().unwrap();
        if let Some((target_col, target_prefix)) = fail.as_ref()
            && collection == target_col
            && (target_prefix == "*" || id.starts_with(target_prefix.as_str()))
        {
            *fail = None;
            *self.failed_write_hit.lock().unwrap() = true;
            return Err(DataLayerError::Internal(format!(
                "injected write failure to {collection}/{id}"
            )));
        }
        drop(fail);
        let mut crash = self.crash_prefix.lock().unwrap();
        if let Some((target_col, target_prefix, skip)) = crash.as_mut()
            && collection == target_col
            && (target_prefix == "*" || id.starts_with(target_prefix.as_str()))
        {
            if *skip > 0 {
                *skip -= 1;
                return Ok(());
            }
            *self.is_crashed.lock().unwrap() = true;
            *self.crashed_write_hit.lock().unwrap() = true;
            return Err(DataLayerError::Internal(format!(
                "injected crash on write to {collection}/{id}"
            )));
        }
        Ok(())
    }
}

impl AppInvocation for TestHost {
    async fn caller(&self) -> CallerOrigin {
        self.caller_origin.lock().unwrap().clone().unwrap_or(CallerOrigin::Internal)
    }

    async fn delivery(&self) -> Option<DeliveryInfo> {
        self.delivery.lock().unwrap().clone()
    }

    async fn service_id(&self) -> String {
        self.service_id.lock().unwrap().clone().unwrap_or_default()
    }
}

impl AppQueued for TestHost {
    async fn enqueue_tracked(
        &self,
        target: CallTarget,
        interface: String,
        method: String,
        params: String,
        options: Option<CallOptions>,
        queue: QueueOptions,
    ) -> Result<(), ProxyError> {
        let fail_key = self.fail_enqueue_key.lock().unwrap().clone();
        if let Some(key) = fail_key
            && options.as_ref().and_then(|o| o.idempotency_key.as_deref()) == Some(key.as_str())
        {
            *self.fail_enqueue_key.lock().unwrap() = None;
            return Err(ProxyError::Transport("injected enqueue failure".to_string()));
        }
        self.tracked_calls.lock().unwrap().push(RecordedTrackedCall {
            target,
            interface,
            method,
            params,
            options,
            queue,
        });
        let advance = *self.enqueue_advance_secs.lock().unwrap();
        if advance > 0 {
            *self.now_secs.lock().unwrap() += advance;
        }
        Ok(())
    }

    async fn queued_status(
        &self,
        idempotency_key: String,
    ) -> Result<Option<CallStatus>, ProxyError> {
        Ok(self.queued_statuses.lock().unwrap().get(&idempotency_key).cloned().flatten())
    }
}

impl AppRevocations for TestHost {
    async fn revoked_keys(&self, master: String) -> Result<AnchorRevocations, RevocationReadError> {
        self.anchor_reads.fetch_add(1, Ordering::SeqCst);
        self.anchors
            .lock()
            .unwrap()
            .get(&master)
            .cloned()
            .unwrap_or(Err(RevocationReadError::Unavailable))
    }
}

impl AppDepositProofs for TestHost {
    async fn check_deposit_proof(
        &self,
        proof: String,
        interface_name: String,
    ) -> Result<CheckedDeposit, String> {
        let checker = self.deposit_proof_check.lock().unwrap();
        if let Some(ref f) = *checker {
            f(&proof, &interface_name)
        } else {
            Err("proof-invalid".to_string())
        }
    }
}

impl AppSigning for TestHost {
    async fn signing_identity(&self) -> Result<SigningIdentity, SigningError> {
        let id = self.signing_id.lock().unwrap();
        id.clone().ok_or_else(|| SigningError::Internal("no signing identity set".to_string()))
    }

    async fn sign_record(
        &self,
        draft: RecordDraft,
        principal: Principal,
    ) -> Result<String, SigningError> {
        let now = *self.now_secs.lock().unwrap();
        let signer = self.record_signer.lock().unwrap();
        if let Some(ref s) = *signer {
            s(draft, principal, now)
        } else {
            unimplemented!("no record signer set on TestHost")
        }
    }

    async fn fresh_salts(&self, count: u32) -> Result<Vec<Vec<u8>>, SigningError> {
        if count == 0 || count > 256 {
            return Err(SigningError::InvalidRecord(format!(
                "salt count must be between 1 and 256, found {count}"
            )));
        }
        let seed = *self.salt_seed.lock().unwrap();
        let mut out = Vec::with_capacity(count as usize);
        for _ in 0..count {
            let n = self.salt_counter.fetch_add(1, Ordering::Relaxed);
            let s = disclosure::seeded_salt(seed, n);
            out.push(s.as_bytes().to_vec());
        }
        Ok(out)
    }
}

impl AppProxy for TestHost {
    async fn call(
        &self,
        target: CallTarget,
        iface: String,
        method: String,
        params: String,
        opts: Option<CallOptions>,
    ) -> Result<String, ProxyError> {
        let recorded = RecordedCall {
            target: target.clone(),
            interface: iface.clone(),
            method: method.clone(),
            params: params.clone(),
            options: opts.clone(),
        };
        *self.last_call.lock().unwrap() = Some(recorded.clone());
        self.call_log
            .lock()
            .unwrap()
            .push(LoggedHostCall { kind: HostCallKind::Single, calls: vec![recorded] });
        self.dispatch_call(target, iface, method, params, opts).await
    }

    async fn call_all(
        &self,
        calls: Vec<CallRequest>,
    ) -> Result<Vec<Result<String, ProxyError>>, ProxyError> {
        let count = calls.len();
        let recorded: Vec<RecordedCall> = calls
            .iter()
            .map(|c| RecordedCall {
                target: c.target.clone(),
                interface: c.interface.clone(),
                method: c.method.clone(),
                params: c.params.clone(),
                options: c.options.clone(),
            })
            .collect();
        self.call_log
            .lock()
            .unwrap()
            .push(LoggedHostCall { kind: HostCallKind::Batch(count), calls: recorded });
        if let Some(error) = self.fail_call_all.lock().unwrap().take() {
            return Err(error);
        }
        let mut results = Vec::with_capacity(calls.len());
        for c in calls {
            *self.last_call.lock().unwrap() = Some(RecordedCall {
                target: c.target.clone(),
                interface: c.interface.clone(),
                method: c.method.clone(),
                params: c.params.clone(),
                options: c.options.clone(),
            });
            let res =
                self.dispatch_call(c.target, c.interface, c.method, c.params, c.options).await;
            results.push(res);
        }
        Ok(results)
    }

    async fn enqueue(
        &self,
        _target: CallTarget,
        _iface: String,
        _method: String,
        _params: String,
        _opts: Option<CallOptions>,
    ) -> Result<(), ProxyError> {
        unimplemented!()
    }
}

impl TestHost {
    async fn dispatch_call(
        &self,
        target: CallTarget,
        _iface: String,
        method: String,
        params: String,
        _opts: Option<CallOptions>,
    ) -> Result<String, ProxyError> {
        let service = match target {
            CallTarget::Dependency(ref s) | CallTarget::Service(ref s) => s.clone(),
        };

        let (method_name, inner_params) = if method == "invoke" {
            extract_invoke_method_and_params(&params).unwrap_or((method, params))
        } else {
            (method, params)
        };

        let handler = {
            let handlers = self.call_handlers.lock().unwrap();
            handlers
                .get(&(service.clone(), method_name.clone()))
                .or_else(|| {
                    let stripped = method_name.strip_prefix(&format!("{service}."))?;
                    handlers.get(&(service.clone(), stripped.to_string()))
                })
                .or_else(|| handlers.get(&(service.clone(), format!("{service}.{method_name}"))))
                .cloned()
        };

        if let Some(h) = handler {
            let res = h(inner_params)?;
            let is_rpc_envelope = serde_json::from_str::<serde_json::Value>(&res)
                .ok()
                .is_some_and(|v| v.get("result").is_some() || v.get("error").is_some());
            if is_rpc_envelope {
                return Ok(res);
            }
            let parsed_val = serde_json::from_str::<serde_json::Value>(&res)
                .unwrap_or(serde_json::Value::String(res));
            return Ok(serde_json::json!({ "result": parsed_val }).to_string());
        }

        if service == "conversation" && method_name == "conversation.send" {
            return self.default_conversation_send(&inner_params);
        }

        if service == "conversation" && method_name == "conversation.changes" {
            return Ok(serde_json::json!({
                "result": {
                    "messages": [],
                    "last_seq": 0,
                    "kind": "direct"
                }
            })
            .to_string());
        }

        if let Some(res) = self.proxy_response.lock().unwrap().clone() {
            return res;
        }

        unimplemented!("no proxy response or handler registered for {service}.{method_name}")
    }

    fn default_conversation_send(&self, inner_params: &str) -> Result<String, ProxyError> {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(inner_params)
            && let Some(body) = val.get("body").and_then(|b| b.as_str())
        {
            self.sent_cards.lock().unwrap().push(body.to_string());
        }
        let count = self.sent_cards.lock().unwrap().len();
        let now_ms = (*self.now_secs.lock().unwrap() as i64) * 1000;
        Ok(serde_json::json!({
            "result": {
                "message_id": format!("msg_{count}"),
                "state": "delivered",
                "sender_timestamp_ms": now_ms
            }
        })
        .to_string())
    }
}

fn extract_invoke_method_and_params(params: &str) -> Option<(String, String)> {
    let val = serde_json::from_str::<serde_json::Value>(params).ok()?;
    let first = if let Some(arr) = val.as_array() { arr.first()?.clone() } else { val };
    let obj: serde_json::Value =
        if let Some(s) = first.as_str() { serde_json::from_str(s).ok()? } else { first };
    let method = obj.get("method").and_then(|v| v.as_str())?.to_string();
    let inner = obj.get("params").cloned().unwrap_or(serde_json::Value::Null).to_string();
    Some((method, inner))
}
