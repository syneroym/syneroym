#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, dead_code)]
//! Evidence at a home exchange on real nodes. A customer on one node buys
//! from another, whose exchange takes what each of them publishes about the
//! deal. What an exchange holds is also carried across an encrypted backup onto
//! a clean installation of the same owner, by the functions `roymctl roym
//! backup` runs.

use std::{fs, path::Path};

use roymctl::commands::roym::backup::{ARCHIVE_INFO, BackupCommands, RoymArchive, data_aad_bytes};
use rustls::crypto::aws_lc_rs;
use serde_json::{Value, json};
use syneroym_identity::{Identity, backup as identity_backup};
use syneroym_roym_core::{
    deal::CommitmentKind,
    reputation::records::WithdrawalLabel,
    testing::deal::{DealFixture, EvidenceOptions, Party, ResponseOptions},
    transaction::DealRole,
};
use tempfile::TempDir;

mod common;

use common::{
    roym::{RoymNode as Node, roym_artifacts_present, wait_until},
    roym_flow::setup_mixed_fixture,
    roym_reputation::{
        SEND_WAIT, a_done_deal, accepted, from_elsewhere, node, open_exchange, queued, restore,
        roymctl_backup, send_of,
    },
};

/// An exchange on `node` that holds one record with a response and a
/// withdrawal. Returns who it is about.
async fn hold_evidence(node: &Node) -> String {
    open_exchange(node).await;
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
