//! Polling helpers shared by the substrate integration tests.

use core::future::Future;
use std::time::{Duration, Instant};

use serde_json::json;
use tokio::time;

use super::roym::RoymNode;

pub async fn wait_until<F, Fut>(budget: Duration, mut check: F) -> bool
where
    F: FnMut() -> Fut,
    Fut: Future<Output = bool>,
{
    let deadline = Instant::now() + budget;
    while Instant::now() < deadline {
        if check().await {
            return true;
        }
        time::sleep(Duration::from_millis(500)).await;
    }
    false
}

pub async fn wait_delivered(node: &RoymNode, message_id: &str) -> bool {
    let _ = node.rpc("conversation.retry", json!({ "message_id": message_id })).await;
    wait_until(Duration::from_secs(90), || async {
        let _ = node.rpc("conversation.retry", json!({ "message_id": message_id })).await;
        let s =
            node.rpc_ok("conversation.delivery-status", json!({ "message_id": message_id })).await;
        s["state"] == "delivered"
    })
    .await
}
