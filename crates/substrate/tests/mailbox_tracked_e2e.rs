#![allow(clippy::cognitive_complexity, clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The tracked send path end to end across real substrates: a guest queues a
//! tracked call with "deposit first", the call waits at a real mailbox, and
//! the sender's kept proof checks against the receiver's published record.
//! When the receiver comes back, its pull delivers the call and the signed
//! receipt joins the proof.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use common::{
    mailbox_receiver::MailboxReceiver,
    mailbox_world::{Options, world},
    outbox::{deploy_wasm_guest, guest_run},
};
use serde_json::json;
use syneroym_core::{dht_registry::RegistryClient, test_constants};
use syneroym_identity::Identity;
use syneroym_mailbox_format::{
    CheckedDeposit, DepositProof, ExpectedCall, Receipt, ReceiverMailbox as ProofMailbox,
};
use syneroym_signed_record::EmptyRevocations;
use syneroym_wit_interfaces::proxy::syneroym::proxy::queued::{CallStatus, QueuedState};
use tokio::time;

mod common;

const FIXTURE_INTERFACE: &str = "syneroym-test:dual-build-fixture/test-driver@0.1.0";

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs()
}

fn status_of(answer: &serde_json::Value) -> Option<CallStatus> {
    // The guest's `run` answers its JSON document as a string.
    let document = match answer {
        serde_json::Value::String(text) => serde_json::from_str(text).ok()?,
        other => other.clone(),
    };
    serde_json::from_value(document["ok"]["status"].clone()).ok().flatten()
}

async fn read_status(node: &common::SubstrateNode, guest: &str, key: &str) -> Option<CallStatus> {
    let request = json!({ "op": "tracked-status", "idempotency_key": key }).to_string();
    let answer = guest_run(node, guest, FIXTURE_INTERFACE, &request).await.ok()?;
    status_of(&answer)
}

async fn wait_for_state(
    node: &common::SubstrateNode,
    guest: &str,
    key: &str,
    wanted: fn(&QueuedState) -> bool,
) -> CallStatus {
    for _ in 0..90 {
        if let Some(status) = read_status(node, guest, key).await
            && wanted(&status.state)
        {
            return status;
        }
        time::sleep(Duration::from_secs(1)).await;
    }
    panic!("the call never reached the wanted state")
}

/// Checks `proof` against the receiver's published record.
async fn check_proof(
    sender: &common::SubstrateNode,
    receiver_id: &str,
    proof: &DepositProof,
) -> CheckedDeposit {
    let registry = RegistryClient::new(false, Some(sender.registry_url().to_string()));
    let record = registry.lookup(receiver_id, false).await.expect("the receiver's record");
    let mailbox = record.info.mailbox.as_ref().expect("the receiver has a mailbox");
    proof
        .check(
            ProofMailbox {
                destination: receiver_id,
                mailbox: &mailbox.service_id,
                key: &mailbox.key,
                signed_at_secs: now_secs() - 300,
                not_after_secs: record.info.not_after,
            },
            ExpectedCall { interface: FIXTURE_INTERFACE, method: "run" },
            &EmptyRevocations,
            now_secs(),
        )
        .expect("the deposit proof checks against the receiver's record")
}

/// What the receiver's deployed guest read from `invocation.delivery`.
async fn receiver_delivery(node: &common::SubstrateNode, receiver_id: &str) -> serde_json::Value {
    let answer = guest_run(
        node,
        receiver_id,
        FIXTURE_INTERFACE,
        &json!({ "op": "read-delivery" }).to_string(),
    )
    .await
    .expect("the receiver's delivery log must answer");
    let document: serde_json::Value = match &answer {
        serde_json::Value::String(text) => serde_json::from_str(text).unwrap(),
        other => other.clone(),
    };
    document["ok"]["delivery"].clone()
}

#[tokio::test]
async fn a_tracked_call_is_deposited_with_a_proof_and_then_delivered() {
    let mut world = world(Options::standard()).await;

    let wasm = std::fs::read(test_constants::dual_build_fixture_wasm_path())
        .expect("the dual-build fixture wasm must be built");
    let master = Identity::generate().unwrap();
    let guest =
        deploy_wasm_guest(world.sender_mut(), &master, wasm.clone(), FIXTURE_INTERFACE).await;

    // The receiver is the same fixture, so its answer to `delivery` is what
    // the tracked call carries into the deployed guest.
    let receiver = MailboxReceiver::new();
    let receiver_id = receiver.service_id();
    let method = format!("{FIXTURE_INTERFACE}#run");
    receiver
        .deploy_with_methods(
            world.receiver_node(),
            world.mailbox_node().did(),
            FIXTURE_INTERFACE,
            wasm,
            &[method.as_str()],
        )
        .await;
    world.stop_receiver().await;

    let key = "tracked-1";
    let request = serde_json::to_string(&json!([r#"{"op":"delivery"}"#])).unwrap();
    let enqueue = json!({
        "op": "tracked-enqueue",
        "name": receiver_id,
        "interface": FIXTURE_INTERFACE,
        "method": "run",
        "params": request,
        "idempotency_key": key,
        "deposit_first": true,
    })
    .to_string();
    guest_run(world.sender(), &guest, FIXTURE_INTERFACE, &enqueue).await.unwrap();

    let deposited = wait_for_state(world.sender(), &guest, key, |state| {
        matches!(state, QueuedState::Deposited)
    })
    .await;
    assert_eq!(deposited.deposit_proofs.len(), 1, "one proof for one deposit");

    let proof: DepositProof = serde_json::from_str(&deposited.deposit_proofs[0]).unwrap();
    let checked = check_proof(world.sender(), &receiver_id, &proof).await;
    assert!(checked.final_outcome.is_none(), "no final receipt yet");

    world.restart_receiver().await;
    // The restart redeploys the greeter only; the fixture receiver keeps its
    // master and mailbox key, so it is deployed again on the new node.
    receiver
        .deploy_with_methods(
            world.receiver_node(),
            world.mailbox_node().did(),
            FIXTURE_INTERFACE,
            std::fs::read(test_constants::dual_build_fixture_wasm_path()).unwrap(),
            &[method.as_str()],
        )
        .await;
    world.receiver_node().substrate_client.mailbox_pull_now().await.expect("the pull must answer");

    let delivered = wait_for_state(world.sender(), &guest, key, |state| {
        matches!(state, QueuedState::Delivered)
    })
    .await;
    let proof: DepositProof = serde_json::from_str(&delivered.deposit_proofs[0]).unwrap();
    assert!(proof.final_receipt.is_some(), "the signed receipt joins the proof");
    let checked = check_proof(world.sender(), &receiver_id, &proof).await;
    assert!(checked.final_outcome.is_some());

    // The receiver's guest read the delivery, and its stored time is the
    // proof's.
    let seen = receiver_delivery(world.receiver_node(), &receiver_id).await;
    assert_eq!(seen["mailbox"], json!(world.mailbox_node().did()));
    let stored_at = match &proof.stored_receipt {
        Receipt::Stored { at_secs, .. } => *at_secs,
        other => panic!("not a stored receipt: {other:?}"),
    };
    assert_eq!(seen["stored_at_secs"], json!(stored_at));
}
