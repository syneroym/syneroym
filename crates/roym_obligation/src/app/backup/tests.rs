//! `obligation.export` and `.import`, and the restore row.

use std::time::Duration;

use syneroym_roym_core::{
    backup::ImportInput,
    clock,
    method::{
        NoParams,
        obligation::{ClaimReleaseInput, ReleaseWhy},
    },
    signing,
    testing::TestHost,
};

use crate::app::{
    backup::{self, SECTION_EEPS, SECTION_HELD, SECTION_META, SECTION_SETTINGS},
    claim, issue,
    store::{
        EEPS, OPEN_CLAIMS, OUTBOX, OutRow, PollOutboxRow, RestoreRow, SentRow, claim_key, out_key,
        pending_outbox_key, poll_outbox_key, restore_key, sent_key,
    },
    tests::{claim_input_for, error_code, holder_did, issue_input, issue_to, person, stored_ids},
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
    signing::sign_bundle(&alice.host, &mut bundle, alice.host.now()).await.unwrap();

    let err = backup::import(&alice.host, ImportInput { bundle }).await.unwrap_err();
    assert_eq!(error_code(&err), "backup-meta-missing");
}

#[tokio::test]
async fn import_rebuilds_open_claims_for_unconfirmed_claims_only() {
    let alice = person();
    let bob = holder_did();
    let now = clock::now_secs();
    alice.use_service_id();

    let mut in1 = issue_input(&bob);
    in1.agreement = "rec_agr_1".to_string();
    let eep1 = issue::issue(&alice.host, in1).await.unwrap().envelope;

    let mut in2 = issue_input(&bob);
    in2.agreement = "rec_agr_2".to_string();
    let eep2 = issue::issue(&alice.host, in2).await.unwrap().envelope;

    let mut in3 = issue_input(&bob);
    in3.agreement = "rec_agr_3".to_string();
    let eep3 = issue::issue(&alice.host, in3).await.unwrap().envelope;

    let c1 = claim_input_for("rec_ret_1", "c1", &eep1, now + 1_000);
    let c2 = claim_input_for("rec_ret_2", "c1", &eep2, now + 1_000);
    let c3 = claim_input_for("rec_ret_3", "c1", &eep3, now + 1_000);

    claim::claim(&alice.host, c1.clone()).await.unwrap();
    claim::claim(&alice.host, c2).await.unwrap();
    claim::claim_release(
        &alice.host,
        ClaimReleaseInput {
            agreement: "rec_ret_2".to_string(),
            commitment_id: "c1".to_string(),
            why: ReleaseWhy::DealEnded,
        },
    )
    .await
    .unwrap();
    claim::claim(&alice.host, c3.clone()).await.unwrap();
    claim::claim_confirm(&alice.host, c3).await.unwrap();

    let bundle = backup::export(&alice.host, NoParams {}).await.unwrap();

    for (id, _) in alice.host.stored_rows(EEPS) {
        alice.host.remove_storage_row(EEPS, &id);
    }
    for (id, _) in alice.host.stored_rows(OPEN_CLAIMS) {
        alice.host.remove_storage_row(OPEN_CLAIMS, &id);
    }
    assert!(stored_ids(&alice.host, OPEN_CLAIMS).is_empty());

    backup::import(&alice.host, ImportInput { bundle }).await.unwrap();
    assert_eq!(stored_ids(&alice.host, OPEN_CLAIMS), vec![claim_key(&c1.eep_id, 1, 1)]);
}

#[tokio::test]
async fn import_rebuilds_outbox_pending_and_poll_from_eeps() {
    let alice = person();
    let bob = holder_did();
    let now = clock::now_secs();
    issue_to(&alice, &bob).await;

    // 1. An unsent decline row must rebuild `pending:<key>`.
    let k_unsent = "rec_d1:decline";
    alice.host.set_storage_row(
        EEPS,
        "decline:rec_d1",
        &serde_json::json!({
            "envelope": "{}",
            "coded": true,
            "answer_by_secs": now + 3_600,
            "idempotency_key": k_unsent,
            "state": "sent",
            "last_read_at_secs": 0,
            "proofs": [],
            "final_read": false,
        }),
    );
    alice.host.set_storage_row(
        EEPS,
        &out_key(k_unsent),
        &OutRow {
            target: bob.clone(),
            method: "obligation.deliver".to_string(),
            request: "{}".to_string(),
            retry_until_secs: now + 86_400,
            deposit_first: true,
        },
    );

    // 2. A sent decline row not yet final-read must rebuild `poll:<key>`.
    let k_poll = "rec_d2:decline";
    alice.host.set_storage_row(
        EEPS,
        "decline:rec_d2",
        &serde_json::json!({
            "envelope": "{}",
            "coded": false,
            "answer_by_secs": now + 3_600,
            "idempotency_key": k_poll,
            "state": "deposited",
            "last_read_at_secs": now,
            "proofs": [],
            "final_read": false,
        }),
    );
    alice.host.set_storage_row(EEPS, &sent_key(k_poll), &SentRow { sent_at_secs: now });

    // 3. A sent decline row whose final read already happened needs neither.
    let k_done = "rec_d3:decline";
    alice.host.set_storage_row(
        EEPS,
        "decline:rec_d3",
        &serde_json::json!({
            "envelope": "{}",
            "coded": false,
            "answer_by_secs": now + 3_600,
            "idempotency_key": k_done,
            "state": "delivered",
            "last_read_at_secs": now,
            "proofs": ["proof"],
            "final_read": true,
        }),
    );
    alice.host.set_storage_row(EEPS, &sent_key(k_done), &SentRow { sent_at_secs: now });

    let bundle = backup::export(&alice.host, NoParams {}).await.unwrap();
    for col in [EEPS, OUTBOX] {
        for (id, _) in alice.host.stored_rows(col) {
            alice.host.remove_storage_row(col, &id);
        }
    }
    assert!(stored_ids(&alice.host, OUTBOX).is_empty());

    backup::import(&alice.host, ImportInput { bundle }).await.unwrap();
    let ids = stored_ids(&alice.host, OUTBOX);
    assert_eq!(ids, vec![pending_outbox_key(k_unsent), poll_outbox_key(k_poll)]);

    let poll_row: PollOutboxRow = alice
        .host
        .stored_rows(OUTBOX)
        .into_iter()
        .find(|(id, _)| id == &poll_outbox_key(k_poll))
        .map(|(_, p)| serde_json::from_slice(&p).unwrap())
        .unwrap();
    assert_eq!(poll_row.answer_row_id, "decline:rec_d2");
}
