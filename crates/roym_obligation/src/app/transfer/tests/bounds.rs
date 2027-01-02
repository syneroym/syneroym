//! Each transfer drive step filters rows that need no work before taking its
//! bound of 50 rows.

use serde_json::json;

use super::*;
use crate::app::store::{
    self, AnswerRow, EEPS, HELD, HeldRow, HolderHoldingsRow, LateRow, LockRow, LockUse,
    OwnRequestRow, PendingReissueRow, RefSigRow, RefusalRow, RefusalWaitRow, RestoreRow, SendState,
};

fn send_state(key: &str, state: &str, final_at: Option<u64>) -> SendState {
    SendState {
        idempotency_key: key.to_string(),
        state: state.to_string(),
        receiver_mailbox: None,
        last_read_at_secs: 0,
        proofs: Vec::new(),
        final_read: true,
        final_at_secs: final_at,
    }
}

#[tokio::test]
async fn fifty_plus_finished_locks_do_not_hide_a_new_lock() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    let bob = person();
    trust_all(&[&issuer, &alice, &bob], now);
    for i in 0..=51 {
        let eep_id = format!("eep_aaa_finished_{i:02}");
        let row = LockRow {
            agreement: "rec_done".into(),
            commitment_id: format!("c{i}"),
            to_did: bob.master_did.clone(),
            part_minor: None,
            refusals: Vec::new(),
            created_at_secs: now,
            quote_expires_at_secs: now + DAY,
        };
        alice.host.set_storage_row(HELD, &store::lock_key(&eep_id, 1, 1), &row);
        alice.host.set_storage_row(
            HELD,
            &store::lockuse_key(&eep_id, 1, 1),
            &LockUse::Freed { why: "quote-expired".into() },
        );
    }
    let new_row = LockRow {
        agreement: "rec_new".into(),
        commitment_id: "c_new".into(),
        to_did: bob.master_did.clone(),
        part_minor: None,
        refusals: Vec::new(),
        created_at_secs: now - 40 * DAY,
        quote_expires_at_secs: now - 31 * DAY,
    };
    alice.host.set_storage_row(HELD, &store::lock_key("eep_z_new", 1, 1), &new_row);
    alice.host.set_now(now);
    let out = drive::drive_at(&alice.host, now).await.unwrap();
    let use_row =
        store::get_row::<_, LockUse>(&alice.host, HELD, &store::lockuse_key("eep_z_new", 1, 1))
            .await
            .unwrap();
    assert!(matches!(use_row, Some(LockUse::Freed { .. })), "the new lock was freed");
    assert!(!out.again, "no work is left after the bound");
}

#[tokio::test]
async fn fifty_plus_waiting_lates_do_not_hide_a_due_late() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    let bob = person();
    trust_all(&[&issuer, &alice, &bob], now);
    issuer.use_service_id();
    let v1 = issue_to_alice(&issuer, &alice, now).await;
    let p1 =
        syneroym_roym_core::eep::parse_payload(&Envelope::from_json(&v1).unwrap().payload).unwrap();
    let endorsement = forged_endorsement(&alice, &bob, &v1, "rec_late", "c1", now).await;
    let endorsement_id = Envelope::from_json(&endorsement).unwrap().record_id().unwrap();
    for i in 0..=51 {
        let late = LateRow {
            kind: "late".into(),
            request_record_id: format!("rec_req_wait_{i:02}"),
            request_envelope: String::new(),
            version_envelope: String::new(),
            endorsement_envelope: String::new(),
            endorsement_id: format!("rec_wait_{i:02}"),
            eep_id: format!("eep_wait_{i:02}"),
            version: 1,
            eep_record: format!("rec_wait_{i:02}"),
            reply_to_request: alice.address(),
            reply_to_endorsement: alice.address(),
            arrived_at_secs: now,
            created_at_secs: now,
        };
        issuer.host.set_storage_row(EEPS, &format!("late:aaa_wait_{i:02}"), &late);
    }
    let due = LateRow {
        kind: "late".into(),
        request_record_id: "rec_req_due".into(),
        request_envelope: String::new(),
        version_envelope: v1.clone(),
        endorsement_envelope: endorsement,
        endorsement_id: endorsement_id.clone(),
        eep_id: p1.eep_id.clone(),
        version: 1,
        eep_record: Envelope::from_json(&v1).unwrap().record_id().unwrap(),
        reply_to_request: alice.address(),
        reply_to_endorsement: alice.address(),
        arrived_at_secs: now - 8 * DAY,
        created_at_secs: now - 7 * DAY - 60,
    };
    issuer.host.set_storage_row(EEPS, &store::late_key(&endorsement_id), &due);
    issuer.host.set_now(now);
    let out = drive::drive_at(&issuer.host, now).await.unwrap();
    assert!(
        store::get_row::<_, LateRow>(&issuer.host, EEPS, &store::late_key(&endorsement_id))
            .await
            .unwrap()
            .is_none(),
        "the due late was answered"
    );
    let answer =
        store::get_row::<_, AnswerRow>(&issuer.host, EEPS, &store::answer_key(&endorsement_id))
            .await
            .unwrap()
            .expect("answer row");
    assert!(answer.outcome.is_some());
    assert!(!out.again, "no work is left after the bound");
}

#[tokio::test]
async fn fifty_plus_signed_refusals_do_not_hide_a_new_refusal() {
    let now = clock_now() + 100;
    let issuer = person();
    issuer.use_service_id();
    for i in 0..=51 {
        let eep_id = format!("eep_aaa_ref_{i:02}");
        let row_id = store::refusal_key(&eep_id, 1);
        let refusal = RefusalRow {
            kind: "refusal".into(),
            eep_id: eep_id.clone(),
            version: 1,
            eep_record: format!("rec_{i:02}"),
            holder_did: "did:key:zHolder".into(),
            reason: "eep-expired".into(),
            used_by: None,
            endorsement: None,
            reply_to_request: "did:key:zRequest".into(),
            reply_to_endorsement: "did:key:zEndorse".into(),
            arrived_at_secs: now,
            created_at_secs: now,
        };
        issuer.host.set_storage_row(EEPS, &row_id, &refusal);
        let sig = RefSigRow {
            kind: "refsig".into(),
            envelope: format!("signed_{i:02}"),
            record_id: format!("rec_sig_{i:02}"),
            reason: "eep-expired".into(),
            eep_id: eep_id.clone(),
            version: 1,
            eep_record: format!("rec_{i:02}"),
            holder_did: "did:key:zHolder".into(),
            endorsement: None,
        };
        issuer.host.set_storage_row(EEPS, &store::refsig_key(&row_id), &sig);
    }
    let new_refusal = RefusalRow {
        kind: "refusal".into(),
        eep_id: "eep_z_new".into(),
        version: 1,
        eep_record: "rec_new".into(),
        holder_did: "did:key:zHolder".into(),
        reason: "eep-expired".into(),
        used_by: None,
        endorsement: None,
        reply_to_request: "did:key:zRequest".into(),
        reply_to_endorsement: "did:key:zEndorse".into(),
        arrived_at_secs: now,
        created_at_secs: now,
    };
    let new_id = store::refusal_key("eep_z_new", 1);
    issuer.host.set_storage_row(EEPS, &new_id, &new_refusal);
    issuer.host.set_now(now);
    let out = drive::drive_at(&issuer.host, now).await.unwrap();
    let sig = store::get_row::<_, RefSigRow>(&issuer.host, EEPS, &store::refsig_key(&new_id))
        .await
        .unwrap();
    assert!(sig.is_some(), "the new refusal was signed");
    assert!(!out.again, "no work is left after the bound");
}

#[tokio::test]
async fn fifty_plus_bad_pending_refusals_do_not_hide_a_new_answer_refusal() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    let bob = person();
    trust_all(&[&issuer, &alice, &bob], now);
    issuer.use_service_id();
    let v1 = issue_to_alice(&issuer, &alice, now).await;
    let p1 =
        syneroym_roym_core::eep::parse_payload(&Envelope::from_json(&v1).unwrap().payload).unwrap();
    let endorsement = forged_endorsement(&alice, &bob, &v1, "rec_ans", "c1", now).await;
    let endorsement_id = Envelope::from_json(&endorsement).unwrap().record_id().unwrap();
    for i in 0..=51 {
        let bad = AnswerRow {
            kind: "answer".into(),
            request_record_id: format!("rec_req_bad_{i:02}"),
            endorsement_id: format!("rec_bad_{i:02}"),
            eep_id: format!("eep_aaa_bad_{i:02}"),
            version: 1,
            eep_record: format!("rec_bad_{i:02}"),
            reply_to_request: alice.address(),
            reply_to_endorsement: alice.address(),
            arrived_at_secs: now,
            created_at_secs: now,
            outcome: Some(store::AnswerOutcome {
                kind: "pending-refusal".into(),
                record_id: String::new(),
                reason: Some("eep-expired".into()),
                envelopes: Vec::new(),
            }),
            pending_used_by: None,
            endorsement_envelope: "junk".into(),
        };
        issuer.host.set_storage_row(EEPS, &format!("answer:aaa_bad_{i:02}"), &bad);
    }
    let good = AnswerRow {
        kind: "answer".into(),
        request_record_id: "rec_req_good".into(),
        endorsement_id: endorsement_id.clone(),
        eep_id: p1.eep_id.clone(),
        version: 1,
        eep_record: Envelope::from_json(&v1).unwrap().record_id().unwrap(),
        reply_to_request: alice.address(),
        reply_to_endorsement: alice.address(),
        arrived_at_secs: now,
        created_at_secs: now,
        outcome: Some(store::AnswerOutcome {
            kind: "pending-refusal".into(),
            record_id: String::new(),
            reason: Some("eep-expired".into()),
            envelopes: Vec::new(),
        }),
        pending_used_by: None,
        endorsement_envelope: endorsement,
    };
    issuer.host.set_storage_row(EEPS, &store::answer_key(&endorsement_id), &good);
    issuer.host.set_now(now);
    let out = drive::drive_at(&issuer.host, now).await.unwrap();
    let answer =
        store::get_row::<_, AnswerRow>(&issuer.host, EEPS, &store::answer_key(&endorsement_id))
            .await
            .unwrap()
            .unwrap();
    assert_eq!(answer.outcome.unwrap().kind, "refused");
    assert!(!out.again, "no work is left after the bound");
}

#[tokio::test]
async fn fifty_plus_waiting_refusal_waits_do_not_hide_a_ready_one() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    issuer.use_service_id();
    alice.use_service_id();
    for i in 0..=51 {
        let wait = RefusalWaitRow {
            kind: "refusalwait".into(),
            request_record_id: format!("rec_req_wait_{i:02}"),
            eep_id: format!("eep_wait_{i:02}"),
            version: 1,
            endorsement_id: format!("rec_wait_{i:02}"),
            reply_to_request: alice.address(),
            reply_to_endorsement: alice.address(),
        };
        issuer.host.set_storage_row(
            EEPS,
            &store::refusalwait_key(
                &format!("eep_wait_{i:02}"),
                1,
                &format!("rec_req_wait_{i:02}"),
            ),
            &wait,
        );
    }
    let eep_id = "eep_z_ready".to_string();
    let request_id = "rec_req_ready".to_string();
    let wait = RefusalWaitRow {
        kind: "refusalwait".into(),
        request_record_id: request_id.clone(),
        eep_id: eep_id.clone(),
        version: 1,
        endorsement_id: "rec_end_ready".into(),
        reply_to_request: alice.address(),
        reply_to_endorsement: issuer.address(),
    };
    let wait_id = store::refusalwait_key(&eep_id, 1, &request_id);
    issuer.host.set_storage_row(EEPS, &wait_id, &wait);
    let refusal = RefusalRow {
        kind: "refusal".into(),
        eep_id: eep_id.clone(),
        version: 1,
        eep_record: "rec_x".into(),
        holder_did: alice.master_did.clone(),
        reason: "eep-expired".into(),
        used_by: None,
        endorsement: None,
        reply_to_request: alice.address(),
        reply_to_endorsement: issuer.address(),
        arrived_at_secs: now,
        created_at_secs: now,
    };
    let refusal_id = store::refusal_key(&eep_id, 1);
    issuer.host.set_storage_row(EEPS, &refusal_id, &refusal);
    let sig = RefSigRow {
        kind: "refsig".into(),
        envelope: "signed_ready".into(),
        record_id: "rec_sig_ready".into(),
        reason: "eep-expired".into(),
        eep_id: eep_id.clone(),
        version: 1,
        eep_record: "rec_x".into(),
        holder_did: alice.master_did.clone(),
        endorsement: None,
    };
    issuer.host.set_storage_row(EEPS, &store::refsig_key(&refusal_id), &sig);
    issuer.host.set_now(now);
    let out = drive::drive_at(&issuer.host, now).await.unwrap();
    assert!(
        store::get_row::<_, RefusalWaitRow>(&issuer.host, EEPS, &wait_id).await.unwrap().is_none(),
        "the ready wait was sent and removed"
    );
    assert!(!out.again, "no work is left after the bound");
}

#[tokio::test]
async fn fifty_plus_waiting_takes_do_not_hide_a_new_take_send() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    let bob = person();
    trust_all(&[&issuer, &alice, &bob], now);
    let v1 = issue_to_alice(&issuer, &alice, now).await;
    let t = terms(&v1, 20_000);
    let e = lock_and_endorse(&alice, &bob, &v1, t, "rec_deal", "c1", now).await;
    let (req_id, _params) = take_and_request(&bob, &e, &v1, "rec_deal", "c1", now).await;
    let take_id = store::take_key(&Envelope::from_json(&e).unwrap().record_id().unwrap());
    let mut take: TakeRow = store::get_row(&bob.host, HELD, &take_id).await.unwrap().unwrap();
    for i in 0..=51 {
        let mut finished = take.clone();
        finished.send = send_state(&format!("done_{i:02}:1"), "delivered", Some(now));
        finished.send_count = 1;
        finished.answer = None;
        finished.first_deposit = None;
        bob.host.set_storage_row(HELD, &format!("take:aaa_fin_{i:02}"), &finished);
    }
    take.send = send_state(&format!("{req_id}:1"), "delivered", Some(now - 8 * DAY));
    take.send_count = 1;
    take.answer = None;
    take.first_deposit = None;
    bob.host.set_storage_row(HELD, &take_id, &take);
    bob.host.set_now(now);
    let out = drive::drive_at(&bob.host, now).await.unwrap();
    let out_row = store::get_row::<_, store::OutRow>(
        &bob.host,
        HELD,
        &store::out_key(&format!("{req_id}:2")),
    )
    .await
    .unwrap();
    assert!(out_row.is_some(), "the new take send was made");
    let updated: TakeRow = store::get_row(&bob.host, HELD, &take_id).await.unwrap().unwrap();
    assert_eq!(updated.send_count, 2);
    assert!(!out.again, "no work is left after the bound");
}

#[tokio::test]
async fn fifty_plus_finished_locks_do_not_hide_a_new_own_request() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    let bob = person();
    trust_all(&[&issuer, &alice, &bob], now);
    let v1 = issue_to_alice(&issuer, &alice, now).await;
    let t = terms(&v1, 20_000);
    lock_and_endorse(&alice, &bob, &v1, t, "rec_deal", "c1", now).await;
    for i in 0..=51 {
        let eep_id = format!("eep_aaa_lock_{i:02}");
        let row = LockRow {
            agreement: "rec_done".into(),
            commitment_id: format!("c{i}"),
            to_did: bob.master_did.clone(),
            part_minor: None,
            refusals: Vec::new(),
            created_at_secs: now,
            quote_expires_at_secs: now + DAY,
        };
        alice.host.set_storage_row(HELD, &store::lock_key(&eep_id, 1, 1), &row);
    }
    let later = now + 8 * DAY;
    alice.host.set_now(later);
    let out = drive::drive_at(&alice.host, later).await.unwrap();
    let asked = alice.host.stored_rows(HELD).into_iter().any(|(id, _)| id.starts_with("ask:"));
    assert!(asked, "the new own request was made");
    assert!(!out.again, "no work is left after the bound");
}

#[tokio::test]
async fn fifty_plus_waiting_asks_do_not_hide_a_new_own_send() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    let bob = person();
    trust_all(&[&issuer, &alice, &bob], now);
    let v1 = issue_to_alice(&issuer, &alice, now).await;
    let t = terms(&v1, 20_000);
    lock_and_endorse(&alice, &bob, &v1, t, "rec_deal", "c1", now).await;
    let later = now + 7 * DAY;
    alice.host.set_now(later);
    let _ = drive::drive_at(&alice.host, later).await.unwrap();
    let (ask_id, mut ask) = alice
        .host
        .stored_rows(HELD)
        .into_iter()
        .find_map(|(id, bytes)| {
            id.starts_with("ask:").then(|| {
                let row: OwnRequestRow = serde_json::from_slice(&bytes).ok()?;
                Some((id, row))
            })?
        })
        .expect("A's own request");
    for i in 0..=51 {
        let mut finished = ask.clone();
        finished.request_record_id = format!("rec_ask_fin_{i:02}");
        finished.send = send_state(&format!("rec_ask_fin_{i:02}:1"), "delivered", Some(later));
        finished.send_count = 1;
        finished.first_deposit = None;
        alice.host.set_storage_row(HELD, &format!("ask:aaa_fin_{i:02}"), &finished);
    }
    ask.send = send_state(&format!("{}:1", ask.request_record_id), "given-up", None);
    ask.send_count = 1;
    ask.first_deposit = None;
    alice.host.set_storage_row(HELD, &ask_id, &ask);
    let out = drive::drive_at(&alice.host, later).await.unwrap();
    let second = store::get_row::<_, store::OutRow>(
        &alice.host,
        HELD,
        &store::out_key(&format!("{}:2", ask.request_record_id)),
    )
    .await
    .unwrap();
    assert!(second.is_some(), "the new own send was made");
    let updated: OwnRequestRow = store::get_row(&alice.host, HELD, &ask_id).await.unwrap().unwrap();
    assert_eq!(updated.send_count, 2);
    assert!(!out.again, "no work is left after the bound");
}

#[tokio::test]
async fn fifty_plus_waiting_holdings_issuers_do_not_hide_a_due_issuer() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    trust_all(&[&issuer, &alice], now);
    alice.use_service_id();
    let restore =
        RestoreRow { backup_at_secs: now + 1_000, restored_at_secs: now.saturating_add(500) };
    alice.host.set_storage_row(store::SETTINGS, store::RESTORE_LATEST_ID, &restore);
    let template = Envelope {
        envelope_version: 1,
        version: 1,
        record_type: "eep-holdings-request".into(),
        issuer: alice.master_did.clone(),
        subject: alice.master_did.clone(),
        issued_at_secs: now,
        expires_at_secs: None,
        supersedes: None,
        payload: json!({
            "issuer_did": "did:key:zWait",
            "reply_to": alice.address(),
            "versions": [],
        }),
        delegation: None,
        signature: String::new(),
    }
    .to_json()
    .unwrap();
    for i in 0..=51 {
        let issuer_did = format!("did:key:aaa_wait_{i:02}");
        let held = HeldRow {
            envelope: String::new(),
            eep_id: format!("eep_wait_{i:02}"),
            version: 1,
            holder_did: alice.master_did.clone(),
            issuer_did: issuer_did.clone(),
            issuer_address: format!("addr_wait_{i:02}"),
            status: "live".into(),
            expires_at_secs: now + 40 * DAY,
            revocation: String::new(),
        };
        alice.host.set_storage_row(HELD, &store::held_key(&format!("eep_wait_{i:02}"), 1), &held);
        let holdings = HolderHoldingsRow {
            kind: "holdings".into(),
            request_record_id: format!("rec_wait_{i:02}"),
            envelope: template.clone(),
            holder_did: alice.master_did.clone(),
            issuer_did,
            issuer_address: format!("addr_wait_{i:02}"),
            send: send_state(&format!("rec_wait_{i:02}"), "delivered", Some(now)),
        };
        alice.host.set_storage_row(
            HELD,
            &store::holder_holdings_key(&format!("rec_wait_{i:02}")),
            &holdings,
        );
    }
    let due = HeldRow {
        envelope: String::new(),
        eep_id: "eep_z_due".into(),
        version: 1,
        holder_did: alice.master_did.clone(),
        issuer_did: issuer.master_did.clone(),
        issuer_address: issuer.address(),
        status: "live".into(),
        expires_at_secs: now + 40 * DAY,
        revocation: String::new(),
    };
    alice.host.set_storage_row(HELD, &store::held_key("eep_z_due", 1), &due);
    alice.host.set_now(now);
    let out = drive::drive_at(&alice.host, now).await.unwrap();
    let requested = alice
        .host
        .stored_rows(HELD)
        .into_iter()
        .filter_map(|(id, bytes)| {
            id.starts_with("holdings:")
                .then(|| serde_json::from_slice::<HolderHoldingsRow>(&bytes).ok())
                .flatten()
        })
        .any(|row| row.issuer_did == issuer.master_did);
    assert!(requested, "the due issuer was asked");
    assert!(!out.again, "no work is left after the bound");
}

#[tokio::test]
async fn fifty_plus_bad_pending_reissues_do_not_hide_a_new_ended_one() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    let bob = person();
    trust_all(&[&issuer, &alice, &bob], now);
    issuer.use_service_id();
    let v1 = issue_to_alice(&issuer, &alice, now).await;
    let p1 =
        syneroym_roym_core::eep::parse_payload(&Envelope::from_json(&v1).unwrap().payload).unwrap();
    let endorsement = forged_endorsement(&alice, &bob, &v1, "rec_pend", "c1", now).await;
    let endorsement_id = Envelope::from_json(&endorsement).unwrap().record_id().unwrap();
    for i in 0..=51 {
        let bad = PendingReissueRow {
            kind: "pendreissue".into(),
            request_record_id: format!("rec_req_bad_{i:02}"),
            request_envelope: "junk".into(),
            version_envelope: "junk".into(),
            endorsement_envelope: "junk".into(),
            endorsement_id: format!("rec_bad_{i:02}"),
            eep_id: format!("eep_aaa_bad_{i:02}"),
            version: 1,
            eep_record: format!("rec_bad_{i:02}"),
            round: 1,
            part_minor: None,
            reply_to_request: alice.address(),
            reply_to_endorsement: alice.address(),
            arrived_at_secs: now,
            created_at_secs: now,
        };
        issuer.host.set_storage_row(EEPS, &format!("pendreissue:aaa_bad_{i:02}"), &bad);
    }
    let good = PendingReissueRow {
        kind: "pendreissue".into(),
        request_record_id: "rec_req_good".into(),
        request_envelope: String::new(),
        version_envelope: v1.clone(),
        endorsement_envelope: endorsement,
        endorsement_id: endorsement_id.clone(),
        eep_id: p1.eep_id.clone(),
        version: 1,
        eep_record: Envelope::from_json(&v1).unwrap().record_id().unwrap(),
        round: 1,
        part_minor: None,
        reply_to_request: alice.address(),
        reply_to_endorsement: alice.address(),
        arrived_at_secs: now,
        created_at_secs: now,
    };
    issuer.host.set_storage_row(EEPS, &store::pending_reissue_row_key(&endorsement_id), &good);
    let later = now + 11 * DAY;
    issuer.host.set_now(later);
    let out = drive::drive_at(&issuer.host, later).await.unwrap();
    let done =
        store::get_row::<_, store::DoneRow>(&issuer.host, EEPS, &store::done_key(&endorsement_id))
            .await
            .unwrap();
    assert!(done.is_some(), "the ended pending reissue was finished");
    assert!(!out.again, "no work is left after the bound");
}

#[tokio::test]
async fn an_own_send_writes_its_out_row_before_counting_the_ask() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    let bob = person();
    trust_all(&[&issuer, &alice, &bob], now);
    let v1 = issue_to_alice(&issuer, &alice, now).await;
    let t = terms(&v1, 20_000);
    lock_and_endorse(&alice, &bob, &v1, t, "rec_deal", "c1", now).await;
    let later = now + 7 * DAY;
    alice.host.set_now(later);
    let _ = drive::drive_at(&alice.host, later).await.unwrap();
    let (ask_id, mut ask) = alice
        .host
        .stored_rows(HELD)
        .into_iter()
        .find_map(|(id, bytes)| {
            id.starts_with("ask:").then(|| {
                let row: OwnRequestRow = serde_json::from_slice(&bytes).ok()?;
                Some((id, row))
            })?
        })
        .expect("A's own request");
    ask.send = send_state(&format!("{}:1", ask.request_record_id), "given-up", None);
    ask.send_count = 1;
    ask.first_deposit = None;
    alice.host.set_storage_row(HELD, &ask_id, &ask);
    alice.host.fail_write(HELD, &ask_id);
    let err = drive::drive_at(&alice.host, later).await;
    assert!(err.is_err(), "the ask row write failed");
    let out_key = store::out_key(&format!("{}:2", ask.request_record_id));
    let out_row = store::get_row::<_, store::OutRow>(&alice.host, HELD, &out_key).await.unwrap();
    assert!(out_row.is_some(), "the out row was written first");
    let unchanged: OwnRequestRow =
        store::get_row(&alice.host, HELD, &ask_id).await.unwrap().unwrap();
    assert_eq!(unchanged.send_count, 1, "the ask count was not raised");
}
