//! `syneroym:proxy/queued`: the checks `enqueue` makes, plus the status read.

use std::{path::Path, sync::Mutex};

use syneroym_data_db::SqliteStorageProvider;
use syneroym_rpc::{
    QueuedState as RpcQueuedState, QueuedStatus as RpcQueuedStatus,
    ReceiverMailbox as RpcReceiverMailbox, ServiceProxy as RpcServiceProxy,
};

use super::*;

#[derive(Debug, Default)]
struct QueuedProxy {
    last_enqueued: Mutex<Option<QueuedCall>>,
    /// The status the next `queued_status` answers.
    status: Mutex<Option<RpcQueuedStatus>>,
    /// What `queued_status` was asked, as `(service_id, key)`.
    last_status_call: Mutex<Option<(String, String)>>,
}

#[async_trait::async_trait]
impl RpcServiceProxy for QueuedProxy {
    async fn invoke(&self, _request: ProxyRequest) -> Result<Value, RpcProxyError> {
        Ok(Value::Null)
    }

    async fn enqueue(&self, call: QueuedCall) -> Result<(), RpcProxyError> {
        *self.last_enqueued.lock().unwrap() = Some(call);
        Ok(())
    }

    async fn queued_status(
        &self,
        service_id: &str,
        idempotency_key: &str,
    ) -> Result<Option<RpcQueuedStatus>, RpcProxyError> {
        *self.last_status_call.lock().unwrap() =
            Some((service_id.to_string(), idempotency_key.to_string()));
        Ok(self.status.lock().unwrap().clone())
    }
}

fn queued_host(read_only: bool, proxy: &Arc<QueuedProxy>, db_dir: &Path) -> HostState {
    HostState::new(
        "driver".to_string(),
        None,
        Arc::new(KeyStore::new()),
        Arc::new(SqliteStorageProvider::new(db_dir, false).unwrap()),
        test_blob_provider(),
        CallerContext::service_system("driver"),
        0,
        test_messaging_context(),
        test_streaming_context(),
        Arc::downgrade(proxy) as Weak<dyn RpcServiceProxy>,
        None,
        read_only,
        syneroym_rpc::empty_row_authorizer(),
        None,
        syneroym_app_orchestration::empty_resolver(),
    )
}

fn options(key: Option<&str>) -> Option<CallOptions> {
    Some(CallOptions {
        protocol: None,
        idempotent: false,
        timeout_ms: None,
        routing_key: None,
        idempotency_key: key.map(str::to_string),
    })
}

fn queue_options() -> WitQueueOptions {
    WitQueueOptions { deposit_first: true, retry_until_secs: Some(60) }
}

#[tokio::test]
async fn enqueue_tracked_carries_the_key_and_the_queue_options() {
    let proxy = Arc::new(QueuedProxy::default());
    let dir = tempfile::tempdir().unwrap();
    let mut host = queued_host(false, &proxy, dir.path());

    queued::Host::enqueue_tracked(
        &mut host,
        CallTarget::Service("did:key:zIssuer".to_string()),
        "obligation".to_string(),
        "demand".to_string(),
        "null".to_string(),
        options(Some("key-1")),
        queue_options(),
    )
    .await
    .unwrap();

    let call = proxy.last_enqueued.lock().unwrap().clone().expect("one enqueued call");
    assert!(call.tracked);
    assert!(call.deposit_first);
    assert_eq!(call.retry_until_ms, Some(60_000));
    assert_eq!(call.idempotency_key, "key-1");
}

#[tokio::test]
async fn enqueue_tracked_refuses_what_enqueue_refuses() {
    let proxy = Arc::new(QueuedProxy::default());
    let dir = tempfile::tempdir().unwrap();
    let mut host = queued_host(false, &proxy, dir.path());

    let missing = queued::Host::enqueue_tracked(
        &mut host,
        CallTarget::Service("did:key:zIssuer".to_string()),
        "obligation".to_string(),
        "demand".to_string(),
        "null".to_string(),
        options(None),
        queue_options(),
    )
    .await;
    assert!(matches!(missing, Err(proxy::ProxyError::Internal(_))));

    let empty = queued::Host::enqueue_tracked(
        &mut host,
        CallTarget::Service("did:key:zIssuer".to_string()),
        "obligation".to_string(),
        "demand".to_string(),
        "null".to_string(),
        options(Some("")),
        queue_options(),
    )
    .await;
    assert!(matches!(empty, Err(proxy::ProxyError::Internal(_))));

    let long = "k".repeat(MAX_IDEMPOTENCY_KEY_BYTES + 1);
    let over = queued::Host::enqueue_tracked(
        &mut host,
        CallTarget::Service("did:key:zIssuer".to_string()),
        "obligation".to_string(),
        "demand".to_string(),
        "null".to_string(),
        options(Some(&long)),
        queue_options(),
    )
    .await;
    assert!(matches!(over, Err(proxy::ProxyError::Internal(_))));

    let mut read_only = queued_host(true, &proxy, dir.path());
    let refused = queued::Host::enqueue_tracked(
        &mut read_only,
        CallTarget::Service("did:key:zIssuer".to_string()),
        "obligation".to_string(),
        "demand".to_string(),
        "null".to_string(),
        options(Some("key-1")),
        queue_options(),
    )
    .await;
    assert!(matches!(refused, Err(proxy::ProxyError::Internal(_))));
}

#[tokio::test]
async fn queued_status_passes_the_component_and_the_key_and_maps_every_state() {
    let proxy = Arc::new(QueuedProxy::default());
    let dir = tempfile::tempdir().unwrap();
    let mut host = queued_host(true, &proxy, dir.path());

    let cases = [
        (RpcQueuedState::Pending, WitQueuedState::Pending),
        (RpcQueuedState::Deposited, WitQueuedState::Deposited),
        (RpcQueuedState::Delivered, WitQueuedState::Delivered),
        (RpcQueuedState::GivenUp, WitQueuedState::GivenUp),
    ];
    for (rpc, _expected) in cases {
        *proxy.status.lock().unwrap() = Some(RpcQueuedStatus {
            state: rpc.clone(),
            receiver_mailbox: RpcReceiverMailbox::NoMailbox,
            deposit_proofs: vec!["{}".to_string()],
        });
        let status = queued::Host::queued_status(&mut host, "key-1".to_string())
            .await
            .unwrap()
            .expect("a status");
        assert_eq!(status.deposit_proofs, vec!["{}".to_string()]);
        assert!(matches!(status.receiver_mailbox, WitReceiverMailbox::NoMailbox));
        match (rpc, status.state) {
            (RpcQueuedState::Pending, WitQueuedState::Pending)
            | (RpcQueuedState::Deposited, WitQueuedState::Deposited)
            | (RpcQueuedState::Delivered, WitQueuedState::Delivered)
            | (RpcQueuedState::GivenUp, WitQueuedState::GivenUp) => {}
            (other, mapped) => panic!("{other:?} mapped to {mapped:?}"),
        }
    }

    assert_eq!(
        proxy.last_status_call.lock().unwrap().clone(),
        Some(("driver".to_string(), "key-1".to_string()))
    );

    *proxy.status.lock().unwrap() = Some(RpcQueuedStatus {
        state: RpcQueuedState::Rejected { code: "call_failed".to_string(), signed: true },
        receiver_mailbox: RpcReceiverMailbox::Mailbox("did:key:zMailbox".to_string()),
        deposit_proofs: Vec::new(),
    });
    let status =
        queued::Host::queued_status(&mut host, "key-2".to_string()).await.unwrap().unwrap();
    assert!(matches!(
        status.state,
        WitQueuedState::Rejected(WitRejection { ref code, signed: true }) if code == "call_failed"
    ));
    assert!(matches!(
        status.receiver_mailbox,
        WitReceiverMailbox::Mailbox(ref did) if did == "did:key:zMailbox"
    ));
}
