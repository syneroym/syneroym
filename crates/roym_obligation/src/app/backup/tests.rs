//! `obligation.export` and `.import`, and the restore row.

use std::time::Duration;

use syneroym_app_host::types::revocations::AnchorRevocations;
use syneroym_roym_core::{
    backup::ImportInput,
    clock,
    eep::requests::{DeclineCode, EepDeclinePayload},
    method::{
        NoParams,
        obligation::{ClaimReleaseInput, ReceiveInput, ReleaseWhy, SplitInput, SplitRequestInput},
    },
    record::Envelope,
    signing,
    testing::TestHost,
};

use crate::app::{
    backup::{self, SECTION_EEP_LOG, SECTION_EEPS, SECTION_HELD, SECTION_META, SECTION_SETTINGS},
    claim,
    demand::decline::DeclineTarget,
    drive, issue, receive, split,
    store::{
        COUNTERS, CounterRow, DeclineRow, EEP_LOG, EEPS, HELD, HolderSplitRow, OPEN_CLAIMS, OUTBOX,
        OutRow, PollOutboxRow, RestoreRow, SentRow, claim_key, decline_key, gc_key,
        holder_split_key, out_key, pending_decline_key, pending_outbox_key, pending_split_key,
        poll_outbox_key, restore_key, sent_key,
    },
    tests::{claim_input_for, error_code, holder_did, issue_input, issue_to, person, stored_ids},
    wire_request::send_coded_decline,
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
    for section in [SECTION_META, SECTION_EEPS, SECTION_HELD, SECTION_EEP_LOG, SECTION_SETTINGS] {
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
async fn export_after_a_pruned_drive_keeps_the_resume_row_out_of_the_bundle() {
    let alice = person();
    let now = clock::now_secs();
    alice.host.set_now(now);
    let current = now / 3_600;
    for n in 0..501 {
        alice.host.set_storage_row(
            COUNTERS,
            &format!("count:slot:a{n:04}:{current}"),
            &CounterRow { n: 1 },
        );
    }

    drive::drive_at(&alice.host, now).await.unwrap();
    let bundle = backup::export(&alice.host, NoParams {}).await.unwrap();
    assert!(
        bundle.sections[SECTION_SETTINGS].is_empty(),
        "node-local prune state must stay out of the bundle: {:?}",
        bundle.sections[SECTION_SETTINGS]
    );
    assert!(
        alice.host.stored_rows(COUNTERS).iter().any(|(id, _)| id == "prune_after"),
        "the drive stopped at the cap and saved its resume row"
    );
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
async fn import_restores_a_pending_split_and_a_pending_decline() {
    let now = clock::now_secs();
    let alice = person();
    let bob = person();
    alice.use_service_id();
    bob.use_service_id();
    for host in [&alice.host, &bob.host] {
        for master in [&alice.master_did, &bob.master_did] {
            host.set_anchor(
                master,
                Ok(AnchorRevocations { entries: Vec::new(), signed_at_secs: now }),
            );
        }
    }

    let issued = issue_to(&alice, &bob.master_did).await;
    receive::receive(&bob.host, ReceiveInput { envelope: issued.envelope.clone() }).await.unwrap();
    let ver = Envelope::from_json(&issued.envelope).unwrap();
    let eep_id = ver.payload["eep_id"].as_str().unwrap().to_string();

    let split_out = split::request(
        &bob.host,
        SplitRequestInput { eep_id: eep_id.clone(), version: 1, parts: vec![8_000, 12_000] },
    )
    .await
    .unwrap();
    let request = bob
        .host
        .stored_rows(HELD)
        .into_iter()
        .find(|(id, _)| id == &holder_split_key(&split_out.record_id))
        .map(|(_, payload)| serde_json::from_slice::<HolderSplitRow>(&payload).unwrap())
        .expect("the holder split row")
        .envelope;
    split::receive_split(&alice.host, SplitInput { request, version: issued.envelope.clone() })
        .await
        .unwrap();

    send_coded_decline(
        &alice.host,
        DeclineTarget {
            record_id: "rec_pending_demand",
            holder_did: &bob.master_did,
            eep_id: &eep_id,
            version: 1,
            reply_to: &bob.address(),
            answer_by_secs: now + 3_600,
        },
        DeclineCode::EepClaimed,
        now,
    )
    .await
    .unwrap();

    let bundle = backup::export(&alice.host, NoParams {}).await.unwrap();
    for collection in [EEPS, HELD, OUTBOX, OPEN_CLAIMS] {
        for (id, _) in alice.host.stored_rows(collection) {
            alice.host.remove_storage_row(collection, &id);
        }
    }
    backup::import(&alice.host, ImportInput { bundle }).await.unwrap();

    // The indexes come back from the `eeps` rows, not from the bundle's
    // `outbox` section, which is not exported.
    let outbox_ids = stored_ids(&alice.host, OUTBOX);
    assert!(outbox_ids.contains(&pending_split_key(&split_out.record_id)));
    assert!(outbox_ids.contains(&pending_decline_key("rec_pending_demand")));

    drive::drive(&alice.host, NoParams {}).await.unwrap();

    let decline = alice
        .host
        .stored_rows(EEPS)
        .into_iter()
        .find(|(id, _)| id == &decline_key("rec_pending_demand"))
        .map(|(_, payload)| serde_json::from_slice::<DeclineRow>(&payload).unwrap())
        .expect("the restored pending decline is signed");
    let decline_env = Envelope::from_json(&decline.envelope).unwrap();
    let decline_payload: EepDeclinePayload = serde_json::from_value(decline_env.payload).unwrap();
    assert_eq!(decline_payload.code, Some(DeclineCode::EepClaimed));

    let versions: Vec<String> =
        stored_ids(&alice.host, EEPS).into_iter().filter(|id| id.starts_with("ver:")).collect();
    assert_eq!(versions.len(), 4, "v1, the closing v2 and two parts");
    let closing = alice
        .host
        .stored_rows(EEPS)
        .into_iter()
        .find(|(id, _)| *id == format!("ver:{eep_id}:2"))
        .map(|(_, payload)| serde_json::from_slice::<serde_json::Value>(&payload).unwrap())
        .expect("the restored pending split is signed");
    assert_eq!(closing["status"], "closed");
    assert!(
        !stored_ids(&alice.host, EEPS)
            .iter()
            .any(|id| id.starts_with("pendsplit:") || id.starts_with("penddecl:"))
    );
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

    // 3. A sent decline row whose final read already happened rebuilds `gc:<key>`.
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
    assert_eq!(ids, vec![gc_key(k_done), pending_outbox_key(k_unsent), poll_outbox_key(k_poll)]);

    let poll_row: PollOutboxRow = alice
        .host
        .stored_rows(OUTBOX)
        .into_iter()
        .find(|(id, _)| id == &poll_outbox_key(k_poll))
        .map(|(_, p)| serde_json::from_slice(&p).unwrap())
        .unwrap();
    assert_eq!(poll_row.answer_row_id, "decline:rec_d2");
}

#[tokio::test]
async fn the_bundle_carries_the_log_and_rebuilds_gc_entries() {
    let alice = person();
    let bob = holder_did();
    let now = clock::now_secs();
    issue_to(&alice, &bob).await;

    // A lone `sent:` row with no answer row rebuilds its `gc:` entry too.
    alice.host.set_storage_row(EEPS, &sent_key("lone:1"), &SentRow { sent_at_secs: now });

    let bundle = backup::export(&alice.host, NoParams {}).await.unwrap();
    assert_eq!(bundle.sections[SECTION_EEP_LOG].len(), 1);

    for col in [EEPS, EEP_LOG, OUTBOX] {
        for (id, _) in alice.host.stored_rows(col) {
            alice.host.remove_storage_row(col, &id);
        }
    }
    assert!(stored_ids(&alice.host, EEP_LOG).is_empty());

    let out = backup::import(&alice.host, ImportInput { bundle }).await.unwrap();
    assert_eq!(out.imported[EEP_LOG], 1);
    assert_eq!(stored_ids(&alice.host, EEP_LOG).len(), 1);
    assert!(stored_ids(&alice.host, OUTBOX).contains(&gc_key("lone:1")));
}
