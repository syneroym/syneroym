use super::*;

async fn fast_whole_transfer(issuer: &Person, alice: &Person, bob: &Person, now: u64) -> String {
    let v1 = issue_to_alice(issuer, alice, now).await;
    let t = terms(&v1, 20_000);
    let e = lock_and_endorse(alice, bob, &v1, t, "rec_deal", "c1", now).await;
    let (_req, params) = take_and_request(bob, &e, &v1, "rec_deal", "c1", now).await;
    let resp = invoke_verified(&issuer.host, "obligation.reissue", params).await;
    assert!(resp.error.is_none(), "reissue: {resp:?}");
    drive_issuer(issuer, now).await;
    wait_before_deliver(issuer, now).await;
    deliver_all(issuer, &[alice, bob], now).await;
    v1
}

#[tokio::test]
async fn restore_asks_issuer_first_and_holdings_answers_with_the_new_version() {
    let now = clock_now().saturating_sub(200);
    let issuer = crate::app::tests::person_cert_at(now);
    let alice = crate::app::tests::person_cert_at(now);
    let bob = crate::app::tests::person_cert_at(now);
    trust_all(&[&issuer, &alice, &bob], now);
    let v1 = fast_whole_transfer(&issuer, &alice, &bob, now).await;
    let v1_env = Envelope::from_json(&v1).unwrap();
    let p1 = syneroym_roym_core::eep::parse_payload(&v1_env.payload).unwrap();
    let issued_at = v1_env.issued_at_secs;

    // Simulate Alice restoring an old backup from before the transfer.
    let ids = alice.host.stored_rows(HELD).into_iter().map(|(id, _)| id).collect::<Vec<_>>();
    for id in &ids {
        if id.starts_with("lock")
            || id.starts_with("held:") && !id.ends_with(":1")
            || id.starts_with("answer:")
            || id.starts_with("ask:")
        {
            alice.host.remove_storage_row(HELD, id);
        }
    }
    let restore_now = clock_now();
    let restore =
        store::RestoreRow { backup_at_secs: issued_at + 1, restored_at_secs: restore_now };
    alice.host.set_storage_row(store::SETTINGS, store::RESTORE_LATEST_ID, &restore);
    alice.host.set_now(restore_now);

    let t = terms(&v1, 20_000);
    let check = crate::app::transfer::transfer_check(
        &alice.host,
        TransferCheckInput {
            side: TransferSide::Giver,
            terms: t,
            currency: "INR".to_string(),
            giver_did: alice.master_did.clone(),
        },
    )
    .await
    .unwrap_err();
    assert_eq!(error_code(&check), "ask-issuer-first");

    // The drive asks the issuer by itself, once.
    let first = drive::drive_at(&alice.host, restore_now).await.unwrap();
    let _ = first;
    let holdings: Vec<store::HolderHoldingsRow> = alice
        .host
        .stored_rows(HELD)
        .into_iter()
        .filter_map(|(id, bytes)| {
            id.starts_with("holdings:").then(|| serde_json::from_slice(&bytes).ok()).flatten()
        })
        .collect();
    assert_eq!(holdings.len(), 1, "one holdings request queued");
    let _ = drive::drive_at(&alice.host, restore_now).await.unwrap();
    let holdings_after: Vec<store::HolderHoldingsRow> = alice
        .host
        .stored_rows(HELD)
        .into_iter()
        .filter_map(|(id, bytes)| {
            id.starts_with("holdings:").then(|| serde_json::from_slice(&bytes).ok()).flatten()
        })
        .collect();
    assert_eq!(holdings_after.len(), 1, "one open request per issuer");

    // The issuer answers with the next version, which names Bob.
    issuer.host.set_now(restore_now);
    let resp = crate::app::holdings::receive_holdings(
        &issuer.host,
        syneroym_roym_core::method::obligation::HoldingsInput {
            request: holdings[0].envelope.clone(),
        },
    )
    .await;
    assert!(resp.is_ok(), "holdings: {resp:?}");
    deliver_all(&issuer, &[&alice], restore_now).await;
    let v2: HeldRow = store::get_row(&alice.host, HELD, &store::held_key(&p1.eep_id, 2))
        .await
        .unwrap()
        .expect("Alice learns of version 2");
    assert_eq!(v2.holder_did, bob.master_did);
    assert!(!v2.is_mine(&alice.master_did));
    let check = crate::app::transfer::transfer_check(
        &alice.host,
        TransferCheckInput {
            side: TransferSide::Giver,
            terms: terms(&v1, 20_000),
            currency: "INR".to_string(),
            giver_did: alice.master_did.clone(),
        },
    )
    .await
    .unwrap_err();
    assert_eq!(error_code(&check), "version-superseded");
}

#[tokio::test]
async fn a_repeat_answer_is_sent_again_and_ask_again_starts_at_call_one() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    let bob = person();
    trust_all(&[&issuer, &alice, &bob], now);
    let v1 = issue_to_alice(&issuer, &alice, now).await;
    let t = terms(&v1, 20_000);
    let e = lock_and_endorse(&alice, &bob, &v1, t, "rec_deal", "c1", now).await;
    let (req_id, params) = take_and_request(&bob, &e, &v1, "rec_deal", "c1", now).await;
    let resp = invoke_verified(&issuer.host, "obligation.reissue", params.clone()).await;
    assert!(resp.error.is_none());
    drive_issuer(&issuer, now).await;
    wait_before_deliver(&issuer, now).await;

    // Ask again while there is no answer: denied within the hour after the
    // first ask-again.
    bob.host.set_now(now + 5);
    let ask = syneroym_roym_core::method::obligation::AskAgainInput {
        agreement: "rec_deal".into(),
        commitment_id: "c1".into(),
    };
    crate::app::transfer::ask::ask_again(&bob.host, ask.clone()).await.unwrap();
    let second = crate::app::transfer::ask::ask_again(&bob.host, ask).await.unwrap_err();
    assert_eq!(error_code(&second), "rate-limited");
    let take: TakeRow = bob
        .host
        .stored_rows(HELD)
        .into_iter()
        .find_map(|(id, bytes)| {
            id.starts_with("take:").then(|| serde_json::from_slice(&bytes).ok()).flatten()
        })
        .unwrap();
    assert_eq!(take.send_count, 1, "a new request starts at call 1");
    assert_ne!(take.request_record_id, req_id);

    deliver_all(&issuer, &[&alice, &bob], now).await;
    let before_out = issuer.host.stored_rows(EEPS).len();
    let resp = invoke_verified(&issuer.host, "obligation.reissue", params).await;
    assert!(resp.error.is_none(), "repeat: {resp:?}");
    wait_before_deliver(&issuer, now).await;
    let new_outs =
        issuer.host.stored_rows(EEPS).into_iter().filter(|(id, _)| id.starts_with("out:")).count();
    assert!(new_outs >= 2, "repeat queues the answer again (rows {}", before_out);
}

#[tokio::test]
async fn next_calls_follow_the_waiting_times_and_keep_the_first_deposit() {
    use syneroym_app_host::types::queued::{CallStatus, QueuedState, ReceiverMailbox};
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    let bob = person();
    trust_all(&[&issuer, &alice, &bob], now);
    let v1 = issue_to_alice(&issuer, &alice, now).await;
    let t = terms(&v1, 20_000);
    let e = lock_and_endorse(&alice, &bob, &v1, t, "rec_deal", "c1", now).await;
    let (req_id, _params) = take_and_request(&bob, &e, &v1, "rec_deal", "c1", now).await;
    bob.host.set_now(now);
    let _ = drive::drive_at(&bob.host, now).await.unwrap();
    bob.host.set_queued_status(
        format!("{req_id}:1"),
        Some(CallStatus {
            state: QueuedState::Delivered,
            receiver_mailbox: ReceiverMailbox::NoMailbox,
            deposit_proofs: vec!["proof-first".to_string()],
        }),
    );
    let _ = drive::drive_at(&bob.host, now).await.unwrap();
    let take: TakeRow = bob
        .host
        .stored_rows(HELD)
        .into_iter()
        .find_map(|(id, bytes)| {
            id.starts_with("take:").then(|| serde_json::from_slice(&bytes).ok()).flatten()
        })
        .unwrap();
    assert_eq!(take.first_deposit.as_deref(), Some("proof-first"));
    // Not before 7 days.
    let _ = drive::drive_at(&bob.host, now + 6 * DAY).await.unwrap();
    assert!(
        !bob.host
            .stored_rows(HELD)
            .iter()
            .any(|(id, _)| id == &store::out_key(&format!("{req_id}:2")))
    );
    // After 7 days the second call is made and carries the first proof.
    let _ = drive::drive_at(&bob.host, now + 7 * DAY).await.unwrap();
    let out2 = store::get_row::<_, store::OutRow>(
        &bob.host,
        HELD,
        &store::out_key(&format!("{req_id}:2")),
    )
    .await
    .unwrap()
    .expect("second call");
    let params2: Value = serde_json::from_str(&out2.request).unwrap();
    assert_eq!(params2["params"]["first_deposit"], Value::String("proof-first".into()));

    // A call that never reached the issuer (given-up) allows the next one at once.
    bob.host.set_queued_status(
        format!("{req_id}:2"),
        Some(CallStatus {
            state: QueuedState::GivenUp,
            receiver_mailbox: ReceiverMailbox::Unknown,
            deposit_proofs: vec![],
        }),
    );
    let _ = drive::drive_at(&bob.host, now + 7 * DAY).await.unwrap();
    assert!(
        bob.host
            .stored_rows(HELD)
            .iter()
            .any(|(id, _)| id == &store::out_key(&format!("{req_id}:3")))
    );
}

#[tokio::test]
async fn a_holders_own_request_starts_seven_days_after_the_endorsement() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    let bob = person();
    trust_all(&[&issuer, &alice, &bob], now);
    let v1 = issue_to_alice(&issuer, &alice, now).await;
    let t = terms(&v1, 20_000);
    let e = lock_and_endorse(&alice, &bob, &v1, t, "rec_deal", "c1", now).await;
    let _ = e;
    alice.host.set_now(now + 6 * DAY);
    let _ = drive::drive_at(&alice.host, now + 6 * DAY).await.unwrap();
    assert!(!alice.host.stored_rows(HELD).iter().any(|(id, _)| id.starts_with("ask:")));
    alice.host.set_now(now + 7 * DAY);
    let _ = drive::drive_at(&alice.host, now + 7 * DAY).await.unwrap();
    let ask: store::OwnRequestRow = alice
        .host
        .stored_rows(HELD)
        .into_iter()
        .find_map(|(id, bytes)| {
            id.starts_with("ask:").then(|| serde_json::from_slice(&bytes).ok()).flatten()
        })
        .expect("A asks the issuer 7 days after endorsing");
    assert_eq!(ask.send_count, 1);
}

#[tokio::test]
async fn a_late_request_waits_seven_days_then_gets_eep_expired() {
    let real_now = clock_now();
    let issue_time = real_now.saturating_sub(8 * DAY);
    let issuer = crate::app::tests::person_cert_at(issue_time - 100);
    let alice = crate::app::tests::person_cert_at(issue_time - 100);
    let bob = crate::app::tests::person_cert_at(issue_time - 100);
    trust_all(&[&issuer, &alice, &bob], real_now);
    issuer.use_service_id();
    issuer.host.set_now(issue_time);
    let out = crate::app::issue::issue(
        &issuer.host,
        IssueInput {
            agreement: "rec_agr_late".to_string(),
            commitment_id: "c1".to_string(),
            holder_did: alice.master_did.clone(),
            currency: "INR".to_string(),
            face_value_minor: 20_000,
            expires_in_secs: 7 * DAY,
            transferable: true,
            home_exchange: None,
            found_card: None,
        },
    )
    .await
    .unwrap();
    let v1 = out.envelope;
    alice.host.set_now(issue_time);
    alice.use_service_id();
    receive::receive(&alice.host, ReceiveInput { envelope: v1.clone() }).await.unwrap();
    let env = Envelope::from_json(&v1).unwrap();
    let payload = syneroym_roym_core::eep::parse_payload(&env.payload).unwrap();
    assert!(payload.expires_at_secs <= real_now, "version is expired");
    let e = forged_endorsement(&alice, &bob, &v1, "rec_late", "c1", real_now).await;
    let (_req, params) = take_and_request(&bob, &e, &v1, "rec_late", "c1", real_now).await;
    issuer.host.set_now(real_now);
    let resp = invoke_verified(&issuer.host, "obligation.reissue", params).await;
    assert!(resp.error.is_none(), "late request is accepted: {resp:?}");
    assert!(issuer.host.stored_rows(EEPS).iter().any(|(id, _)| id.starts_with("late:")));
    drive_issuer(&issuer, real_now).await;
    assert!(!issuer.host.stored_rows(EEPS).iter().any(|(id, _)| id.starts_with("refsig:")));
    let later = real_now + 7 * DAY;
    issuer.host.set_now(later);
    drive_issuer(&issuer, later).await;
    let refusals: Vec<store::RefSigRow> = issuer
        .host
        .stored_rows(EEPS)
        .into_iter()
        .filter_map(|(id, bytes)| {
            id.starts_with("refsig:").then(|| serde_json::from_slice(&bytes).ok()).flatten()
        })
        .collect();
    assert_eq!(refusals.len(), 1);
    assert_eq!(refusals[0].reason, "eep-expired");
}

#[tokio::test]
async fn limit_check_counts_an_eep_that_is_on_its_way_in() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    let bob = person();
    trust_all(&[&issuer, &alice, &bob], now);
    let v1 = issue_to_alice(&issuer, &alice, now).await;
    let t = terms(&v1, 20_000);
    let e = lock_and_endorse(&alice, &bob, &v1, t, "rec_deal", "c1", now).await;
    let _ = take_and_request(&bob, &e, &v1, "rec_deal", "c1", now).await;
    bob.host.set_now(now);
    let out = crate::app::holding_limit::check_at(
        &bob.host,
        syneroym_roym_core::method::obligation::LimitCheckInput {
            issuer_did: issuer.master_did.clone(),
            currency: "INR".into(),
            add_minor: 0,
            returning: Vec::new(),
        },
        now,
    )
    .await
    .unwrap();
    assert_eq!(out.held_minor, 20_000);
}

#[tokio::test]
async fn partial_transfer_gives_a_its_closing_and_part_and_the_logs_record_the_events() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    let bob = person();
    trust_all(&[&issuer, &alice, &bob], now);
    let (alice, bob, issuer, v1) = whole_flow_partial(now).await;
    let p1 =
        syneroym_roym_core::eep::parse_payload(&Envelope::from_json(&v1).unwrap().payload).unwrap();
    let closing: HeldRow = store::get_row(&alice.host, HELD, &store::held_key(&p1.eep_id, 2))
        .await
        .unwrap()
        .expect("A holds the closing version");
    assert_eq!(closing.status, "closed");
    let closing_payload = syneroym_roym_core::eep::parse_payload(
        &Envelope::from_json(&closing.envelope).unwrap().payload,
    )
    .unwrap();
    let Cause::Split { parts, .. } = closing_payload.cause else { panic!() };
    let part2: HeldRow = store::get_row(&alice.host, HELD, &store::held_key(&parts[1].eep_id, 1))
        .await
        .unwrap()
        .expect("A holds part 2");
    assert!(part2.is_mine(&alice.master_did));
    let part1_on_a: HeldRow =
        store::get_row(&alice.host, HELD, &store::held_key(&parts[0].eep_id, 1))
            .await
            .unwrap()
            .expect("A stores B's part without holding it");
    assert!(!part1_on_a.is_mine(&alice.master_did));

    // Log events on the three nodes.
    let issuer_log =
        crate::app::eeplog::list_at(&issuer.host, Default::default(), now).await.unwrap();
    assert!(
        issuer_log
            .entries
            .iter()
            .any(|e| e.event == syneroym_roym_core::eep::log::EepLogEvent::EepReissued),
        "issuer logs eep-reissued"
    );
    let alice_log =
        crate::app::eeplog::list_at(&alice.host, Default::default(), now).await.unwrap();
    assert!(
        alice_log
            .entries
            .iter()
            .any(|e| e.event == syneroym_roym_core::eep::log::EepLogEvent::EepPassed),
        "A logs eep-passed"
    );
    let bob_log = crate::app::eeplog::list_at(&bob.host, Default::default(), now).await.unwrap();
    assert!(
        bob_log
            .entries
            .iter()
            .any(|e| e.event == syneroym_roym_core::eep::log::EepLogEvent::EepTaken),
        "B logs eep-taken"
    );
}

async fn whole_flow_partial(now: u64) -> (Person, Person, Person, String) {
    let issuer = person();
    let alice = person();
    let bob = person();
    trust_all(&[&issuer, &alice, &bob], now);
    let v1 = issue_to_alice(&issuer, &alice, now).await;
    let t = terms(&v1, 8_000);
    let e = lock_and_endorse(&alice, &bob, &v1, t, "rec_deal", "c1", now).await;
    let (_req, params) = take_and_request(&bob, &e, &v1, "rec_deal", "c1", now).await;
    let resp = invoke_verified(&issuer.host, "obligation.reissue", params).await;
    assert!(resp.error.is_none(), "reissue: {resp:?}");
    drive_issuer(&issuer, now).await;
    wait_before_deliver(&issuer, now).await;
    deliver_all(&issuer, &[&alice, &bob], now).await;
    (alice, bob, issuer, v1)
}

#[tokio::test]
async fn a_forks_reissue_request_gets_version_unknown_and_records_the_fork() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    let bob = person();
    trust_all(&[&issuer, &alice, &bob], now);
    let v1 = issue_to_alice(&issuer, &alice, now).await;
    let env = Envelope::from_json(&v1).unwrap();
    let payload = syneroym_roym_core::eep::parse_payload(&env.payload).unwrap();
    // Replace the issuer's stored copy of v1 with another signed record id.
    issuer.host.set_now(now + 1);
    let other = crate::app::records::sign_eep_payload(
        &issuer.host,
        &EepPayload { version: 1, ..payload.clone() },
    )
    .await
    .unwrap();
    assert_ne!(other, v1);
    let row = crate::app::issue::build_row(
        &other,
        &crate::app::records::verify_eep(&issuer.host, &other, now).await.unwrap().0,
    )
    .unwrap();
    issuer.host.set_storage_row(EEPS, &version_key(&payload.eep_id, 1), &row);
    let e = forged_endorsement(&alice, &bob, &v1, "rec_fork", "c1", now).await;
    let (_req2, params) = take_and_request(&bob, &e, &v1, "rec_fork", "c1", now).await;
    let resp = invoke_verified(&issuer.host, "obligation.reissue", params).await;
    assert!(resp.error.is_none(), "fork request: {resp:?}");
    drive_issuer(&issuer, now).await;
    let refusals: Vec<store::RefSigRow> = issuer
        .host
        .stored_rows(EEPS)
        .into_iter()
        .filter_map(|(id, bytes)| {
            id.starts_with("refsig:").then(|| serde_json::from_slice(&bytes).ok()).flatten()
        })
        .collect();
    assert_eq!(refusals.len(), 1);
    assert_eq!(refusals[0].reason, "version-unknown");
    assert!(issuer.host.stored_rows(EEPS).iter().any(|(id, _)| id.starts_with("fork:")));
}

#[tokio::test]
async fn a_holder_who_lost_its_rows_gets_a_part_back_with_a_holdings_request() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    let bob = person();
    trust_all(&[&issuer, &alice, &bob], now);
    let (alice, _bob, issuer, v1) = whole_flow_partial(now).await;
    let p1 =
        syneroym_roym_core::eep::parse_payload(&Envelope::from_json(&v1).unwrap().payload).unwrap();
    let closing: HeldRow =
        store::get_row(&alice.host, HELD, &store::held_key(&p1.eep_id, 2)).await.unwrap().unwrap();
    let closing_payload = syneroym_roym_core::eep::parse_payload(
        &Envelope::from_json(&closing.envelope).unwrap().payload,
    )
    .unwrap();
    let Cause::Split { parts, .. } = closing_payload.cause else { panic!() };
    let part2_id = parts[1].eep_id.clone();
    // Wipe Alice's held rows, as after a restore or a loss.
    let held_ids: Vec<String> = alice
        .host
        .stored_rows(HELD)
        .into_iter()
        .map(|(id, _)| id)
        .filter(|id| id.starts_with("held:"))
        .collect();
    for id in held_ids {
        alice.host.remove_storage_row(HELD, &id);
    }
    alice.host.set_now(now);
    let out = crate::app::holdings::request(
        &alice.host,
        syneroym_roym_core::method::obligation::HoldingsRequestInput {
            issuer_did: issuer.master_did.clone(),
            issuer_address: issuer.address(),
        },
    )
    .await
    .unwrap();
    let env = Envelope::from_json(&out.record_id).ok();
    let _ = env;
    let row: store::HolderHoldingsRow =
        store::get_row(&alice.host, HELD, &store::holder_holdings_key(&out.record_id))
            .await
            .unwrap()
            .unwrap();
    issuer.host.set_now(now);
    let resp = crate::app::holdings::receive_holdings(
        &issuer.host,
        syneroym_roym_core::method::obligation::HoldingsInput { request: row.envelope },
    )
    .await;
    assert!(resp.is_ok(), "holdings: {resp:?}");
    deliver_all(&issuer, &[&alice], now).await;
    let part2: HeldRow = store::get_row(&alice.host, HELD, &store::held_key(&part2_id, 1))
        .await
        .unwrap()
        .expect("Alice gets her part back");
    assert!(part2.is_mine(&alice.master_did));
}

#[tokio::test]
async fn the_sixth_reissue_of_one_eep_in_a_day_gets_retry_later() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    let bob = person();
    trust_all(&[&issuer, &alice, &bob], now);
    let v1 = issue_to_alice(&issuer, &alice, now).await;
    let env = Envelope::from_json(&v1).unwrap();
    let payload = syneroym_roym_core::eep::parse_payload(&env.payload).unwrap();
    for _ in 0..5 {
        crate::app::limits::take_reissue_day(&issuer.host, &payload.eep_id, now).await.unwrap();
    }
    let e = forged_endorsement(&alice, &bob, &v1, "rec_limit", "c1", now).await;
    let (_req, params) = take_and_request(&bob, &e, &v1, "rec_limit", "c1", now).await;
    let resp = invoke_verified(&issuer.host, "obligation.reissue", params).await;
    assert_eq!(error_code(&resp), "retry-later");
}

#[tokio::test]
async fn after_a_restore_an_answered_split_part_is_accepted_for_passing() {
    let now = clock_now().saturating_sub(300);
    let issuer = crate::app::tests::person_cert_at(now);
    let alice = crate::app::tests::person_cert_at(now);
    let bob = crate::app::tests::person_cert_at(now);
    trust_all(&[&issuer, &alice, &bob], now);
    let v1 = issue_to_alice(&issuer, &alice, now).await;
    let t = terms(&v1, 8_000);
    let e = lock_and_endorse(&alice, &bob, &v1, t, "rec_deal", "c1", now).await;
    let (_req, params) = take_and_request(&bob, &e, &v1, "rec_deal", "c1", now).await;
    let resp = invoke_verified(&issuer.host, "obligation.reissue", params).await;
    assert!(resp.error.is_none(), "reissue: {resp:?}");
    drive_issuer(&issuer, now).await;
    wait_before_deliver(&issuer, now).await;
    deliver_all(&issuer, &[&alice, &bob], now).await;
    let p1 =
        syneroym_roym_core::eep::parse_payload(&Envelope::from_json(&v1).unwrap().payload).unwrap();
    let closing: HeldRow =
        store::get_row(&alice.host, HELD, &store::held_key(&p1.eep_id, 2)).await.unwrap().unwrap();
    let closing_payload = syneroym_roym_core::eep::parse_payload(
        &Envelope::from_json(&closing.envelope).unwrap().payload,
    )
    .unwrap();
    let Cause::Split { parts, .. } = closing_payload.cause else { panic!() };
    let part2_id = parts[1].eep_id.clone();
    let part2: HeldRow =
        store::get_row(&alice.host, HELD, &store::held_key(&part2_id, 1)).await.unwrap().unwrap();
    let restore_now = clock_now();
    alice.host.set_storage_row(
        store::SETTINGS,
        store::RESTORE_LATEST_ID,
        &store::RestoreRow {
            backup_at_secs: now + 100,
            restored_at_secs: restore_now.saturating_sub(5),
        },
    );
    alice.host.set_now(restore_now);
    drive::drive_at(&alice.host, restore_now).await.unwrap();
    let row = alice
        .host
        .stored_rows(HELD)
        .into_iter()
        .find_map(|(id, bytes)| {
            id.starts_with("holdings:")
                .then(|| serde_json::from_slice::<store::HolderHoldingsRow>(&bytes).ok())
                .flatten()
        })
        .expect("holdings request");
    issuer.host.set_now(restore_now);
    let res = crate::app::holdings::receive_holdings(
        &issuer.host,
        syneroym_roym_core::method::obligation::HoldingsInput { request: row.envelope },
    )
    .await;
    assert!(res.is_ok(), "holdings: {res:?}");
    deliver_all(&issuer, &[&alice], restore_now).await;
    let asked =
        store::get_row::<_, store::AskedRow>(&alice.host, HELD, &store::asked_key(&part2_id, 1))
            .await
            .unwrap();
    assert!(asked.is_some(), "the part's own asked row was written");
    let payload = syneroym_roym_core::eep::parse_payload(
        &Envelope::from_json(&part2.envelope).unwrap().payload,
    )
    .unwrap();
    let check = crate::app::transfer::transfer_check(
        &alice.host,
        TransferCheckInput {
            side: TransferSide::Giver,
            terms: terms(&part2.envelope, payload.face_value_minor),
            currency: "INR".into(),
            giver_did: alice.master_did.clone(),
        },
    )
    .await;
    assert!(check.is_ok(), "the answered part can be passed: {check:?}");
}
