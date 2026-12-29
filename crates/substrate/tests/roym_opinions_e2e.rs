#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, dead_code)]
//! Opinions about a deal on real nodes, where each record is signed in the
//! owner's name. A customer on one node buys from another, whose exchange takes
//! what each of them writes about the other.

use roymctl::commands::roym::backup::BackupCommands;
use rustls::crypto::aws_lc_rs;
use serde_json::{Value, json};
use syneroym_identity::Identity;
use tempfile::TempDir;

mod common;

use common::{
    roym::{RoymNode as Node, roym_artifacts_present, wait_delivered, wait_until},
    roym_flow::{MixedFixture, setup_mixed_fixture},
    roym_reputation::{SEND_WAIT, a_done_deal, accepted, node, queued, restore, roymctl_backup},
};

/// Pays for the work, which leaves no commitment of the deal open, and syncs
/// until both sides see it closed.
async fn end_the_work(f: &MixedFixture, agreement: &str) {
    let (buyer, seller) = (&f.node_x, &f.node_y);
    let payment = json!({ "agreement": agreement, "commitment_id": "c2" });
    for (node, conversation, method) in [
        (seller, &f.conv_y, "payment.request"),
        (buyer, &f.conv_x, "payment.acknowledge"),
        (seller, &f.conv_y, "payment.acknowledge"),
    ] {
        node.rpc_ok("transaction.sync", json!({ "conversation": conversation })).await;
        let sent = node.rpc_ok(method, payment.clone()).await;
        assert!(wait_delivered(node, sent["message_id"].as_str().unwrap()).await, "{method}");
    }
    let ended = wait_until(SEND_WAIT, || async {
        let mut both = true;
        for (node, conversation) in [(&f.node_y, &f.conv_y), (&f.node_x, &f.conv_x)] {
            node.rpc_ok("transaction.sync", json!({ "conversation": conversation })).await;
            let got = node.rpc_ok("agreement.get", json!({ "quote_record_id": agreement })).await;
            both &= got["state"] == "closed";
        }
        both
    })
    .await;
    assert!(ended, "the deal closes on both nodes");
}

async fn write_opinion(node: &Node, agreement: &str, rating: u8, text: &str) -> String {
    let params = json!({
        "agreement": agreement,
        "rating": rating,
        "text": { "lang": "en", "text": text },
    });
    queued(node, "transaction.write-opinion", params).await
}

/// What the home exchange of the deal tells the owner of `node`.
async fn state_of(node: &Node, home: &str, agreement: &str) -> Value {
    let params = json!({ "agreement": agreement, "home_exchange": home });
    node.rpc_ok("exchange.read-opinion-state", params).await
}

/// Every part of what the exchange of `node` exports, by section.
async fn exported(node: &Node) -> Value {
    let part = node.rpc_ok("exchange.export-evidence", json!({})).await;
    assert!(part["next_cursor"].is_null(), "one part holds one deal: {part}");
    part["bundle"]["sections"].clone()
}

#[tokio::test(flavor = "multi_thread")]
async fn two_parties_write_read_each_other_and_the_exchange_keeps_it_in_a_backup() {
    let _guard = common::serial_guard().await;
    let _ = aws_lc_rs::default_provider().install_default();
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let mut f = setup_mixed_fixture().await;
    let agreement = a_done_deal(&f).await;
    end_the_work(&f, &agreement).await;
    let (buyer, seller) = (&f.node_x, &f.node_y);
    let home = seller.dids["exchange"].clone();

    let bought = write_opinion(buyer, &agreement, 2, "Cleared on the day.").await;
    accepted(buyer, &bought).await;
    let sold = write_opinion(seller, &agreement, 1, "Paid later than agreed.").await;
    accepted(seller, &sold).await;

    for (node, mine, theirs) in [(buyer, &bought, &sold), (seller, &sold, &bought)] {
        let read = state_of(node, &home, &agreement).await;
        assert_eq!(read["state"], "revealed", "{read}");
        assert_eq!(read["mine"]["record_id"], mine.as_str(), "{read}");
        assert_eq!(read["theirs"]["record_id"], theirs.as_str(), "{read}");
        assert_eq!(read["mine"]["state"], "checked", "{read}");
        assert_eq!(read["theirs"]["state"], "checked", "{read}");
    }

    let before = exported(seller).await;
    assert_eq!(before["opinions"].as_array().map(Vec::len), Some(2), "{before}");
    let owner = Identity::from_bytes(&seller.owner.to_bytes());
    let files = TempDir::new().unwrap();
    let master = files.path().join("master.key");
    owner.save_to_path(&master).unwrap();
    let [archive, key_file] = ["archive.json", "recovery.key"].map(|name| files.path().join(name));
    let host = seller.web_host_header();
    roymctl_backup(seller, files.path(), |gateway_url| BackupCommands::Create {
        master,
        out: archive.clone(),
        recovery_key_out: Some(key_file.clone()),
        gateway_url,
        host: Some(host),
    })
    .await;
    f.node_y.stop(None).await;

    let clean = TempDir::new().unwrap();
    let mut restored = node(clean.path(), &owner).await;
    restore(&restored, files.path(), archive, key_file).await;
    assert_eq!(exported(&restored).await, before);
    restored.stop(None).await;
}

/// The kind and state of the final proof in what a node says about a deal.
async fn final_proof_state(node: &Node, agreement: &str) -> Option<String> {
    let out = node.rpc_ok("transaction.outcome", json!({ "agreement": agreement })).await;
    let records = out["records"].as_array()?;
    let proof = records.iter().find(|record| record["kind"] == "final-proof")?;
    proof["state"].as_str().map(str::to_string)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_final_proof_gives_the_party_who_has_not_written_more_time() {
    let _guard = common::serial_guard().await;
    let _ = aws_lc_rs::default_provider().install_default();
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let f = setup_mixed_fixture().await;
    let agreement = a_done_deal(&f).await;
    end_the_work(&f, &agreement).await;
    let (buyer, seller) = (&f.node_x, &f.node_y);
    let home = seller.dids["exchange"].clone();
    let sold = write_opinion(seller, &agreement, 2, "Good to work with.").await;
    accepted(seller, &sold).await;

    buyer.rpc_ok("transaction.drive", json!({})).await;
    let watched = buyer.rpc_ok("exchange.deal-watches", json!({ "agreements": [agreement] })).await;
    assert_eq!(watched["watches"][0]["agreement"], agreement.as_str(), "{watched}");
    // What a person who opens the deal does. It tells the node that the other
    // party wrote, without waiting for the node's own daily question.
    let read = state_of(buyer, &home, &agreement).await;
    assert_eq!(read["other_wrote"], true, "{read}");
    assert_eq!(read["window_set_by"], "cap", "{read}");
    assert!(read["theirs"].is_null(), "sealed: {read}");

    let signed = wait_until(SEND_WAIT, || async {
        buyer.rpc_ok("transaction.drive", json!({})).await;
        final_proof_state(buyer, &agreement).await.as_deref() == Some("accepted")
    })
    .await;

    assert!(signed, "{:?}", final_proof_state(buyer, &agreement).await);
    let read = state_of(buyer, &home, &agreement).await;
    assert_eq!(read["window_set_by"], "final-proof", "{read}");
}
