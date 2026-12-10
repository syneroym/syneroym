//! `obligation.export` and `.import`, and the restore row.

use std::time::Duration;

use syneroym_roym_core::{backup::ImportInput, method::NoParams, testing::TestHost};

use crate::app::{
    backup::{self, SECTION_EEPS, SECTION_HELD, SECTION_META, SECTION_SETTINGS},
    issue,
    store::{EEPS, RestoreRow, restore_key},
    tests::{holder_did, issue_input, issue_to, person},
};

fn version_ids(host: &TestHost) -> Vec<String> {
    host.stored_rows(EEPS)
        .into_iter()
        .map(|(id, _)| id)
        .filter(|id| id.starts_with("ver:"))
        .collect()
}

#[tokio::test]
async fn export_then_import_restores_the_rows_and_records_the_restore() {
    let alice = person();
    let holder = crate::app::tests::holder_did();
    issue_to(&alice, &holder).await;
    let ids = version_ids(&alice.host);

    let bundle = backup::export(&alice.host, NoParams {}).await.unwrap();
    for section in [SECTION_META, SECTION_EEPS, SECTION_HELD, SECTION_SETTINGS] {
        assert!(bundle.sections.contains_key(section), "{section}");
    }
    assert_eq!(bundle.sections[SECTION_META].len(), 1);
    assert!(bundle.manifest_signature.is_some());
    // The salt never leaves the node.
    assert!(bundle.sections[SECTION_SETTINGS].is_empty());

    // A restore loses the rows.
    for id in &ids {
        alice.host.remove_storage_row(EEPS, id);
    }
    assert!(version_ids(&alice.host).is_empty());

    let out = backup::import(&alice.host, ImportInput { bundle: bundle.clone() }).await.unwrap();
    assert_eq!(out.imported[SECTION_EEPS], 1);
    assert_eq!(version_ids(&alice.host), ids);

    let restore: RestoreRow = alice
        .host
        .stored_rows(EEPS)
        .into_iter()
        .find(|(id, _)| id == &restore_key(1))
        .map(|(_, payload)| serde_json::from_slice(&payload).unwrap())
        .expect("restore:1");
    let backup_at = bundle.sections[SECTION_META][0]["export_started_at_secs"].as_u64().unwrap();
    assert_eq!(restore.backup_at_secs, backup_at);
    assert!(restore.restored_at_secs >= backup_at);
}

#[tokio::test]
async fn issue_after_an_import_returns_the_restored_version_and_signs_nothing() {
    let alice = person();
    let holder = holder_did();
    let card = issue_to(&alice, &holder).await.envelope;
    let bundle = backup::export(&alice.host, NoParams {}).await.unwrap();
    for id in version_ids(&alice.host) {
        alice.host.remove_storage_row(EEPS, &id);
    }
    backup::import(&alice.host, ImportInput { bundle }).await.unwrap();

    let before = alice.signs();
    let mut input = issue_input(&holder);
    input.found_card = Some(card.clone());
    let out = issue::issue(&alice.host, input).await.unwrap();
    assert_eq!(out.envelope, card, "the restored version is the answer");
    assert_eq!(alice.signs(), before, "the restored row means nothing is signed");
}

#[tokio::test]
async fn reimporting_the_same_bundle_makes_no_second_restore_row_and_a_newer_one_does() {
    let alice = person();
    let holder = crate::app::tests::holder_did();
    issue_to(&alice, &holder).await;

    let first = backup::export(&alice.host, NoParams {}).await.unwrap();
    backup::import(&alice.host, ImportInput { bundle: first.clone() }).await.unwrap();
    backup::import(&alice.host, ImportInput { bundle: first }).await.unwrap();
    assert_eq!(restore_ids(&alice.host), vec![restore_key(1)]);

    // A later export has another start time and makes the next row.
    tokio::time::sleep(Duration::from_millis(1_100)).await;
    let second = backup::export(&alice.host, NoParams {}).await.unwrap();
    backup::import(&alice.host, ImportInput { bundle: second }).await.unwrap();
    assert_eq!(restore_ids(&alice.host), vec![restore_key(1), restore_key(2)]);
}

fn restore_ids(host: &TestHost) -> Vec<String> {
    host.stored_rows(EEPS)
        .into_iter()
        .map(|(id, _)| id)
        .filter(|id| id.starts_with("restore:"))
        .collect()
}

#[tokio::test]
async fn a_bundle_with_no_meta_section_is_refused() {
    let alice = person();
    issue_to(&alice, &crate::app::tests::holder_did()).await;
    let mut bundle = backup::export(&alice.host, NoParams {}).await.unwrap();
    bundle.sections.remove(SECTION_META);
    bundle.manifest.sections.remove(SECTION_META);
    // Re-sign the changed manifest so the signature check passes and the
    // meta check is what refuses it.
    syneroym_roym_core::signing::sign_bundle(&alice.host, &mut bundle, alice.host.now())
        .await
        .unwrap();

    let err = backup::import(&alice.host, ImportInput { bundle }).await.unwrap_err();
    assert_eq!(crate::app::tests::error_code(&err), "backup-meta-missing");
}
