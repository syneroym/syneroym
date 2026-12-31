#![allow(
    clippy::cognitive_complexity,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    dead_code
)]
//! Showing a deal and a standing card to another person, on three nodes with
//! real signatures and addresses.

use std::time::Duration;

use rustls::crypto::aws_lc_rs;
use serde_json::{Value, json};

mod common;

use common::{
    roym::{RoymNode as Node, boot_pair, roym_artifacts_present, wait_until},
    roym_contacts::formed_deal,
    roym_want::{boot_third, open_direct, profile_set, sync},
};

/// Bob shows Alice the deal and then the standing card.
async fn shows_both(bob: &Node, alice: &Node, chitra: &Node, agreement: &str) {
    let listed = bob.rpc_ok("transaction.showable-deals", json!({})).await;
    assert_eq!(listed["deals"][0]["agreement"], agreement, "{listed}");
    assert_eq!(listed["deals"][0]["other_did"], chitra.owner_did(), "{listed}");
    let numbers = bob.rpc_ok("transaction.standing-card", json!({})).await;
    assert_eq!(numbers["agreements"], 1, "{numbers}");
    assert_eq!(numbers["distinct_counterparties"], 1, "{numbers}");

    let conv = open_direct(bob, alice).await;
    let items =
        [json!({ "kind": "deal", "agreement": agreement }), json!({ "kind": "standing-card" })];
    for item in items {
        let params = json!({ "conversation": conv, "item": item });
        let sent = bob.rpc_ok("transaction.show", params).await;
        assert_eq!(sent["sent"], true, "{sent}");
    }
}

/// What Alice reads of Bob, once both cards arrived.
async fn reads_both(alice: &Node, bob: &Node) -> Value {
    let conv = open_direct(alice, bob).await;
    let params = json!({ "subject_did": bob.owner_did() });
    let arrived = wait_until(Duration::from_secs(60), || async {
        sync(alice, &conv).await;
        let read = alice.rpc_ok("transaction.shown-records", params.clone()).await;
        read["deals"].as_array().is_some_and(|rows| rows.len() == 1)
            && read["standing_card"].is_object()
    })
    .await;
    assert!(arrived, "Alice has both records");
    alice.rpc_ok("transaction.shown-records", params).await
}

#[tokio::test]
async fn a_person_shows_a_deal_and_a_standing_card() {
    let _guard = common::serial_guard().await;
    let _ = aws_lc_rs::default_provider().install_default();
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let (alice, bob) = boot_pair().await;
    profile_set(&alice, "Alice").await;
    profile_set(&bob, "Bob").await;
    let chitra = boot_third(&alice.registry_url, "Chitra").await;
    let agreement = formed_deal(&bob, &chitra).await;

    shows_both(&bob, &alice, &chitra, &agreement).await;
    let read = reads_both(&alice, &bob).await;

    let deal = &read["deals"][0]["view"]["deal"];
    assert_eq!(deal["agreement"], agreement, "{read}");
    assert_eq!(deal["quote_author_did"], bob.owner_did(), "{read}");
    assert_eq!(deal["counterparty_did"], chitra.owner_did(), "{read}");
    assert_eq!(read["standing_card"]["agreements"], 1, "{read}");
    assert_eq!(read["standing_card"]["distinct_counterparties"], 1, "{read}");
}
