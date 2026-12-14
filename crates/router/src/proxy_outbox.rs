//! The guest-facing durable outbox: fire-and-forget calls that survive an
//! unreachable target and a process restart (see
//! [ADR-0023](../../../docs/decisions/0023-durable-async-primitives.md),
//! sections 2, 4 and 5).
//!
//! **One queue per calling service, in that service's own encrypted
//! database.** A queued call's payload is the caller's own data -- the same
//! data that lives in its `state.db` -- so it waits in a sibling file under
//! the same key, never in the node-wide substrate database, which is not
//! encrypted. The file is host-owned rather than part of `state.db` itself,
//! so a guest's own read surface cannot reach it.
//!
//! **Intent, not a resolved target.** The stored item names the dependency
//! the caller asked for, and resolution happens again on every delivery
//! attempt. Storing the resolved DID would snapshot a binding for hours,
//! which is precisely what the no-snapshot rule (ADR-0021 §2) exists to
//! prevent, and for far longer than a caller could manage on its own.
//!
//! **A queued failure is not a queued success.** The synchronous rule --
//! "the callee answered, so the answer is definitive" -- is right when a
//! caller is holding the error. A fire-and-forget item has no such reader,
//! so completing it on a callee error would be silent loss. Here every
//! callee error dead-letters, with exactly one exception: the reserved code
//! meaning "this same item is running on the receiver right now", which is
//! definitive-looking and temporary in fact.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use syneroym_app_orchestration::{AppInstanceId, LogicalResolver, LogicalServiceName, TopologyKey};
use syneroym_async_queue::{
    CALL_ALREADY_RUNNING_RPC_CODE, CALL_RESULT_NOT_RETAINED_RPC_CODE, Queue, QueueConfig,
};
use syneroym_core::{local_registry::EndpointRegistry, mailbox::MAILBOX_SENDER_MAX_AGE_SECS};
use syneroym_data_db::StorageProvider;
use syneroym_data_keystore::KeyStore;
use syneroym_rpc::{
    DeadLetterInfo, ProxyError, QueuedCall, QueuedCallInfo, QueuedStatus, QueuedTarget,
    ReceiverMailbox, SERVICE_NOT_FOUND_RPC_CODE,
};
use tokio::task;
use tracing::warn;

use crate::{call_dedup::ASYNC_DB_NAME, service_async_db::async_db_location};

pub(crate) mod queued_status;

/// Ceiling on one queued call's stored payload. The params are the
/// guest's own data and travel on every attempt.
const MAX_QUEUED_PAYLOAD_BYTES: usize = 256 * 1024;

/// How long a queued call may wait in all, as Unix ms since it was written.
/// Only a call to a receiver with a mailbox can come near it: the attempt
/// budget ends any other call in about ten hours.
pub(crate) const MAX_ROW_AGE_MS: i64 = (MAILBOX_SENDER_MAX_AGE_SECS as i64) * 1000;

/// What is left of a row's age limit, in whole seconds. Zero once the limit
/// has passed.
pub(crate) fn max_wait_secs(created_at_ms: i64, now_ms: i64) -> u64 {
    let left_ms = created_at_ms.saturating_add(MAX_ROW_AGE_MS).saturating_sub(now_ms);
    u64::try_from(left_ms / 1000).unwrap_or(0)
}

/// How many items one service may have claimed in a single worker tick.
/// One service with a permanently unreachable target must not spend the
/// whole node's tick budget on its own backlog.
pub(crate) const CLAIM_LIMIT_PER_TICK: u32 = 16;

/// What a delivery attempt's error actually means for the item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Disposition {
    /// Not a failure at all: the receiver is telling us this exact item
    /// already ran there. The item is done and must be completed, not
    /// retried and not recorded as lost.
    Delivered,
    Retry,
    Terminal,
}

/// Classifies a queued delivery's failure.
///
/// This is deliberately **not** the synchronous rule. There, a callee
/// answer is definitive and the caller reads it; here the caller is long
/// gone, so a callee error that merely completed the item would be silent
/// loss. Callee errors are therefore terminal by default -- with two
/// named exceptions, both cases where a definitive-looking answer is in
/// fact temporary.
///
/// **"Service not found" retries, whether this node failed to resolve the
/// target or the target's node answered that it does not host it.** At the
/// wire those two are indistinguishable from a service that is merely
/// mid-restart: a node republishes its own endpoint record before its
/// services finish coming up, so a delivery attempt lands in a window
/// where the address is right and the service is not there yet. Treating
/// that as terminal dead-letters an item during exactly the outage a
/// durable queue exists to survive. It stays bounded: a service that is
/// genuinely gone still exhausts the attempt budget and dead-letters, just
/// not on the first hit.
///
/// The other exception is the reserved code meaning the receiver is
/// running this exact item right now.
///
/// `Internal` retries: it covers "sandbox engine unavailable" and "native
/// dispatch registry gone", which are shutdown-window states rather than
/// defects in the item. The same attempt budget still bounds it, so a
/// genuine host defect reaches the dead-letter table instead of looping.
///
/// `PermissionDenied` is terminal on purpose: the gate is deterministic, so
/// retrying re-asks a question that is already settled. So is a target
/// whose *dependency name* no longer resolves at all -- but that is
/// decided before this function is reached, since it is not a delivery
/// failure but a failure to have anything to deliver to.
#[must_use]
pub fn disposition_of(error: &ProxyError) -> Disposition {
    match error {
        // "I already ran this, but its result was too large to keep."
        // That is a delivery, reported through the error channel because
        // there is no value to hand back. Treating it as a failure would
        // dead-letter an item that landed -- and because a replay produces
        // the very same answer, the row could never be cleared.
        ProxyError::Callee { code, .. } if *code == CALL_RESULT_NOT_RETAINED_RPC_CODE => {
            Disposition::Delivered
        }
        // The refusal comes before any dispatch, and some of its causes (an
        // anchor lookup timeout, clock skew, a node that waits for its
        // operator to inject a key, or a callee asking to retry later) clear on
        // their own.
        ProxyError::Callee { code, .. }
            if *code == CALL_ALREADY_RUNNING_RPC_CODE
                || *code == syneroym_rpc::CALL_RETRY_LATER_RPC_CODE
                || *code == SERVICE_NOT_FOUND_RPC_CODE
                || *code == syneroym_rpc::NOT_HOSTED_HERE_RPC_CODE
                || *code == syneroym_rpc::STREAM_UNAUTHENTICATED_RPC_CODE
                || *code == syneroym_rpc::NODE_LOCKED_RPC_CODE =>
        {
            Disposition::Retry
        }
        ProxyError::ServiceNotFound(_) | ProxyError::HostMismatch(_) => Disposition::Retry,
        ProxyError::Callee { .. }
        | ProxyError::UnsupportedTarget(_)
        | ProxyError::PermissionDenied(_)
        | ProxyError::UnsupportedProtocol(_) => Disposition::Terminal,
        ProxyError::Transport(_) | ProxyError::Timeout(_) | ProxyError::Internal(_) => {
            Disposition::Retry
        }
    }
}

/// One node's guest outboxes: a queue per calling service, opened once.
pub struct ProxyOutbox {
    storage_provider: Arc<dyn StorageProvider>,
    key_store: Arc<KeyStore>,
    resolver: Arc<LogicalResolver>,
    config: QueueConfig,
    queues: Mutex<HashMap<String, Queue>>,
    /// Serialises opening a queue, for the same reason the dedup guard
    /// does: two handles to one file are two connections, and the
    /// one-row-per-key invariant would then rest on nothing.
    open_lock: tokio::sync::Mutex<()>,
}

impl std::fmt::Debug for ProxyOutbox {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProxyOutbox").finish_non_exhaustive()
    }
}

impl ProxyOutbox {
    #[must_use]
    pub fn new(
        storage_provider: Arc<dyn StorageProvider>,
        key_store: Arc<KeyStore>,
        resolver: Arc<LogicalResolver>,
        config: QueueConfig,
    ) -> Self {
        Self {
            storage_provider,
            key_store,
            resolver,
            config,
            queues: Mutex::new(HashMap::new()),
            open_lock: tokio::sync::Mutex::new(()),
        }
    }

    #[must_use]
    pub fn config(&self) -> &QueueConfig {
        &self.config
    }

    /// Opens (once) the outbox for `service_id`, on that service's own
    /// database with that service's own key, creating the file if it is
    /// not there yet.
    ///
    /// Deliberately **not** gated on the service having a `state.db`. The
    /// owner of an outbox is the service that is making the call, which
    /// exists by construction -- and a guest that has never touched its
    /// own data layer has no `state.db` at all, so gating on one refuses
    /// exactly the caller this queue is for. `service_db_dir` still
    /// validates the id and blocks traversal, which is what that check was
    /// really buying. The operator verbs, which take an id from a human,
    /// go through [`Self::existing_queue_for`] instead.
    pub async fn queue_for(&self, service_id: &str) -> Result<Queue, ProxyError> {
        if let Some(queue) = self.cached_queue(service_id)? {
            return Ok(queue);
        }
        let _opening = self.open_lock.lock().await;
        if let Some(queue) = self.cached_queue(service_id)? {
            return Ok(queue);
        }
        let (dir, dek) = async_db_location(&self.storage_provider, &self.key_store, service_id)
            .await
            .map_err(|e| ProxyError::Internal(format!("outbox unavailable: {e}")))?;
        let config = self.config.clone();
        let queue = task::spawn_blocking(move || -> anyhow::Result<Queue> {
            std::fs::create_dir_all(&dir)?;
            let queue = Queue::open_encrypted(&dir, ASYNC_DB_NAME, dek.as_deref(), config)?;
            queued_status::ensure_schema(&queue)?;
            Ok(queue)
        })
        .await
        .map_err(|e| ProxyError::Internal(format!("outbox task failed: {e}")))?
        .map_err(|e| ProxyError::Internal(format!("outbox unavailable: {e}")))?;

        self.queues
            .lock()
            .map_err(|_| ProxyError::Internal("outbox cache poisoned".to_string()))?
            .insert(service_id.to_string(), queue.clone());
        Ok(queue)
    }

    fn cached_queue(&self, service_id: &str) -> Result<Option<Queue>, ProxyError> {
        Ok(self
            .queues
            .lock()
            .map_err(|_| ProxyError::Internal("outbox cache poisoned".to_string()))?
            .get(service_id)
            .cloned())
    }

    /// Resolves a queued item's stored intent into the DID to deliver to,
    /// now -- so a binding re-pushed while the item waited takes effect.
    /// A dependency that no longer resolves is terminal.
    pub fn resolve_target(&self, call: &QueuedCall) -> Result<String, ProxyError> {
        match &call.target {
            QueuedTarget::Service(did) => Ok(did.clone()),
            QueuedTarget::Dependency(name) => {
                let app_instance_id = call.app_instance_id.as_deref().ok_or_else(|| {
                    ProxyError::ServiceNotFound(format!(
                        "queued dependency '{name}' has no app instance to resolve against"
                    ))
                })?;
                let topology_key = TopologyKey::local(
                    AppInstanceId::try_new(app_instance_id).map_err(|e| {
                        ProxyError::Internal(format!("stored app context is unreadable: {e}"))
                    })?,
                    LogicalServiceName::try_new(name).map_err(|e| {
                        ProxyError::ServiceNotFound(format!("invalid dependency name: {e}"))
                    })?,
                );
                self.resolver
                    .resolve(&topology_key, call.routing_key.as_deref().map(str::as_bytes))
                    .map(|id| id.to_string())
                    .map_err(|e| {
                        ProxyError::ServiceNotFound(format!(
                            "dependency '{name}' of '{}' is no longer bound: {e}",
                            call.caller_service_id
                        ))
                    })
            }
        }
    }

    /// Writes an item to the calling service's outbox, unless one is
    /// already pending for the same key.
    ///
    /// The queue key *is* the idempotency key, so a caller that re-enqueues
    /// the same logical operation after a crash gets one queued item rather
    /// than two -- deduplicated at the sender, before any wire traffic. The
    /// group key is the *target*, so one permanently broken recipient
    /// cannot evict every other conversation's dead letters.
    pub async fn store(&self, call: &QueuedCall) -> Result<(), ProxyError> {
        let queue = self.queue_for(&call.caller_service_id).await?;
        let payload = serde_json::to_vec(call)
            .map_err(|e| ProxyError::Internal(format!("cannot store queued call: {e}")))?;

        // Two bounds, both refusing rather than accepting work this node
        // cannot keep. The dead-letter table is capped and the outbox
        // drains, but nothing otherwise bounds *pending* rows: a guest
        // enqueuing distinct keys at an unreachable target holds every one
        // of them for the full attempt budget, which is hours.
        if payload.len() > MAX_QUEUED_PAYLOAD_BYTES {
            return Err(ProxyError::UnsupportedTarget(format!(
                "queued call is {} bytes; the limit is {MAX_QUEUED_PAYLOAD_BYTES}",
                payload.len()
            )));
        }
        let pending = {
            let queue = queue.clone();
            task::spawn_blocking(move || queue.pending_count())
                .await
                .map_err(|e| ProxyError::Internal(format!("outbox task failed: {e}")))?
                .map_err(|e| ProxyError::Internal(format!("cannot read the outbox: {e}")))?
        };
        if pending >= self.config.max_pending_rows {
            return Err(ProxyError::UnsupportedTarget(format!(
                "service '{}' already has {pending} calls waiting for delivery, at its limit of \
                 {}; refusing rather than accepting work that cannot be kept",
                call.caller_service_id, self.config.max_pending_rows
            )));
        }
        let tracked = call.tracked;
        let caller = call.caller_service_id.clone();
        let (group, key) = (group_key_of(call), call.idempotency_key.clone());
        let now = now_ms();
        let written = task::spawn_blocking(move || -> anyhow::Result<()> {
            if !tracked {
                queue.enqueue_if_absent(&group, &key, &payload, now)?;
                return Ok(());
            }
            // The queue row and its status row are one commit: the status
            // never says more than the queue did.
            queue.transaction(|tx, txq| {
                if !txq.enqueue_if_absent(tx, &group, &key, &payload, now)? {
                    return Ok(());
                }
                if !queued_status::start(tx, &key, now)? {
                    return Err(anyhow::Error::new(ProxyError::UnsupportedTarget(format!(
                        "service '{caller}' has reached its limit of {} tracked calls that have \
                         not ended; refusing rather than accepting work that cannot be kept",
                        queued_status::MAX_STATUS_ROWS_PER_SERVICE
                    ))));
                }
                Ok(())
            })
        })
        .await
        .map_err(|e| ProxyError::Internal(format!("outbox task failed: {e}")))?;
        written.map_err(|e| match e.downcast::<ProxyError>() {
            Ok(error) => error,
            Err(e) => ProxyError::Internal(format!("cannot write to the outbox: {e}")),
        })?;
        metrics::counter!("substrate.proxy.outbox.enqueued").increment(1);
        Ok(())
    }

    /// Records a tracked call that the `enqueue` probe delivered directly.
    /// Keeps whatever mailbox fact the probe resolved (`unknown` when no
    /// record was read). A live row is never changed: a second copy of a call
    /// still in the queue must not clobber its own state or proofs.
    pub async fn record_direct(
        &self,
        call: &QueuedCall,
        receiver_mailbox: &ReceiverMailbox,
    ) -> Result<(), ProxyError> {
        let queue = self.queue_for(&call.caller_service_id).await?;
        let key = call.idempotency_key.clone();
        let mailbox = receiver_mailbox.clone();
        let now = now_ms();
        let wrote = task::spawn_blocking(move || -> anyhow::Result<bool> {
            queue.transaction(|tx, _| queued_status::record_direct(tx, &key, &mailbox, now))
        })
        .await
        .map_err(|e| ProxyError::Internal(format!("outbox task failed: {e}")))?
        .map_err(|e| ProxyError::Internal(format!("cannot write the call status: {e}")))?;
        if !wrote {
            warn!(
                idempotency_key = %call.idempotency_key,
                "no room for a tracked call's status row; the call was delivered"
            );
        }
        Ok(())
    }

    /// One tracked call's status, or `None` when it has no row or no queue
    /// file exists. A read never creates the file.
    pub async fn queued_status(
        &self,
        service_id: &str,
        idempotency_key: &str,
    ) -> Result<Option<QueuedStatus>, ProxyError> {
        let Some(queue) = self.existing_queue_for(service_id).await? else {
            return Ok(None);
        };
        let key = idempotency_key.to_string();
        task::spawn_blocking(move || queue.transaction(|tx, _| queued_status::read(tx, &key)))
            .await
            .map_err(|e| ProxyError::Internal(format!("outbox task failed: {e}")))?
            .map_err(|e| ProxyError::Internal(format!("cannot read the call status: {e}")))
    }

    /// Removes the status rows of calls that ended more than 14 days ago,
    /// at most 256 per service per worker tick.
    pub(crate) async fn prune_queued_status(&self, queue: &Queue) {
        let queue = queue.clone();
        let now = now_ms();
        match task::spawn_blocking(move || queued_status::prune_queue(&queue, now)).await {
            Ok(Ok(_)) => {}
            Ok(Err(error)) => warn!(error = %error, "cannot prune tracked-call status rows"),
            Err(error) => warn!(error = %error, "cannot prune tracked-call status rows"),
        }
    }

    /// Records a call that failed for good straight into the dead-letter
    /// table, without it ever having waited in the outbox.
    ///
    /// This is the synchronous caller's tier: it already has the error, so
    /// the row buys operator visibility and an optional replay rather than
    /// rescuing a lost call. Only a *keyed* call earns one -- replaying an
    /// unfenced call would be a second delivery of something with no
    /// fence, which is exactly what the key exists to prevent.
    ///
    /// Written in one transaction straight into the dead-letter table.
    /// Going through the outbox to reuse its capping would leave a row for
    /// this key briefly visible, and a concurrent enqueue from a real
    /// sender would see it, decide the key was already pending, and back
    /// off -- losing the call it believed it had queued.
    pub async fn record_dead_letter(
        &self,
        call: &QueuedCall,
        error: &str,
    ) -> Result<(), ProxyError> {
        let queue = self.queue_for(&call.caller_service_id).await?;
        let payload = serde_json::to_vec(call)
            .map_err(|e| ProxyError::Internal(format!("cannot record dead letter: {e}")))?;
        let (group, key, error) =
            (group_key_of(call), call.idempotency_key.clone(), error.to_string());
        let now = now_ms();
        task::spawn_blocking(move || -> anyhow::Result<()> {
            queue.record_dead_letter(&group, &key, &payload, &error, now)?;
            Ok(())
        })
        .await
        .map_err(|e| ProxyError::Internal(format!("dead-letter task failed: {e}")))?
        .map_err(|e| ProxyError::Internal(format!("cannot record dead letter: {e}")))?;
        metrics::counter!("substrate.proxy.outbox.dead_lettered").increment(1);
        Ok(())
    }

    /// Which services the worker should drain this tick: every one whose
    /// outbox is already open, filtered to those the endpoint registry
    /// still knows.
    ///
    /// Nothing removes a service's data directory on undeploy, so an
    /// orphaned `async.db` can outlive the service that wrote it. Its items
    /// are completed silently rather than delivered -- delivering would
    /// resurrect intent an operator withdrew -- and rather than
    /// dead-lettered, which would raise noise about a service nobody is
    /// going to act on.
    #[must_use]
    pub fn open_services(&self) -> Vec<String> {
        self.queues.lock().map(|q| q.keys().cloned().collect()).unwrap_or_default()
    }

    /// The outbox for `service_id` **only if it already exists**, for the
    /// operator verbs: an id typed by a human must not bring a queue file
    /// into being just by being asked about.
    pub async fn existing_queue_for(&self, service_id: &str) -> Result<Option<Queue>, ProxyError> {
        if !self.queue_file_exists(service_id) {
            return Ok(None);
        }
        self.queue_for(service_id).await.map(Some)
    }

    /// Whether `service_id` already has a queue file on disk.
    ///
    /// Checked before opening, so a worker tick does not create an empty
    /// `async.db` for every deployed service on the node just to discover
    /// it has nothing queued. This is also what lets a restart find items
    /// written before it, when nothing is in the cache yet.
    #[must_use]
    pub fn queue_file_exists(&self, service_id: &str) -> bool {
        self.storage_provider
            .service_db_dir(service_id)
            .is_ok_and(|dir| dir.join(ASYNC_DB_NAME).exists())
    }

    /// Whether the endpoint registry still knows `service_id`.
    pub fn is_still_deployed(registry: &EndpointRegistry, service_id: &str) -> bool {
        registry.owner_of(service_id).is_some() || registry.instance_cert(service_id).is_some()
    }
}

/// How many deposits one tracked call has made, for the first-deposit rule
/// of "deposit first". A key with no status row answers zero.
pub(crate) async fn deposits_of(queue: &Queue, key: &str) -> Option<u32> {
    let queue = queue.clone();
    let owned = key.to_string();
    let read = {
        let owned = owned.clone();
        task::spawn_blocking(move || queued_status::deposits_for(&queue, &owned)).await
    };
    match read {
        Ok(Ok(count)) => Some(count),
        Ok(Err(error)) => {
            warn!(idempotency_key = %key, error = %error, "cannot read a tracked call's deposits");
            None
        }
        Err(error) => {
            warn!(idempotency_key = %key, error = %error, "cannot read a tracked call's deposits");
            None
        }
    }
}

/// The operator's read-and-replay view of a service's queues.
///
/// Enumeration is by service id, which an operator already has from
/// `status`. These verbs deliberately do not scan the filesystem for queue
/// files, so an undeployed service's leftover `async.db` is not listable --
/// and does not need to be, since nothing will ever drain it.
///
/// Plain inherent methods, not a `ProxyQueueInspector` impl: that impl now
/// lives on `ProxyState`, which bundles this outbox with the saga store
/// behind one handle -- a service's durable proxy state is one question to
/// an operator, not two.
impl ProxyOutbox {
    pub async fn queued_calls(&self, service_id: &str) -> Result<Vec<QueuedCallInfo>, String> {
        let Some(queue) = self.existing_queue_for(service_id).await.map_err(|e| e.to_string())?
        else {
            return Ok(Vec::new());
        };
        let items = task::spawn_blocking(move || queue.all())
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
        Ok(items
            .into_iter()
            .map(|item| QueuedCallInfo {
                id: item.id as u64,
                idempotency_key: item.queue_key,
                attempts: item.attempts,
                deposited: item.parked.is_some(),
            })
            .collect())
    }

    pub async fn dead_letters(&self, service_id: &str) -> Result<Vec<DeadLetterInfo>, String> {
        let Some(queue) = self.existing_queue_for(service_id).await.map_err(|e| e.to_string())?
        else {
            return Ok(Vec::new());
        };
        let items = task::spawn_blocking(move || queue.dead_letters())
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
        Ok(items
            .into_iter()
            .map(|item| DeadLetterInfo {
                id: item.id as u64,
                idempotency_key: item.queue_key,
                attempts: item.attempts,
                last_error: item.last_error,
                created_at: item.created_at,
            })
            .collect())
    }

    pub async fn replay_dead_letter(&self, service_id: &str, id: u64) -> Result<(), String> {
        let Some(queue) = self.existing_queue_for(service_id).await.map_err(|e| e.to_string())?
        else {
            return Err(format!("service '{service_id}' has no durable proxy queue"));
        };
        let now = now_ms();
        task::spawn_blocking(move || -> anyhow::Result<()> {
            let letter = queue
                .dead_letters()?
                .into_iter()
                .find(|letter| letter.id == id as i64)
                .ok_or_else(|| anyhow::anyhow!("no dead letter with id {id}"))?;
            let tracked = serde_json::from_slice::<QueuedCall>(&letter.payload)
                .map(|call| call.tracked)
                .unwrap_or(false);
            queue.replay(id as i64, now)?;
            if tracked
                && !queue.transaction(|tx, _| queued_status::start(tx, &letter.queue_key, now))?
            {
                warn!(
                    idempotency_key = %letter.queue_key,
                    "no room to restart a replayed call's status row"
                );
            }
            Ok(())
        })
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
    }
}

/// The dead-letter cap is scoped by this, so one permanently broken
/// recipient cannot evict another conversation's dead letters. Grouping by
/// *caller* would be useless: the file is already per-caller.
#[must_use]
pub fn group_key_of(call: &QueuedCall) -> String {
    match &call.target {
        QueuedTarget::Dependency(name) => format!("dep:{name}"),
        QueuedTarget::Service(did) => format!("did:{did}"),
    }
}

pub(crate) fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

pub(crate) fn log_delivery_failure(key: &str, error: &ProxyError) {
    warn!(idempotency_key = key, error = %error, "queued proxy call failed");
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn call(target: QueuedTarget) -> QueuedCall {
        QueuedCall {
            app_instance_id: Some("app-1".to_string()),
            caller_service_id: "svc-caller".to_string(),
            target,
            routing_key: None,
            interface: "greeter".to_string(),
            method: "greet".to_string(),
            params: serde_json::Value::Null,
            idempotency_key: "msg-7".to_string(),
            protocol: None,
            timeout_ms: None,
            tracked: false,
            deposit_first: false,
            retry_until_ms: None,
        }
    }

    /// The row a reader coming from the synchronous rule will expect to
    /// behave the other way round: there, a callee answer completes the
    /// call; here, nobody is left to read it, so it must be recorded.
    #[test]
    fn a_callee_error_on_a_queued_item_is_terminal_rather_than_completing() {
        let error = ProxyError::Callee { code: -32010, message: "no".into(), data: None };
        assert_eq!(disposition_of(&error), Disposition::Terminal);
    }

    /// "I already ran this, its result was too large to keep" is a
    /// delivery reported through the error channel. Classifying it as a
    /// failure dead-letters an item that landed -- and because a replay
    /// produces the very same answer, that row could never be cleared.
    #[test]
    fn a_result_too_large_to_retain_is_a_delivery_not_a_failure() {
        let error = ProxyError::Callee {
            code: CALL_RESULT_NOT_RETAINED_RPC_CODE,
            message: "already ran here".into(),
            data: None,
        };
        assert_eq!(disposition_of(&error), Disposition::Delivered);
    }

    /// The one documented exception, and the reason it exists: the
    /// receiver is running this exact item right now.
    #[test]
    fn an_in_flight_dedup_refusal_retries_rather_than_dead_lettering() {
        let error = ProxyError::Callee {
            code: CALL_ALREADY_RUNNING_RPC_CODE,
            message: "already running".into(),
            data: None,
        };
        assert_eq!(disposition_of(&error), Disposition::Retry);
        let retry_later = ProxyError::Callee {
            code: syneroym_rpc::CALL_RETRY_LATER_RPC_CODE,
            message: "retry-later".into(),
            data: None,
        };
        assert_eq!(disposition_of(&retry_later), Disposition::Retry);
    }

    /// The pair most easily classified the wrong way round, asserted
    /// together: a host-side internal error is a shutdown-window state, a
    /// permission denial is a settled question.
    #[test]
    fn a_host_side_internal_error_retries_and_a_permission_denial_does_not() {
        assert_eq!(
            disposition_of(&ProxyError::Internal("sandbox engine unavailable".into())),
            Disposition::Retry
        );
        assert_eq!(
            disposition_of(&ProxyError::PermissionDenied("denied".into())),
            Disposition::Terminal
        );
    }

    #[test]
    fn a_transport_failure_retries() {
        assert_eq!(disposition_of(&ProxyError::Transport("down".into())), Disposition::Retry);
        assert_eq!(
            disposition_of(&ProxyError::Timeout(std::time::Duration::from_secs(1))),
            Disposition::Retry
        );
    }

    /// The narrowing: at the wire, "I do not host that service" is
    /// indistinguishable from a node that republished its endpoint record
    /// before its services finished coming up. Dead-lettering on the first
    /// hit would give up during exactly the outage a durable queue exists
    /// to survive; the attempt budget still bounds a target that really is
    /// gone.
    #[test]
    fn an_unknown_service_retries_whether_it_is_local_or_reported_by_the_target() {
        assert_eq!(
            disposition_of(&ProxyError::ServiceNotFound("mid-restart".into())),
            Disposition::Retry
        );
        assert_eq!(
            disposition_of(&ProxyError::Callee {
                code: SERVICE_NOT_FOUND_RPC_CODE,
                message: "unknown service".into(),
                data: None,
            }),
            Disposition::Retry
        );
        assert_eq!(
            disposition_of(&ProxyError::Callee {
                code: syneroym_rpc::NOT_HOSTED_HERE_RPC_CODE,
                message: "not hosted here".into(),
                data: None,
            }),
            Disposition::Retry
        );
        assert_eq!(
            disposition_of(&ProxyError::Callee {
                code: syneroym_rpc::STREAM_UNAUTHENTICATED_RPC_CODE,
                message: "unauthenticated".into(),
                data: None,
            }),
            Disposition::Retry
        );
        assert_eq!(
            disposition_of(&ProxyError::Callee {
                code: syneroym_rpc::NODE_LOCKED_RPC_CODE,
                message: "node locked".into(),
                data: None,
            }),
            Disposition::Retry
        );
        assert_eq!(
            disposition_of(&ProxyError::HostMismatch("host mismatch".into())),
            Disposition::Retry
        );
        // The same code in a callee's own answer is an ordinary callee error.
        assert_ne!(
            disposition_of(&ProxyError::Callee {
                code: syneroym_rpc::HOST_MISMATCH_RPC_CODE,
                message: "passed on".into(),
                data: None,
            }),
            Disposition::Retry
        );
    }

    /// The boundary the narrowing must not cross: an unreachable target
    /// kind and a denied call are settled questions, and stay terminal.
    #[test]
    fn the_narrowing_does_not_reach_the_settled_refusals() {
        assert_eq!(
            disposition_of(&ProxyError::UnsupportedTarget("tcp".into())),
            Disposition::Terminal
        );
        assert_eq!(
            disposition_of(&ProxyError::UnsupportedProtocol("wrpc".into())),
            Disposition::Terminal
        );
    }

    /// One broken recipient must not be able to evict another
    /// conversation's dead letters, which is what scoping the cap by
    /// target buys.
    #[test]
    fn the_group_key_is_the_target_not_the_caller() {
        assert_eq!(group_key_of(&call(QueuedTarget::Dependency("chat".into()))), "dep:chat");
        assert_eq!(
            group_key_of(&call(QueuedTarget::Service("did:key:zB".into()))),
            "did:did:key:zB"
        );
        assert_ne!(
            group_key_of(&call(QueuedTarget::Dependency("a".into()))),
            group_key_of(&call(QueuedTarget::Dependency("b".into())))
        );
    }

    /// The payload has to survive a restart as bytes, so it has to
    /// round-trip through the encoding the queue stores it in.
    #[test]
    fn a_queued_call_round_trips_through_its_stored_encoding() {
        let original = call(QueuedTarget::Dependency("chat".into()));
        let bytes = serde_json::to_vec(&original).unwrap();
        let parsed: QueuedCall = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(parsed.idempotency_key, "msg-7");
        assert_eq!(parsed.target, QueuedTarget::Dependency("chat".into()));
        assert_eq!(parsed.caller_service_id, "svc-caller");
    }

    /// ADR-0021 §2's no-snapshot rule: the item stores the name the caller
    /// asked for, never the DID it happened to resolve to.
    #[test]
    fn the_queued_payload_stores_the_dependency_name_not_a_resolved_did() {
        let stored = call(QueuedTarget::Dependency("chat".into()));
        let json = serde_json::to_string(&stored).unwrap();
        assert!(json.contains("chat"));
        assert!(
            !json.contains("did:key:"),
            "a resolved DID must never reach the stored payload: {json}"
        );
    }
}
