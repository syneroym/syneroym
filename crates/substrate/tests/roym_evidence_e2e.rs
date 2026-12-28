#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, dead_code)]
//! Evidence at a home exchange on real nodes. A customer on one node buys
//! from another, whose exchange takes what each of them publishes about the
//! deal. What an exchange holds is also carried across an encrypted backup onto
//! a clean installation of the same owner, by the functions `roymctl roym
//! backup` runs.

use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use roymctl::commands::{
    roym::backup::{self, ARCHIVE_INFO, BackupCommands, RoymArchive, data_aad_bytes},
    session::{self, SessionCommands},
};
use rustls::crypto::aws_lc_rs;
use serde_json::{Value, json};
use syneroym_identity::{Identity, backup as identity_backup};
use syneroym_roym_core::{
    deal::CommitmentKind,
    reputation::records::WithdrawalLabel,
    services,
    testing::deal::{DealFixture, EvidenceOptions, Party, ResponseOptions},
    transaction::{DEFAULT_DATA_USE_NOTICE, DealRole},
};
use syneroym_sdk::SyneroymClient;
use tempfile::TempDir;
use tokio::time;

mod common;

use common::{
    roym::{
        RoymNode as Node, fast_conversation_role, roym_artifacts_present, wait_delivered,
        wait_until,
    },
    roym_flow::{MixedFixture, accept_quote, quote_terms, send_quote, setup_mixed_fixture},
    roym_match::publish_offering_to,
};

/// How long a record may wait for the exchange to sign its receipt.
const RECEIPT_WAIT: Duration = Duration::from_secs(90);
/// How long a send may take from one node to the receipt of another. A record
/// that waits for its receipt is sent again after a minute, then after longer.
const SEND_WAIT: Duration = Duration::from_secs(360);

/// One call from a stranger to the exchange of `node`. A new record has no
/// receipt yet, so the call is sent again until the exchange's own wake signed
/// it, as a sender does.
async fn from_elsewhere(node: &Node, method: &str, envelope: &str) -> Value {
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

async fn node(dir: &Path, owner: &Identity) -> Node {
    let owner = Identity::from_bytes(&owner.to_bytes());
    let role = fast_conversation_role(3600);
    Node::boot_ready("node", dir.to_path_buf(), None, owner, role).await
}

/// An exchange on `node` that holds one record with a response and a
/// withdrawal. Returns who it is about.
async fn hold_evidence(node: &Node) -> String {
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
    let deal = DealFixture::between(
        Party::new(),
        Party::new(),
        &node.dids["exchange"],
        &[
            (DealRole::QuoteAuthor, CommitmentKind::Fulfilment),
            (DealRole::Counterparty, CommitmentKind::Fulfilment),
        ],
        1,
    );
    from_elsewhere(node, "exchange.publish", &deal.author.offering("repairs")).await;
    let evidence = deal.evidence(DealRole::Counterparty, EvidenceOptions::default());
    let taken = from_elsewhere(node, "exchange.publish-evidence", &evidence).await;
    assert!(taken["receipt"].is_string(), "{taken}");
    let response = deal.response(DealRole::QuoteAuthor, ResponseOptions::default());
    from_elsewhere(node, "exchange.respond", &response).await;
    let withdrawal = deal.withdrawal(DealRole::Counterparty, WithdrawalLabel::Forgiven);
    from_elsewhere(node, "exchange.withdraw", &withdrawal).await;
    deal.author.did
}

/// `roymctl session login --method local`, then `roymctl roym backup`.
async fn roymctl_backup(node: &Node, dir: &Path, command: impl FnOnce(String) -> BackupCommands) {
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

async fn restore(node: &Node, dir: &Path, archive: PathBuf, key_file: PathBuf) {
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

/// The archive as one made before the evidence parts were part of it.
fn without_evidence_parts(archive: &Path, key_file: &Path, out: &Path) {
    let mut archive: RoymArchive =
        serde_json::from_str(&fs::read_to_string(archive).unwrap()).unwrap();
    let key = fs::read_to_string(key_file).unwrap();
    let key = identity_backup::decode_recovery_key(key.trim()).unwrap();
    let aad =
        data_aad_bytes(archive.archive_version, &archive.subject_did, archive.produced_at_secs);
    let open = identity_backup::open(&archive.data, &key, ARCHIVE_INFO, &aad).unwrap();
    let mut payload: Value = serde_json::from_slice(&open).unwrap();
    let parts = payload.as_object_mut().unwrap().remove("evidence_parts").unwrap();
    assert!(!parts.as_array().unwrap().is_empty(), "the archive holds no evidence");
    let payload = serde_json::to_vec(&payload).unwrap();
    archive.data = identity_backup::seal(&payload, &key, ARCHIVE_INFO, &aad).unwrap();
    fs::write(out, serde_json::to_string(&archive).unwrap()).unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn evidence_survives_a_backup_and_restore_to_a_clean_node() {
    let _guard = common::serial_guard().await;
    let _ = aws_lc_rs::default_provider().install_default();
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let owner = Identity::generate().unwrap();
    let files = TempDir::new().unwrap();
    let master = files.path().join("master.key");
    owner.save_to_path(&master).unwrap();
    let [archive, old_archive, key_file] =
        ["archive.json", "old.json", "recovery.key"].map(|name| files.path().join(name));

    let first_dir = TempDir::new().unwrap();
    let mut first = node(first_dir.path(), &owner).await;
    let about = json!({ "subject_did": hold_evidence(&first).await });
    let before = first.rpc_ok("exchange.evidence", about.clone()).await;
    assert!(before["records"][0]["withdrawal"].is_object(), "{before}");
    let host = first.web_host_header();
    roymctl_backup(&first, files.path(), |gateway_url| BackupCommands::Create {
        master,
        out: archive.clone(),
        recovery_key_out: Some(key_file.clone()),
        gateway_url,
        host: Some(host),
    })
    .await;
    first.stop(None).await;
    without_evidence_parts(&archive, &key_file, &old_archive);

    let second_dir = TempDir::new().unwrap();
    let mut second = node(second_dir.path(), &owner).await;
    restore(&second, files.path(), old_archive, key_file.clone()).await;
    let without = second.rpc_ok("exchange.evidence", about.clone()).await;
    assert_eq!(without["totals"]["records"], 0, "{without}");

    restore(&second, files.path(), archive, key_file).await;
    let after = second.rpc_ok("exchange.evidence", about).await;
    assert_eq!(after["records"], before["records"]);
    assert_eq!(after["totals"], before["totals"]);
    second.stop(None).await;
}

/// Node X is the customer and node Y the seller, whose own exchange is the home
/// exchange of the deal between them. Y has delivered and X has confirmed it.
/// Returns the agreement.
async fn a_done_deal(f: &MixedFixture) -> String {
    let (buyer, seller) = (&f.node_x, &f.node_y);
    let exchange = seller.dids["exchange"].clone();
    seller
        .rpc_ok(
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
async fn wait_for_agreement(f: &MixedFixture, agreement: &str) {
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
async fn send_of(node: &Node, record_id: &str) -> Value {
    let sends =
        node.rpc_ok("exchange.reputation-sends", json!({ "record_ids": [record_id] })).await;
    sends["sends"][0].clone()
}

/// Waits until the send has a receipt, which the home exchange signs later.
async fn accepted(node: &Node, record_id: &str) {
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
async fn queued(node: &Node, method: &str, params: Value) -> String {
    let out = node.rpc_ok(method, params).await;
    assert_eq!(out["left_out"].as_array().map_or(0, Vec::len), 0, "{method}: {out}");
    out["record_id"].as_str().expect("a record id").to_string()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_customer_and_a_seller_publish_answer_withdraw_and_read() {
    let _guard = common::serial_guard().await;
    let _ = aws_lc_rs::default_provider().install_default();
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let f = setup_mixed_fixture().await;
    let agreement = a_done_deal(&f).await;
    let (buyer, seller) = (&f.node_x, &f.node_y);

    let deal = json!({ "agreement": agreement });
    let published = queued(buyer, "transaction.publish-outcome", deal).await;
    accepted(buyer, &published).await;

    let answer = json!({
        "agreement": agreement,
        "target": "evidence",
        "author_did": buyer.owner_did(),
        "text": { "lang": "en", "text": "Thank you for the work." },
    });
    let answer = queued(seller, "transaction.respond", answer).await;
    accepted(seller, &answer).await;

    let withdrawal = json!({ "agreement": agreement, "target": "evidence", "label": "forgiven" });
    let withdrawal = queued(buyer, "transaction.withdraw", withdrawal).await;
    accepted(buyer, &withdrawal).await;

    let params = json!({ "exchange": seller.dids["exchange"], "subject_did": seller.owner_did() });
    let read = buyer.rpc_ok("exchange.read-evidence", params).await;
    let record = &read["records"][0];
    assert_eq!(record["record_id"], published, "{read}");
    assert_eq!(record["publisher_did"], buyer.owner_did(), "{read}");
    assert_eq!(record["response"]["record_id"], answer, "{read}");
    assert_eq!(record["withdrawal"]["record_id"], withdrawal, "{read}");
    for part in [record, &record["response"], &record["withdrawal"]] {
        assert_eq!(part["state"], "checked", "{read}");
    }
    assert_eq!(record["withdrawal"]["content"], "forgiven", "{read}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_record_waits_for_a_home_exchange_that_is_off() {
    let _guard = common::serial_guard().await;
    let _ = aws_lc_rs::default_provider().install_default();
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let mut f = setup_mixed_fixture().await;
    let agreement = a_done_deal(&f).await;
    f.node_y.stop(None).await;

    let deal = json!({ "agreement": agreement });
    let published = queued(&f.node_x, "transaction.publish-outcome", deal).await;
    let tried = wait_until(SEND_WAIT, || async {
        send_of(&f.node_x, &published).await["code"].is_string()
    })
    .await;
    let send = send_of(&f.node_x, &published).await;
    assert!(tried, "no try: {send}");
    assert_eq!(send["state"], "waiting", "{send}");

    f.node_y.resume(None).await;
    accepted(&f.node_x, &published).await;
}
