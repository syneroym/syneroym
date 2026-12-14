//! Tracked queued calls: deposit first, kept proofs, and the status read.

use std::time::Duration;

use serde_json::json;
use syneroym_async_queue::{CALL_RESULT_NOT_RETAINED_RPC_CODE, DeadLetter, Queue, QueueItem};
use syneroym_core::{config::MailboxRole, local_registry::SubstrateEndpoint};
use syneroym_identity::substrate;
use syneroym_mailbox_format::{
    CheckedDeposit, DEPOSIT_PROOF_VERSION, DepositProof, ExpectedCall, Receipt,
    ReceiverMailbox as ProofMailbox,
};
use syneroym_rpc::{Delivery, QueuedState, QueuedStatus, ReceiverMailbox, ServiceProxy};
use syneroym_signed_record::EmptyRevocations;
use tokio::time;

use super::{helpers::*, mailbox::WEEK_SECS, mailbox_helpers::*};
use crate::{
    handshake::now_secs,
    proxy::mailbox::{SendMode, receiver_mailbox_of},
    proxy_outbox::{MAX_ROW_AGE_MS, now_ms},
};

fn call_for(node: &SenderNode, key: &str, deposit_first: bool) -> QueuedCall {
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
        deposit_first,
        retry_until_ms: None,
    }
}

async fn queue_of(node: &SenderNode) -> Queue {
    node.outbox.as_ref().unwrap().queue_for(SENDER).await.unwrap()
}

async fn rows(node: &SenderNode) -> Vec<QueueItem> {
    queue_of(node).await.all().unwrap()
}

async fn dead_letters(node: &SenderNode) -> Vec<DeadLetter> {
    queue_of(node).await.dead_letters().unwrap()
}

async fn read_status(node: &SenderNode, key: &str) -> Option<QueuedStatus> {
    node.router.queued_status(SENDER, key).await.unwrap()
}

async fn make_parked_rows_due(node: &SenderNode) {
    let queue = queue_of(node).await;
    for item in queue.all().unwrap() {
        if let Some(parked) = item.parked {
            queue.park(item.id, now_ms(), 1, parked.deadline_at, &parked.context).unwrap();
        }
    }
    time::sleep(Duration::from_millis(5)).await;
}

/// Enqueues one tracked call and lets the worker make its first attempt.
async fn tracked_call(node: &SenderNode, key: &str, deposit_first: bool) {
    node.router.enqueue(call_for(node, key, deposit_first)).await.unwrap();
    node.router.drain_outboxes_once().await;
}

fn proof_of(status: &QueuedStatus) -> DepositProof {
    let text = status.deposit_proofs.first().expect("a kept deposit proof");
    serde_json::from_str(text).unwrap()
}

fn check_proof(node: &SenderNode, proof: &DepositProof) -> CheckedDeposit {
    let destination = node.receiver.service_id();
    let key = node.receiver.mailbox_key.public_key();
    let record = node.receiver.record(&node.mailbox_did);
    proof
        .check(
            ProofMailbox {
                destination: &destination,
                mailbox: &node.mailbox_did,
                key: &key,
                signed_at_secs: now_secs(),
                not_after_secs: record.info.not_after,
            },
            ExpectedCall { interface: "greeter", method: "greet" },
            &EmptyRevocations,
            now_secs(),
        )
        .expect("the proof verifies")
}

#[tokio::test]
async fn deposit_first_deposits_without_a_direct_attempt() {
    let node = outbox_sender_node_with_address(3).await;

    node.router.enqueue(call_for(&node, "k1", true)).await.unwrap();
    assert_eq!(rows(&node).await.len(), 1, "the probe is skipped and the call is stored");

    node.router.drain_outboxes_once().await;

    assert_eq!(node.hop.call_count(), 0, "no direct attempt");
    assert_eq!(node.mailbox.count("deposit"), 1);
    let status = read_status(&node, "k1").await.unwrap();
    assert_eq!(status.state, QueuedState::Deposited);
    assert_eq!(status.receiver_mailbox, ReceiverMailbox::Mailbox(node.mailbox_did.clone()));
    assert_eq!(status.deposit_proofs.len(), 1);
}

#[tokio::test]
async fn a_failed_deposit_makes_the_short_direct_attempt() {
    let node = outbox_sender_node_with_address(3).await;
    node.mailbox.fail_with("deposit", -32000);
    node.hop.outcomes.lock().unwrap().push_back(MockOutcome::Success(json!("ok")));

    tracked_call(&node, "k1", true).await;

    assert_eq!(node.hop.call_count(), 1, "the deposit failed, so delivery follows");
    assert_eq!(node.mailbox.count("deposit"), 1);
    let status = read_status(&node, "k1").await.unwrap();
    assert_eq!(status.state, QueuedState::Delivered);
    assert!(status.deposit_proofs.is_empty(), "a direct delivery has no proof");
}

#[tokio::test]
async fn a_receiver_without_a_mailbox_is_delivered_directly() {
    let node = sender_node(MailboxRole::default(), vec![MockOutcome::Success(json!("ok"))]).await;

    let delivery = node
        .router
        .deliver_to_peer(
            &node.request(),
            node.peer_without_mailbox(),
            WEEK_SECS,
            SendMode { keep_proof: true, deposit_first: true },
        )
        .await
        .unwrap();

    assert!(matches!(delivery, Delivery::Direct(_)));
    assert_eq!(node.mailbox.count("deposit"), 0, "deposit first has no effect");
}

#[tokio::test]
async fn the_resolved_record_decides_the_receiver_mailbox_value() {
    let node = sender_node(MailboxRole::default(), Vec::new()).await;

    let with_mailbox = node.peer(true);
    assert_eq!(
        receiver_mailbox_of(&with_mailbox),
        ReceiverMailbox::Mailbox(node.mailbox_did.clone())
    );

    let without = node.peer_without_mailbox();
    assert_eq!(receiver_mailbox_of(&without), ReceiverMailbox::NoMailbox);
}

#[tokio::test]
async fn a_failed_lookup_and_a_same_node_receiver_read_unknown() {
    let node = sender_node(MailboxRole::default(), Vec::new()).await;

    // No stored record and no registry: the lookup fails.
    let failed = node
        .router
        .send(&node.request(), WEEK_SECS, SendMode { keep_proof: true, deposit_first: false })
        .await;
    assert_eq!(failed.receiver_mailbox, ReceiverMailbox::Unknown);

    // A receiver on this node: no record is read.
    let local = node.receiver.service_id();
    node.registry
        .register(
            local.clone(),
            "greeter".to_string(),
            SubstrateEndpoint::NativeHostChannel { service_id: local },
        )
        .await
        .unwrap();
    let same_node = node
        .router
        .send(&node.request(), WEEK_SECS, SendMode { keep_proof: true, deposit_first: false })
        .await;
    assert_eq!(same_node.receiver_mailbox, ReceiverMailbox::Unknown);
}

#[tokio::test]
async fn deposit_first_skips_the_probe_only_for_a_remote_receiver() {
    let node = sender_node(MailboxRole::default(), Vec::new()).await;
    let call = call_for(&node, "k1", true);
    let remote = node.receiver.service_id();

    assert!(node.router.skip_probe(&call, &remote));

    node.registry
        .register(
            remote.clone(),
            "greeter".to_string(),
            SubstrateEndpoint::NativeHostChannel { service_id: remote.clone() },
        )
        .await
        .unwrap();
    assert!(!node.router.skip_probe(&call, &remote), "a same-node receiver keeps the probe");

    let plain = call_for(&node, "k2", false);
    assert!(!node.router.skip_probe(&plain, &remote));
}

#[tokio::test]
async fn a_kept_proof_checks_with_the_receiver_record_facts() {
    let node = outbox_sender_node_with_address(3).await;

    tracked_call(&node, "k1", true).await;

    let status = read_status(&node, "k1").await.unwrap();
    let proof = proof_of(&status);
    assert_eq!(proof.proof_version, DEPOSIT_PROOF_VERSION);
    assert_eq!(proof.destination, node.receiver.service_id());
    assert_eq!(proof.sender, substrate::derive_did_key(&node.sender_master.public_key()));
    let checked = check_proof(&node, &proof);
    assert!(checked.final_outcome.is_none());
}

#[tokio::test]
async fn a_delivered_receipt_is_added_to_the_kept_proof() {
    let node = outbox_sender_node_with_address(3).await;
    tracked_call(&node, "k1", true).await;
    node.receiver_delivers().await;
    make_parked_rows_due(&node).await;

    node.router.drain_outboxes_once().await;

    let status = read_status(&node, "k1").await.unwrap();
    assert_eq!(status.state, QueuedState::Delivered);
    let proof = proof_of(&status);
    assert!(proof.final_receipt.is_some(), "the signed delivery joins the proof");
    let checked = check_proof(&node, &proof);
    assert!(checked.final_outcome.is_some());
}

#[tokio::test]
async fn a_receipt_that_cannot_be_trusted_sends_the_next_attempt_direct_first() {
    use syneroym_core::dht_registry::{RevocationReason, RevokedKey};

    let node = outbox_sender_node_with_address(3).await;
    tracked_call(&node, "k1", true).await;
    assert_eq!(node.mailbox.count("deposit"), 1);

    // A receipt judge refuses sends the row back to direct attempts.
    node.receiver_delivers().await;
    node.router_anchors.revoked.lock().unwrap().push(
        RevokedKey::new(node.receiver.cert.temporary_did.clone(), 0, 0, RevocationReason::Retired)
            .unwrap(),
    );
    make_parked_rows_due(&node).await;
    node.router.drain_outboxes_once().await;
    assert_eq!(read_status(&node, "k1").await.unwrap().state, QueuedState::Pending);

    // The first deposit is already made, so the next attempt is direct
    // first. It fails, and a second deposit follows.
    node.hop.outcomes.lock().unwrap().push_back(MockOutcome::Transport);
    node.router.drain_outboxes_once().await;

    assert_eq!(node.hop.call_count(), 1, "the direct attempt runs first");
    let status = read_status(&node, "k1").await.unwrap();
    assert_eq!(status.state, QueuedState::Deposited);
    assert_eq!(status.deposit_proofs.len(), 2, "a second deposit keeps a second proof");
}

#[tokio::test]
async fn a_tracked_call_whose_probe_delivered_reads_delivered() {
    let node = outbox_sender_node_with_address(3).await;
    node.hop.outcomes.lock().unwrap().push_back(MockOutcome::Success(json!("ok")));

    node.router.enqueue(call_for(&node, "k1", false)).await.unwrap();

    assert_eq!(node.hop.call_count(), 1);
    assert!(rows(&node).await.is_empty(), "a delivered probe leaves no row");
    let status = read_status(&node, "k1").await.unwrap();
    assert_eq!(status.state, QueuedState::Delivered);
    assert_eq!(status.receiver_mailbox, ReceiverMailbox::Mailbox(node.mailbox_did.clone()));
    assert!(status.deposit_proofs.is_empty());
}

#[tokio::test]
async fn a_tracked_call_whose_probe_delivered_without_mailbox_records_no_mailbox() {
    let node = outbox_sender_node_with_address_no_mailbox(3).await;
    node.hop.outcomes.lock().unwrap().push_back(MockOutcome::Success(json!("ok")));

    node.router.enqueue(call_for(&node, "k1", false)).await.unwrap();

    let status = read_status(&node, "k1").await.unwrap();
    assert_eq!(status.state, QueuedState::Delivered);
    assert_eq!(status.receiver_mailbox, ReceiverMailbox::NoMailbox);
}

#[tokio::test]
async fn a_tracked_call_whose_probe_retried_reads_pending() {
    let node = outbox_sender_node_with_address(3).await;
    node.hop.outcomes.lock().unwrap().push_back(MockOutcome::Transport);

    node.router.enqueue(call_for(&node, "k1", false)).await.unwrap();

    assert_eq!(rows(&node).await.len(), 1, "a retryable probe stores the call");
    let status = read_status(&node, "k1").await.unwrap();
    assert_eq!(status.state, QueuedState::Pending);
    assert!(status.deposit_proofs.is_empty());
}

#[tokio::test]
async fn a_terminal_probe_answer_leaves_no_status_row() {
    let node = outbox_sender_node_with_address(3).await;
    node.hop
        .outcomes
        .lock()
        .unwrap()
        .push_back(MockOutcome::Callee { code: -32001, message: "no".to_string() });

    let refused = node.router.enqueue(call_for(&node, "k1", false)).await;
    assert!(refused.is_err(), "a terminal probe answer goes to the guest");
    assert!(read_status(&node, "k1").await.is_none());
}

#[tokio::test]
async fn an_unknown_key_and_a_missing_outbox_answer_none() {
    let node = outbox_sender_node(3).await;
    assert!(read_status(&node, "nothing").await.is_none());

    let other = "did:key:zNoQueue";
    assert!(node.router.queued_status(other, "k").await.unwrap().is_none());
    assert!(!node.outbox.as_ref().unwrap().queue_file_exists(other));
}

#[tokio::test]
async fn an_unsigned_stored_receipt_keeps_no_proof() {
    let node = outbox_sender_node_with_address(3).await;
    node.mailbox.strip_stored_proof();

    tracked_call(&node, "k1", true).await;

    let status = read_status(&node, "k1").await.unwrap();
    assert_eq!(status.state, QueuedState::Deposited);
    assert!(status.deposit_proofs.is_empty(), "an unsigned receipt earns no proof");
}

#[tokio::test]
async fn a_probe_that_ran_the_call_already_reads_delivered() {
    let node = outbox_sender_node_with_address(3).await;
    node.hop.outcomes.lock().unwrap().push_back(MockOutcome::Callee {
        code: CALL_RESULT_NOT_RETAINED_RPC_CODE,
        message: "already ran, result too large".to_string(),
    });

    node.router.enqueue(call_for(&node, "k1", false)).await.unwrap();

    let status = read_status(&node, "k1").await.unwrap();
    assert_eq!(status.state, QueuedState::Delivered);
}

async fn settled_at(node: &SenderNode, key: &str) -> Option<i64> {
    let queue = queue_of(node).await;
    queue
        .transaction(|tx, _| {
            Ok(tx
                .query_row(
                    "SELECT settled_at_ms FROM queued_status WHERE idempotency_key = ?1",
                    [key],
                    |row| row.get::<_, Option<i64>>(0),
                )
                .unwrap_or(None))
        })
        .unwrap()
}

#[tokio::test]
async fn a_replayed_dead_letter_reads_pending_again() {
    let node = outbox_sender_node_without_mailbox(2).await;
    node.router.enqueue(call_for(&node, "k1", false)).await.unwrap();
    for _ in 0..4 {
        node.router.drain_outboxes_once().await;
        time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(read_status(&node, "k1").await.unwrap().state, QueuedState::GivenUp);
    assert!(settled_at(&node, "k1").await.is_some());

    let id = dead_letters(&node).await[0].id as u64;
    node.outbox.as_ref().unwrap().replay_dead_letter(SENDER, id).await.unwrap();

    let status = read_status(&node, "k1").await.unwrap();
    assert_eq!(status.state, QueuedState::Pending);
    assert_eq!(settled_at(&node, "k1").await, None, "a live row has no end time");
}

#[tokio::test]
async fn replaying_an_untracked_dead_letter_creates_no_status_row() {
    let node = outbox_sender_node_without_mailbox(2).await;
    let mut call = call_for(&node, "plain", false);
    call.tracked = false;
    node.router.enqueue(call).await.unwrap();
    for _ in 0..4 {
        node.router.drain_outboxes_once().await;
        time::sleep(Duration::from_millis(20)).await;
    }
    let letters = dead_letters(&node).await;
    assert_eq!(letters.len(), 1);

    node.outbox.as_ref().unwrap().replay_dead_letter(SENDER, letters[0].id as u64).await.unwrap();

    assert!(
        read_status(&node, "plain").await.is_none(),
        "a plain enqueue keeps no status row even after a replay"
    );
}

#[tokio::test]
async fn a_signed_rejection_that_does_not_verify_keeps_no_final_receipt() {
    let node = outbox_sender_node_with_address(3).await;
    tracked_call(&node, "k1", true).await;
    node.receiver_rejects_as_not_eligible().await;
    node.mailbox.corrupt_status_signature();
    make_parked_rows_due(&node).await;

    node.router.drain_outboxes_once().await;

    let status = read_status(&node, "k1").await.unwrap();
    assert_eq!(status.state, QueuedState::Pending, "a bad signature retries");
    let proof = proof_of(&status);
    assert!(proof.final_receipt.is_none(), "a receipt that does not verify never joins the proof");
}

#[tokio::test]
async fn a_tracked_row_past_the_row_age_reads_given_up() {
    let node = outbox_sender_node_with_address_no_mailbox(3).await;
    node.router.enqueue(call_for(&node, "k1", false)).await.unwrap();
    let queue = queue_of(&node).await;
    queue
        .transaction(|tx, _| {
            tx.execute("UPDATE outbox SET created_at = ?1", [now_ms() - MAX_ROW_AGE_MS - 1])?;
            Ok(())
        })
        .unwrap();

    node.router.drain_outboxes_once().await;

    assert_eq!(read_status(&node, "k1").await.unwrap().state, QueuedState::GivenUp);
}

#[tokio::test]
async fn a_tracked_row_of_an_undeployed_service_reads_given_up() {
    let node = outbox_sender_node(3).await;
    tracked_call(&node, "k1", true).await;
    assert_eq!(read_status(&node, "k1").await.unwrap().state, QueuedState::Deposited);

    node.registry.remove(SENDER, "caller-iface").await.unwrap();
    node.registry.remove_owner(SENDER).await.unwrap();
    node.registry.remove_instance_cert(SENDER).await.unwrap();
    make_parked_rows_due(&node).await;
    node.router.drain_outboxes_once().await;

    assert_eq!(read_status(&node, "k1").await.unwrap().state, QueuedState::GivenUp);
}

#[tokio::test]
async fn a_plain_enqueue_writes_no_status_row() {
    let node = outbox_sender_node_with_address(3).await;
    let mut call = call_for(&node, "plain", false);
    call.tracked = false;

    node.router.enqueue(call).await.unwrap();
    node.router.drain_outboxes_once().await;

    assert!(read_status(&node, "plain").await.is_none());
}

#[tokio::test]
async fn a_signed_rejection_ends_the_call_rejected() {
    let node = outbox_sender_node_with_address(3).await;
    tracked_call(&node, "k1", true).await;
    node.receiver_rejects_as_not_eligible().await;
    make_parked_rows_due(&node).await;

    node.router.drain_outboxes_once().await;

    let status = read_status(&node, "k1").await.unwrap();
    match &status.state {
        QueuedState::Rejected { code, signed } => {
            assert_eq!(code, "not_eligible");
            assert!(*signed);
        }
        other => panic!("expected a signed rejection, got {other:?}"),
    }
    assert_eq!(dead_letters(&node).await.len(), 1);
    let proof = proof_of(&status);
    assert!(proof.final_receipt.is_some(), "the rejection joins the proof");
}

#[tokio::test]
async fn an_unsigned_rejection_keeps_its_proof_and_then_ends_through_direct() {
    let node = outbox_sender_node_with_address(3).await;
    tracked_call(&node, "k1", true).await;

    // The receiver's service answered an error, so the mailbox stores an
    // unsigned `call_failed`.
    node.receiver_acks_call_failed().await;
    make_parked_rows_due(&node).await;
    node.router.drain_outboxes_once().await;

    let status = read_status(&node, "k1").await.unwrap();
    assert_eq!(status.state, QueuedState::Pending, "an unsigned rejection retries");
    let proof = proof_of(&status);
    assert!(matches!(proof.final_receipt, Some(Receipt::Rejected { .. })));

    // The next attempt is direct first, and its error ends the call.
    node.hop
        .outcomes
        .lock()
        .unwrap()
        .push_back(MockOutcome::Callee { code: -32001, message: "no".to_string() });
    node.router.drain_outboxes_once().await;

    let status = read_status(&node, "k1").await.unwrap();
    assert_eq!(status.state, QueuedState::Rejected { code: "call_failed".into(), signed: false });
    assert_eq!(dead_letters(&node).await.len(), 1);
}
