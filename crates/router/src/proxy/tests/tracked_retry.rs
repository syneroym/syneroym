//! "Retry until": a call that cannot be delivered keeps trying past the
//! attempt budget until the given time.

use std::time::Duration;

use serde_json::json;
use syneroym_rpc::{QueuedState, ServiceProxy};
use tokio::time;

use super::{helpers::*, mailbox_helpers::*};
use crate::proxy_outbox::now_ms;

fn call_for(node: &SenderNode, key: &str, retry_until_ms: Option<i64>) -> QueuedCall {
    QueuedCall {
        app_instance_id: None,
        caller_service_id: SENDER.to_string(),
        target: QueuedTarget::Service(node.receiver.service_id()),
        routing_key: None,
        interface: "greeter".to_string(),
        method: "greet".to_string(),
        params: json!({ "who": "world" }),
        idempotency_key: key.to_string(),
        protocol: None,
        timeout_ms: Some(500),
        tracked: true,
        deposit_first: true,
        retry_until_ms,
    }
}

async fn read_status(node: &SenderNode, key: &str) -> Option<syneroym_rpc::QueuedStatus> {
    node.router.queued_status(SENDER, key).await.unwrap()
}

async fn row_of(node: &SenderNode, key: &str) -> Option<syneroym_async_queue::QueueItem> {
    let queue = node.outbox.as_ref().unwrap().queue_for(SENDER).await.unwrap();
    queue.all().unwrap().into_iter().find(|item| item.queue_key == key)
}

/// One worker tick, then enough time for the backoff to pass.
async fn tick(node: &SenderNode) {
    node.router.drain_outboxes_once().await;
    time::sleep(Duration::from_millis(20)).await;
}

#[tokio::test]
async fn without_retry_until_the_attempt_budget_ends_the_call() {
    let node = outbox_sender_node_without_mailbox(3).await;
    node.router.enqueue(call_for(&node, "k1", None)).await.unwrap();

    for _ in 0..4 {
        tick(&node).await;
    }

    let status = read_status(&node, "k1").await.unwrap();
    assert_eq!(status.state, QueuedState::GivenUp);
    assert!(row_of(&node, "k1").await.is_none(), "the row dead-letters");
}

#[tokio::test]
async fn retry_until_defers_past_the_budget_then_delivers() {
    let node = outbox_sender_node_with_address(3).await;
    // The mailbox refuses every deposit, and the direct attempt fails, so
    // each pass ends in a retryable error.
    node.mailbox.fail_with("deposit", -32000);
    let until = now_ms() + 3_600_000;
    node.router.enqueue(call_for(&node, "k1", Some(until))).await.unwrap();

    for _ in 0..3 {
        tick(&node).await;
    }

    let row = row_of(&node, "k1").await.expect("the row still waits");
    assert_eq!(row.attempts, 2, "a deferred attempt charges nothing");
    assert!(row.claim_count <= 3, "the claim bound never fires: {}", row.claim_count);
    assert_eq!(read_status(&node, "k1").await.unwrap().state, QueuedState::Pending);

    // The receiver comes up for the direct attempt: the deposit still
    // fails, so delivery follows.
    node.hop.outcomes.lock().unwrap().push_back(MockOutcome::Success(json!("ok")));
    tick(&node).await;

    assert_eq!(read_status(&node, "k1").await.unwrap().state, QueuedState::Delivered);
    assert!(row_of(&node, "k1").await.is_none());
}

#[tokio::test]
async fn a_retry_time_already_passed_ends_the_call_without_an_attempt() {
    let node = outbox_sender_node_with_address(3).await;
    node.router.enqueue(call_for(&node, "k1", Some(now_ms() - 1))).await.unwrap();

    node.router.drain_outboxes_once().await;

    assert_eq!(read_status(&node, "k1").await.unwrap().state, QueuedState::GivenUp);
    assert_eq!(node.hop.call_count(), 0, "no attempt starts after the time");
    assert_eq!(node.mailbox.count("deposit"), 0);
}

#[tokio::test]
async fn a_parked_row_keeps_waiting_for_its_receipt_past_the_time() {
    let node = outbox_sender_node_with_address(3).await;
    let until = now_ms() + 200;
    node.router.enqueue(call_for(&node, "k1", Some(until))).await.unwrap();
    tick(&node).await;
    assert_eq!(read_status(&node, "k1").await.unwrap().state, QueuedState::Deposited);

    time::sleep(Duration::from_millis(250)).await;
    node.receiver_delivers().await;
    let queue = node.outbox.as_ref().unwrap().queue_for(SENDER).await.unwrap();
    for item in queue.all().unwrap() {
        if let Some(parked) = item.parked {
            queue.park(item.id, now_ms(), 1, parked.deadline_at, &parked.context).unwrap();
        }
    }
    time::sleep(Duration::from_millis(5)).await;
    tick(&node).await;

    assert_eq!(read_status(&node, "k1").await.unwrap().state, QueuedState::Delivered);
}
