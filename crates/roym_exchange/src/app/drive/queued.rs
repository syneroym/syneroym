//! One queued tracked call shared by withdrawals and notifications.

use serde_json::json;
use syneroym_app_host::{
    AppHost, AppQueued,
    types::{
        proxy::{CallOptions, CallTarget},
        queued::QueueOptions,
    },
};

/// Wraps the frame in the one-item array the `invoke` interface takes and
/// queues it to `target`.
pub(in crate::app) async fn enqueue<H: AppHost>(
    host: &H,
    target: String,
    interface: String,
    frame: String,
    key: String,
    queue: QueueOptions,
) -> Result<(), String> {
    let params = json!([frame]).to_string();
    AppQueued::enqueue_tracked(
        host,
        CallTarget::Service(target),
        interface,
        "invoke".to_string(),
        params,
        Some(CallOptions {
            protocol: None,
            idempotent: true,
            timeout_ms: None,
            routing_key: None,
            idempotency_key: Some(key),
        }),
        queue,
    )
    .await
    .map_err(|e| e.to_string())
}
