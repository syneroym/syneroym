//! What the tests of records about deals share: an exchange open to every
//! publisher, a deal that is done between two nodes, the sends that wait for a
//! receipt, and the backup that `roymctl roym backup` makes.

use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use roymctl::commands::{
    roym::backup::{self, BackupCommands},
    session::{self, SessionCommands},
};
use serde_json::{Value, json};
use syneroym_identity::Identity;
use syneroym_roym_core::{services, transaction::DEFAULT_DATA_USE_NOTICE};
use syneroym_sdk::SyneroymClient;
use tokio::time;

use super::{
    roym::{RoymNode as Node, fast_conversation_role, wait_delivered, wait_until},
    roym_flow::{MixedFixture, accept_quote, quote_terms, send_quote},
    roym_match::publish_offering_to,
};

/// How long a record may wait for the exchange to sign its receipt.
pub const RECEIPT_WAIT: Duration = Duration::from_secs(90);
/// How long a send may take from one node to the receipt of another. A record
/// that waits for its receipt is sent again after a minute, then after longer.
pub const SEND_WAIT: Duration = Duration::from_secs(360);

/// One call from a stranger to the exchange of `node`. A new record has no
/// receipt yet, so the call is sent again until the exchange's own wake signed
/// it, as a sender does.
pub async fn from_elsewhere(node: &Node, method: &str, envelope: &str) -> Value {
    let mut client = SyneroymClient::new_with_identity(
        node.dids["exchange"].clone(),
        node.registry_url.clone(),
        Identity::generate().unwrap(),
    )
    .with_registry_dht(false);
    client.connect().await.expect("connect to the exchange");
    let call = json!({ "method": method, "params": { "envelope": envelope } }).to_string();
    let started = Instant::now();
    let reply = loop {
        let response = client
            .request(services::EXCHANGE.interface, "invoke", json!([call]))
            .await
            .expect("call the exchange");
        let reply = response.result.as_str().expect("a reply string");
        let reply: Value = serde_json::from_str(reply).expect("a JSON reply");
        if reply["error"]["data"]["code"] != "receipt-pending" || started.elapsed() > RECEIPT_WAIT {
            break reply;
        }
        time::sleep(Duration::from_millis(500)).await;
    };
    client.shutdown().await.ok();
    assert!(reply.get("error").is_none(), "{method}: {reply}");
    reply["result"].clone()
}

pub async fn node(dir: &Path, owner: &Identity) -> Node {
    let owner = Identity::from_bytes(&owner.to_bytes());
    let role = fast_conversation_role(3600);
    Node::boot_ready("node", dir.to_path_buf(), None, owner, role).await
}

/// Settings under which the exchange of `node` takes every publisher.
pub async fn open_exchange(node: &Node) {
    node.rpc_ok(
        "exchange.set-settings",
        json!({
            "name": "Guild",
            "rules": "r",
            "area": [],
            "categories": ["gardening"],
            "support_contact": "s@example.org",
            "dispute_path": "d",
            "retention_secs": 2_592_000,
            "policy": { "mode": "open" },
        }),
    )
    .await;
}

/// `roymctl session login --method local`, then `roymctl roym backup`.
pub async fn roymctl_backup(
    node: &Node,
    dir: &Path,
    command: impl FnOnce(String) -> BackupCommands,
) {
    let login = SessionCommands::Login {
        gateway_url: node.gateway_url.clone(),
        method: "local".to_string(),
        session_key_file: None,
        identity: Some("owner".to_string()),
        registry_url: None,
        expires_hours: 1,
    };
    session::handle(&login, dir, None).await.expect("log in");
    backup::handle_backup(&command(node.gateway_url.clone()), dir, None, None)
        .await
        .expect("roymctl roym backup");
}

pub async fn restore(node: &Node, dir: &Path, archive: PathBuf, key_file: PathBuf) {
    let host = node.web_host_header();
    roymctl_backup(node, dir, |gateway_url| BackupCommands::RestoreData {
        r#in: archive,
        recovery_key: None,
        recovery_key_file: Some(key_file),
        gateway_url,
        host: Some(host),
    })
    .await;
}

/// Node X is the customer and node Y the seller, whose own exchange is the home
/// exchange of the deal between them. Y has delivered and X has confirmed it.
/// Returns the agreement.
pub async fn a_done_deal(f: &MixedFixture) -> String {
    let (buyer, seller) = (&f.node_x, &f.node_y);
    let exchange = seller.dids["exchange"].clone();
    open_exchange(seller).await;
    let (intent_id, _) =
        publish_offering_to(seller, &exchange, "clearing", "gardening", "Clearing", "Waste").await;
    let sent = buyer
        .rpc_ok(
            "enquiry.set",
            json!({
                "conversation": f.conv_x,
                "description": { "lang": "en", "text": "My garden, please" },
                "categories": ["gardening"],
                "intent_id": intent_id,
                "found_at": exchange,
                "data_use_notice": DEFAULT_DATA_USE_NOTICE,
            }),
        )
        .await;
    assert!(wait_delivered(buyer, sent["message_id"].as_str().unwrap()).await, "enquiry");
    seller.rpc_ok("transaction.sync", json!({ "conversation": f.conv_y })).await;

    let mut terms = quote_terms("Seller", 4_000);
    terms["intent_id"] = json!(intent_id);
    let enquiry = sent["record_id"].as_str().unwrap();
    let agreement = send_quote(seller, enquiry, "", "", terms).await;
    accept_quote(buyer, &f.conv_x, &agreement).await;
    wait_for_agreement(f, &agreement).await;

    let fulfilment = json!({ "agreement": agreement, "commitment_id": "c1" });
    for (node, conversation) in [(seller, &f.conv_y), (buyer, &f.conv_x)] {
        node.rpc_ok("transaction.sync", json!({ "conversation": conversation })).await;
        let signed = node.rpc_ok("fulfilment.sign", fulfilment.clone()).await;
        assert!(wait_delivered(node, signed["message_id"].as_str().unwrap()).await, "signed");
    }
    seller.rpc_ok("transaction.sync", json!({ "conversation": f.conv_y })).await;
    agreement
}

/// Both sides sync until both hold the two halves of the agreement.
pub async fn wait_for_agreement(f: &MixedFixture, agreement: &str) {
    let formed = wait_until(Duration::from_secs(90), || async {
        let mut both = true;
        for (node, conversation) in [(&f.node_y, &f.conv_y), (&f.node_x, &f.conv_x)] {
            node.rpc_ok("transaction.sync", json!({ "conversation": conversation })).await;
            let got = node.rpc_ok("agreement.get", json!({ "quote_record_id": agreement })).await;
            both &= got["state"] == "agreed";
        }
        both
    })
    .await;
    assert!(formed, "the agreement forms on both nodes");
}

/// What `node`'s exchange says about one record it has to send.
pub async fn send_of(node: &Node, record_id: &str) -> Value {
    let sends =
        node.rpc_ok("exchange.reputation-sends", json!({ "record_ids": [record_id] })).await;
    sends["sends"][0].clone()
}

/// Waits until the send has a receipt, which the home exchange signs later.
pub async fn accepted(node: &Node, record_id: &str) {
    let done = wait_until(SEND_WAIT, || async {
        let send = send_of(node, record_id).await;
        assert_ne!(send["state"], "stopped", "{send}");
        send["state"] == "accepted"
    })
    .await;
    assert!(done, "no receipt: {}", send_of(node, record_id).await);
    // Takes the receipt into the deal, so the next record can replace it.
    node.rpc_ok("transaction.drive", json!({})).await;
}

/// Signs and queues one record of a deal, and returns its id.
pub async fn queued(node: &Node, method: &str, params: Value) -> String {
    let out = node.rpc_ok(method, params).await;
    assert_eq!(out["left_out"].as_array().map_or(0, Vec::len), 0, "{method}: {out}");
    out["record_id"].as_str().expect("a record id").to_string()
}
