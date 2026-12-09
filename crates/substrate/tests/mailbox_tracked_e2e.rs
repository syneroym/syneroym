#![allow(clippy::cognitive_complexity, clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The tracked send path end to end across real substrates: a guest queues a
//! tracked call with "deposit first", the call waits at a real mailbox, and
//! the sender's kept proof checks against the receiver's published record.
//! When the receiver comes back, its pull delivers the call and the signed
//! receipt joins the proof.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use common::{
    mailbox_world::{Options, world},
    outbox::{deploy_wasm_guest, guest_run},
};
use serde_json::json;
use syneroym_core::{dht_registry::RegistryClient, test_constants};
use syneroym_identity::Identity;
use syneroym_mailbox_format::{DepositProof, ExpectedCall, ReceiverMailbox as ProofMailbox};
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

#[tokio::test]
async fn a_tracked_call_is_deposited_with_a_proof_and_then_delivered() {
    let mut world = world(Options::standard()).await;
    world.stop_receiver().await;

    let wasm = std::fs::read(test_constants::dual_build_fixture_wasm_path())
        .expect("the dual-build fixture wasm must be built");
    let master = Identity::generate().unwrap();
    let guest = deploy_wasm_guest(world.sender_mut(), &master, wasm, FIXTURE_INTERFACE).await;

    let receiver = world.receiver_id();
    let key = "tracked-1";
    let enqueue = json!({
        "op": "tracked-enqueue",
        "name": receiver,
        "interface": test_constants::GREETER_INTERFACE_NAME,
        "method": "greet",
        "params": "[\"tracked\"]",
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

    let registry = RegistryClient::new(false, Some(world.sender().registry_url().to_string()));
    let record = registry.lookup(&receiver, false).await.expect("the receiver's record");
    let mailbox = record.info.mailbox.as_ref().expect("the receiver has a mailbox");
    let proof: DepositProof = serde_json::from_str(&deposited.deposit_proofs[0]).unwrap();
    let checked = proof
        .check(
            ProofMailbox {
                destination: &receiver,
                mailbox: &mailbox.service_id,
                key: &mailbox.key,
                signed_at_secs: now_secs() - 300,
                not_after_secs: record.info.not_after,
            },
            ExpectedCall { interface: test_constants::GREETER_INTERFACE_NAME, method: "greet" },
            &EmptyRevocations,
            now_secs(),
        )
        .expect("the deposit proof checks against the receiver's record");
    assert!(checked.final_outcome.is_none(), "no final receipt yet");

    world.restart_receiver().await;
    world.receiver_pulls().await;

    let delivered = wait_for_state(world.sender(), &guest, key, |state| {
        matches!(state, QueuedState::Delivered)
    })
    .await;
    let proof: DepositProof = serde_json::from_str(&delivered.deposit_proofs[0]).unwrap();
    assert!(proof.final_receipt.is_some(), "the signed receipt joins the proof");
    let checked = proof
        .check(
            ProofMailbox {
                destination: &receiver,
                mailbox: &mailbox.service_id,
                key: &mailbox.key,
                signed_at_secs: now_secs() - 300,
                not_after_secs: record.info.not_after,
            },
            ExpectedCall { interface: test_constants::GREETER_INTERFACE_NAME, method: "greet" },
            &EmptyRevocations,
            now_secs(),
        )
        .expect("the delivered proof still checks");
    assert!(checked.final_outcome.is_some());
}
