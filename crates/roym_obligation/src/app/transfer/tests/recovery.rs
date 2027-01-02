//! Service tests for recovery, holdings, locks and refusal delivery.

use syneroym_app_host::types::queued::{CallStatus, QueuedState, ReceiverMailbox};
use syneroym_roym_core::{
    eep::{
        self,
        requests::{DeclineCode, EepDeclinePayload},
        transfer::{EepReissueRefusalPayload, RefusalReason},
    },
    method::obligation::{
        AskAgainInput, DeliverInput, HoldingsInput, IssueInput, TransferStateInput,
    },
    record::Envelope,
};

use super::*;
use crate::app::{
    drive, holdings,
    store::{
        self, EEPS, HELD, HolderHoldingsRow, IssuerDemandRow, LockAnswerRow, LockRow, LockUse,
        OwnRequestRow, PendingAckRow, RefSigRow, RefusalRow,
    },
};

async fn issue_named(issuer: &Person, alice: &Person, agreement: &str, now: u64) -> String {
    issuer.use_service_id();
    issuer.host.set_now(now);
    let out = crate::app::issue::issue(
        &issuer.host,
        IssueInput {
            agreement: agreement.to_string(),
            commitment_id: "c1".to_string(),
            holder_did: alice.master_did.clone(),
            currency: "INR".to_string(),
            face_value_minor: 20_000,
            expires_in_secs: 40 * DAY,
            transferable: true,
            home_exchange: None,
            found_card: None,
        },
    )
    .await
    .unwrap();
    alice.host.set_now(now);
    alice.use_service_id();
    receive::receive(&alice.host, ReceiveInput { envelope: out.envelope.clone() }).await.unwrap();
    out.envelope
}

#[tokio::test]
async fn a_refusal_after_the_end_date_is_stored_and_a_new_lock_names_it() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    let bob = person();
    trust_all(&[&issuer, &alice, &bob], now);
    let v1 = issue_to_alice(&issuer, &alice, now).await;
    let t = terms(&v1, 20_000);
    let endorsement = lock_and_endorse(&alice, &bob, &v1, t.clone(), "rec_old", "c1", now).await;
    let end = syneroym_roym_core::eep::transfer::endorsement_end(now, track_end(now)).unwrap();
    let later = end + DAY + 1;
    alice.host.set_now(later);
    drive::drive_at(&alice.host, later).await.unwrap();
    assert!(
        alice.host.stored_rows(HELD).iter().any(|(id, _)| id.starts_with("lockfree:")),
        "the date freed the lock"
    );

    let p1 = eep::parse_payload(&Envelope::from_json(&v1).unwrap().payload).unwrap();
    let end_env = Envelope::from_json(&endorsement).unwrap();
    let refusal_payload = EepReissueRefusalPayload {
        eep_id: p1.eep_id.clone(),
        version: 1,
        eep_record: end_env.payload.get("eep_record").unwrap().as_str().unwrap().to_string(),
        issuer_did: p1.issuer_did.clone(),
        holder_did: alice.master_did.clone(),
        endorsement: Some(end_env.record_id().unwrap()),
        reason: RefusalReason::EndorsementEnded,
        used_by: None,
    };
    issuer.host.set_now(clock_now());
    let refusal_env =
        crate::app::records::sign_reissue_refusal(&issuer.host, &refusal_payload).await.unwrap();
    alice.host.set_now(later);
    assert!(
        crate::app::receive::accept_delivery(&alice.host, None, &refusal_env, later).await.is_ok(),
        "the refusal is stored after the date freed the lock"
    );
    assert!(
        alice.host.stored_rows(HELD).iter().any(|(id, _)| id.starts_with("lockanswer:")),
        "the refusal answer row exists"
    );

    let mut with_refusal = t;
    with_refusal.refusals = vec![refusal_env];
    let check = crate::app::transfer::transfer_check(
        &alice.host,
        TransferCheckInput {
            side: TransferSide::Giver,
            terms: with_refusal.clone(),
            currency: "INR".into(),
            giver_did: alice.master_did.clone(),
        },
    )
    .await;
    assert!(check.is_ok(), "check after the refusal: {check:?}");
    let lock = crate::app::transfer::lock::transfer_lock(
        &alice.host,
        TransferLockInput {
            agreement: "rec_new".into(),
            commitment_id: "c2".into(),
            terms: with_refusal,
            to_did: bob.master_did.clone(),
            quote_expires_at_secs: later + DAY,
        },
    )
    .await;
    assert!(lock.is_ok(), "a new lock names the refusal: {lock:?}");
}

#[tokio::test]
async fn a_version_refusal_answers_every_waiting_take_and_every_lock_round() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    let bob = person();
    trust_all(&[&issuer, &alice, &bob], now);
    issuer.use_service_id();
    issuer.host.set_now(now);
    let out = crate::app::issue::issue(
        &issuer.host,
        IssueInput {
            agreement: "rec_nt".into(),
            commitment_id: "c1".into(),
            holder_did: alice.master_did.clone(),
            currency: "INR".into(),
            face_value_minor: 20_000,
            expires_in_secs: 40 * DAY,
            transferable: false,
            home_exchange: None,
            found_card: None,
        },
    )
    .await
    .unwrap();
    let v1 = out.envelope;
    alice.host.set_now(now);
    alice.use_service_id();
    receive::receive(&alice.host, ReceiveInput { envelope: v1.clone() }).await.unwrap();
    let e1 = forged_endorsement(&alice, &bob, &v1, "rec_one", "c1", now).await;
    let e2 = forged_endorsement(&alice, &bob, &v1, "rec_two", "c2", now).await;
    let (_req1, params1) = take_and_request(&bob, &e1, &v1, "rec_one", "c1", now).await;
    take_and_request(&bob, &e2, &v1, "rec_two", "c2", now).await;
    let resp = invoke_verified(&issuer.host, "obligation.reissue", params1).await;
    assert!(resp.error.is_none());
    drive_issuer(&issuer, now).await;
    let sig = issuer
        .host
        .stored_rows(EEPS)
        .into_iter()
        .find_map(|(id, bytes)| {
            id.starts_with("refsig:")
                .then(|| serde_json::from_slice::<RefSigRow>(&bytes).ok())
                .flatten()
        })
        .expect("version refusal");
    bob.host.set_now(now);
    let resp = invoke_verified(
        &bob.host,
        "obligation.deliver",
        serde_json::to_value(DeliverInput { answers: None, records: vec![sig.envelope.clone()] })
            .unwrap(),
    )
    .await;
    assert!(resp.error.is_none(), "deliver to B: {resp:?}");
    let takes: Vec<TakeRow> = bob
        .host
        .stored_rows(HELD)
        .into_iter()
        .filter_map(|(id, bytes)| {
            id.starts_with("take:").then(|| serde_json::from_slice(&bytes).ok()).flatten()
        })
        .collect();
    assert_eq!(takes.len(), 2);
    assert!(takes.iter().all(|take| take.answer.is_some()), "both takes get the refusal");

    // Two endorsed lock rounds both get the answer.
    let p1 = eep::parse_payload(&Envelope::from_json(&v1).unwrap().payload).unwrap();
    for round in 1..=2u32 {
        let row = LockUse::Endorsed {
            envelope: format!("end_{round}"),
            record_id: format!("rec_end_{round}"),
            issued_at_secs: now,
            valid_until_secs: now + 10 * DAY,
            after_refusals: Vec::new(),
            part_minor: None,
        };
        alice.host.set_storage_row(HELD, &store::lockuse_key(&p1.eep_id, 1, round), &row);
    }
    let text = sig.envelope.clone();
    alice.host.set_now(now);
    assert!(
        crate::app::receive::accept_delivery(&alice.host, None, &text, now).await.is_ok(),
        "refusal stored on A"
    );
    for round in 1..=2u32 {
        let answer = store::get_row::<_, LockAnswerRow>(
            &alice.host,
            HELD,
            &store::lockanswer_key(&p1.eep_id, 1, round),
        )
        .await
        .unwrap()
        .expect("every lock round is answered");
        assert_eq!(answer.kind, "refusal");
    }
}

#[tokio::test]
async fn a_holdings_answer_marks_each_entry_on_its_own() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    trust_all(&[&issuer, &alice], now);
    let v1 = issue_named(&issuer, &alice, "rec_h1", now).await;
    let v2 = issue_named(&issuer, &alice, "rec_h2", now).await;
    let p1 = eep::parse_payload(&Envelope::from_json(&v1).unwrap().payload).unwrap();
    let p2 = eep::parse_payload(&Envelope::from_json(&v2).unwrap().payload).unwrap();
    let restore_now = clock_now();
    alice.host.set_storage_row(
        store::SETTINGS,
        store::RESTORE_LATEST_ID,
        &store::RestoreRow { backup_at_secs: now + 1_000, restored_at_secs: restore_now },
    );
    alice.host.set_now(restore_now);
    drive::drive_at(&alice.host, restore_now).await.unwrap();
    let row = alice
        .host
        .stored_rows(HELD)
        .into_iter()
        .find_map(|(id, bytes)| {
            id.starts_with("holdings:")
                .then(|| serde_json::from_slice::<HolderHoldingsRow>(&bytes).ok())
                .flatten()
        })
        .expect("holdings request");
    let req_env = Envelope::from_json(&row.envelope).unwrap();
    let req_payload: eep::requests::EepHoldingsRequestPayload =
        serde_json::from_value(req_env.payload).unwrap();
    assert_eq!(req_payload.versions.len(), 2);
    issuer.host.set_now(restore_now);
    let res =
        holdings::receive_holdings(&issuer.host, HoldingsInput { request: row.envelope.clone() })
            .await;
    assert!(res.is_ok(), "holdings: {res:?}");
    let out = issuer
        .host
        .stored_rows(EEPS)
        .into_iter()
        .find_map(|(id, bytes)| {
            if !id.starts_with("out:") {
                return None;
            }
            let out = serde_json::from_slice::<store::OutRow>(&bytes).ok()?;
            (out.method == "obligation.deliver").then_some(out)
        })
        .expect("holdings answer call");
    let parsed: syneroym_roym_core::envelope::Request = serde_json::from_str(&out.request).unwrap();
    let records: Vec<String> = parsed.params["records"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    let answers = row.request_record_id.clone();
    alice.host.set_now(restore_now);
    let total = records.len();
    for (index, record) in records.into_iter().enumerate() {
        let resp = invoke_verified(
            &alice.host,
            "obligation.deliver",
            serde_json::to_value(DeliverInput {
                answers: Some(answers.clone()),
                records: vec![record],
            })
            .unwrap(),
        )
        .await;
        assert!(resp.error.is_none(), "deliver: {resp:?}");
        let asked_count = alice
            .host
            .stored_rows(HELD)
            .into_iter()
            .filter(|(id, _)| id.starts_with("asked:"))
            .count();
        assert_eq!(
            asked_count,
            index + 1,
            "only the answered entry is marked after {} of {total}",
            index + 1
        );
    }
    for (eep_id, version) in [(&p1.eep_id, 1u32), (&p2.eep_id, 1u32)] {
        let asked = store::get_row::<_, store::AskedRow>(
            &alice.host,
            HELD,
            &store::asked_key(eep_id, version),
        )
        .await
        .unwrap();
        assert!(asked.is_some(), "asked row for {eep_id}");
    }
}

#[tokio::test]
async fn sixty_five_live_versions_take_two_holdings_requests_one_hour_apart() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    trust_all(&[&issuer, &alice], now);
    for i in 0..65 {
        issue_named(&issuer, &alice, &format!("rec_many_{i}"), now).await;
    }
    // Drop the 65 issue acknowledgements so their hourly send cap does not
    // delay the holdings request.
    let old_ids: Vec<String> = alice
        .host
        .stored_rows(HELD)
        .into_iter()
        .map(|(id, _)| id)
        .filter(|id| {
            id.starts_with("ack:")
                || id.starts_with("out:")
                || id.starts_with("sent:")
                || id.starts_with("pendingack:")
        })
        .collect();
    for id in old_ids {
        alice.host.remove_storage_row(HELD, &id);
    }
    let restore_now = clock_now();
    alice.host.set_storage_row(
        store::SETTINGS,
        store::RESTORE_LATEST_ID,
        &store::RestoreRow { backup_at_secs: now + 1_000, restored_at_secs: restore_now },
    );
    alice.host.set_now(restore_now);
    drive::drive_at(&alice.host, restore_now).await.unwrap();
    let first: HolderHoldingsRow = alice
        .host
        .stored_rows(HELD)
        .into_iter()
        .find_map(|(id, bytes)| {
            id.starts_with("holdings:").then(|| serde_json::from_slice(&bytes).ok()).flatten()
        })
        .expect("first request");
    let env = Envelope::from_json(&first.envelope).unwrap();
    let payload: eep::requests::EepHoldingsRequestPayload =
        serde_json::from_value(env.payload).unwrap();
    assert_eq!(payload.versions.len(), 64);
    issuer.host.set_now(restore_now);
    holdings::receive_holdings(&issuer.host, HoldingsInput { request: first.envelope.clone() })
        .await
        .unwrap();
    deliver_all(&issuer, &[&alice], restore_now).await;
    let asked_count =
        alice.host.stored_rows(HELD).into_iter().filter(|(id, _)| id.starts_with("asked:")).count();
    assert_eq!(asked_count, 64, "all 64 entries were marked asked");
    // Mark the first send delivered and poll it.
    alice.host.set_queued_status(
        first.request_record_id.clone(),
        Some(CallStatus {
            state: QueuedState::Delivered,
            receiver_mailbox: ReceiverMailbox::NoMailbox,
            deposit_proofs: vec![],
        }),
    );
    alice.host.set_now(restore_now + 1);
    drive::drive_at(&alice.host, restore_now + 1).await.unwrap();
    // A final status is read once more to mark it final_read.
    drive::drive_at(&alice.host, restore_now + 2).await.unwrap();
    alice.host.set_now(restore_now + 3_601);
    drive::drive_at(&alice.host, restore_now + 3_601).await.unwrap();
    let holdings_rows: Vec<HolderHoldingsRow> = alice
        .host
        .stored_rows(HELD)
        .into_iter()
        .filter(|(id, _)| id.starts_with("holdings:"))
        .filter_map(|(_, bytes)| serde_json::from_slice(&bytes).ok())
        .collect();
    assert_eq!(
        holdings_rows.len(),
        2,
        "the second request is made after one hour; states: {:?}",
        holdings_rows
            .iter()
            .map(|r| (r.request_record_id.clone(), r.send.state.clone(), r.send.final_read))
            .collect::<Vec<_>>()
    );
}

#[tokio::test]
async fn transfer_rows_are_kept_until_thirty_days_past_expiry_and_end_then_deleted() {
    let now = clock_now() + 100;
    let (alice, _bob, issuer, v1) = whole_flow(now, None).await;
    let p1 = eep::parse_payload(&Envelope::from_json(&v1).unwrap().payload).unwrap();
    let old_refusal = RefusalRow {
        kind: "refusal".into(),
        eep_id: p1.eep_id.clone(),
        version: 1,
        eep_record: Envelope::from_json(&v1).unwrap().record_id().unwrap(),
        holder_did: alice.master_did.clone(),
        reason: "eep-not-transferable".into(),
        used_by: None,
        endorsement: None,
        reply_to_request: alice.address(),
        reply_to_endorsement: alice.address(),
        arrived_at_secs: now,
        created_at_secs: now,
    };
    issuer.host.set_storage_row(EEPS, &store::refusal_key(&p1.eep_id, 1), &old_refusal);
    let has_row = |id_prefix: &str| {
        issuer.host.stored_rows(EEPS).iter().any(|(id, _)| id.starts_with(id_prefix))
    };
    assert!(has_row("answer:") && has_row("done:") && has_row("anssend:"));
    issuer.host.set_now(now + 10 * DAY);
    drive::drive_at(&issuer.host, now + 10 * DAY).await.unwrap();
    assert!(has_row("answer:") && has_row("done:"), "rows stay before expiry plus 30 days");
    let far = now + 80 * DAY;
    issuer.host.set_now(far);
    drive::drive_at(&issuer.host, far).await.unwrap();
    for prefix in ["answer:", "done:", "anssend:", "refusal:", "refsig:"] {
        assert!(!has_row(prefix), "{prefix} rows are deleted after the keep time");
    }
}

#[tokio::test]
async fn a_decline_cap_leaves_the_demand_open_and_it_is_declined_the_next_day() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    let bob = person();
    trust_all(&[&issuer, &alice, &bob], now);
    let v1 = issue_to_alice(&issuer, &alice, now).await;
    let p1 = eep::parse_payload(&Envelope::from_json(&v1).unwrap().payload).unwrap();
    let t = terms(&v1, 20_000);
    let e = lock_and_endorse(&alice, &bob, &v1, t, "rec_dmd", "c1", now).await;
    let (_req, params) = take_and_request(&bob, &e, &v1, "rec_dmd", "c1", now).await;
    let demand = IssuerDemandRow {
        kind: "demand".into(),
        envelope: "rec_demand_env".into(),
        version_envelope: v1.clone(),
        eep_id: p1.eep_id.clone(),
        version: 1,
        holder_did: alice.master_did.clone(),
        intent_id: "rec_intent".into(),
        variant_id: None,
        reply_to: alice.address(),
        conversation_address: "conv".into(),
        answer_by_secs: now + 7 * DAY,
        reached_at_secs: now,
        via_mailbox: None,
        state: "received".into(),
        answered_at_secs: None,
        quote_record_id: None,
    };
    issuer.host.set_storage_row(EEPS, "dmd:rec_demand", &demand);
    let resp = invoke_verified(&issuer.host, "obligation.reissue", params).await;
    assert!(resp.error.is_none());
    // Fill the daily decline cap for this eep/version.
    for _ in 0..5 {
        crate::app::limits::take_decline_day(&issuer.host, &p1.eep_id, 1, now).await.unwrap();
    }
    drive_issuer(&issuer, now).await;
    let row: IssuerDemandRow =
        store::get_row(&issuer.host, EEPS, "dmd:rec_demand").await.unwrap().unwrap();
    assert_eq!(row.state, "received", "the demand stays open under the cap");
    // Next day the counter bucket is new and the decline is stored.
    let tomorrow = now + DAY;
    issuer.host.set_now(tomorrow);
    drive::drive_at(&issuer.host, tomorrow).await.unwrap();
    let row: IssuerDemandRow =
        store::get_row(&issuer.host, EEPS, "dmd:rec_demand").await.unwrap().unwrap();
    assert_eq!(row.state, "declined");
}

#[tokio::test]
async fn a_second_lock_with_the_same_terms_returns_the_existing_round_and_newest_round_is_numeric()
{
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    let bob = person();
    trust_all(&[&issuer, &alice, &bob], now);
    let v1 = issue_to_alice(&issuer, &alice, now).await;
    let t = terms(&v1, 20_000);
    alice.host.set_now(now);
    let input = TransferLockInput {
        agreement: "rec_lock_repeat".into(),
        commitment_id: "c1".into(),
        terms: t.clone(),
        to_did: bob.master_did.clone(),
        quote_expires_at_secs: now + DAY,
    };
    let first =
        crate::app::transfer::lock::transfer_lock(&alice.host, input.clone()).await.unwrap();
    let second = crate::app::transfer::lock::transfer_lock(&alice.host, input).await.unwrap();
    assert_eq!(first.round, second.round);

    let p1 = eep::parse_payload(&Envelope::from_json(&v1).unwrap().payload).unwrap();
    for round in [2u32, 10] {
        let row = LockRow {
            agreement: "rec_rounds".into(),
            commitment_id: "c2".into(),
            to_did: bob.master_did.clone(),
            part_minor: None,
            refusals: Vec::new(),
            created_at_secs: now,
            quote_expires_at_secs: now + DAY,
        };
        alice.host.set_storage_row(HELD, &store::lock_key(&p1.eep_id, 1, round), &row);
        let use_row = LockUse::Endorsed {
            envelope: format!("env_{round}"),
            record_id: format!("rec_round_{round}"),
            issued_at_secs: now,
            valid_until_secs: now + 10 * DAY,
            after_refusals: Vec::new(),
            part_minor: None,
        };
        alice.host.set_storage_row(HELD, &store::lockuse_key(&p1.eep_id, 1, round), &use_row);
    }
    let state = crate::app::transfer::state::transfer_state(
        &alice.host,
        TransferStateInput { agreement: "rec_rounds".into(), commitment_id: "c2".into() },
    )
    .await
    .unwrap();
    assert_eq!(state.endorsement.unwrap().record_id, "rec_round_10");
}

#[tokio::test]
async fn an_own_request_stops_when_the_answer_is_here() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    let bob = person();
    trust_all(&[&issuer, &alice, &bob], now);
    let v1 = issue_to_alice(&issuer, &alice, now).await;
    let p1 = eep::parse_payload(&Envelope::from_json(&v1).unwrap().payload).unwrap();
    let t = terms(&v1, 20_000);
    let endorsement = lock_and_endorse(&alice, &bob, &v1, t, "rec_deal", "c1", now).await;
    alice.host.set_now(now + 7 * DAY);
    drive::drive_at(&alice.host, now + 7 * DAY).await.unwrap();
    let (ask_id, mut ask) = alice
        .host
        .stored_rows(HELD)
        .into_iter()
        .find_map(|(id, bytes)| {
            (id.starts_with("ask:")).then(|| {
                let row: OwnRequestRow = serde_json::from_slice(&bytes).ok()?;
                Some((id, row))
            })?
        })
        .expect("A's own request");
    assert_eq!(ask.send_count, 1);
    ask.send.state = "given-up".into();
    ask.send.final_read = true;
    ask.send.final_at_secs = Some(now + 7 * DAY);
    alice.host.set_storage_row(HELD, &ask_id, &ask);

    let end_env = Envelope::from_json(&endorsement).unwrap();
    let refusal_payload = EepReissueRefusalPayload {
        eep_id: p1.eep_id.clone(),
        version: 1,
        eep_record: end_env.payload.get("eep_record").unwrap().as_str().unwrap().to_string(),
        issuer_did: p1.issuer_did.clone(),
        holder_did: alice.master_did.clone(),
        endorsement: Some(end_env.record_id().unwrap()),
        reason: RefusalReason::EndorsementEnded,
        used_by: None,
    };
    issuer.host.set_now(now);
    let refusal_env =
        crate::app::records::sign_reissue_refusal(&issuer.host, &refusal_payload).await.unwrap();
    alice.host.set_now(now + 7 * DAY);
    assert!(
        crate::app::receive::accept_delivery(&alice.host, None, &refusal_env, now + 7 * DAY)
            .await
            .is_ok()
    );
    drive::drive_at(&alice.host, now + 7 * DAY + 1).await.unwrap();
    let after: OwnRequestRow = store::get_row(&alice.host, HELD, &ask_id).await.unwrap().unwrap();
    assert_eq!(after.send_count, 1, "no new call after the answer exists");
    let err = crate::app::transfer::ask::ask_again(
        &alice.host,
        AskAgainInput { agreement: "rec_deal".into(), commitment_id: "c1".into() },
    )
    .await
    .unwrap_err();
    assert_eq!(error_code(&err), "already-answered");
}

#[tokio::test]
async fn a_holdings_decline_acknowledgement_uses_the_issuer_address() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    trust_all(&[&issuer, &alice], now);
    let v1 = issue_to_alice(&issuer, &alice, now).await;
    let p1 = eep::parse_payload(&Envelope::from_json(&v1).unwrap().payload).unwrap();
    alice.host.set_now(now);
    let request = holdings::request(
        &alice.host,
        syneroym_roym_core::method::obligation::HoldingsRequestInput {
            issuer_did: issuer.master_did.clone(),
            issuer_address: issuer.address(),
        },
    )
    .await
    .unwrap();
    let decline_payload = EepDeclinePayload {
        answers: request.record_id.clone(),
        eep_id: p1.eep_id,
        version: 1,
        holder_did: alice.master_did.clone(),
        code: Some(DeclineCode::VersionUnknown),
        reason: None,
    };
    issuer.host.set_now(now);
    let decline = crate::app::records::sign_decline(&issuer.host, &decline_payload).await.unwrap();
    alice.host.set_now(now);
    assert!(
        crate::app::receive::accept_delivery(&alice.host, Some(&request.record_id), &decline, now)
            .await
            .is_ok()
    );
    let ack: PendingAckRow = alice
        .host
        .stored_rows(HELD)
        .into_iter()
        .find_map(|(id, bytes)| {
            id.starts_with("pendingack:").then(|| serde_json::from_slice(&bytes).ok()).flatten()
        })
        .expect("pending acknowledgement");
    assert_eq!(ack.issuer_address, issuer.address());
}

#[tokio::test]
async fn a_repeated_lock_after_unlock_makes_the_next_round() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    let bob = person();
    trust_all(&[&issuer, &alice, &bob], now);
    let v1 = issue_to_alice(&issuer, &alice, now).await;
    let p1 =
        syneroym_roym_core::eep::parse_payload(&Envelope::from_json(&v1).unwrap().payload).unwrap();
    let input = TransferLockInput {
        agreement: "rec_lock_unlock".into(),
        commitment_id: "c1".into(),
        terms: terms(&v1, 20_000),
        to_did: bob.master_did.clone(),
        quote_expires_at_secs: now + DAY,
    };
    alice.host.set_now(now);
    let first =
        crate::app::transfer::lock::transfer_lock(&alice.host, input.clone()).await.unwrap();
    assert_eq!(first.round, 1);
    crate::app::transfer::lock::transfer_unlock(
        &alice.host,
        syneroym_roym_core::method::obligation::TransferUnlockInput {
            agreement: "rec_lock_unlock".into(),
            commitment_id: "c1".into(),
            why: "cancelled".into(),
        },
    )
    .await
    .unwrap();
    assert!(!crate::app::transfer::lock::holds(&alice.host, &p1.eep_id, 1).await.unwrap());
    let second = crate::app::transfer::lock::transfer_lock(&alice.host, input).await.unwrap();
    assert_eq!(second.round, 2);
    assert!(crate::app::transfer::lock::holds(&alice.host, &p1.eep_id, 1).await.unwrap());
}
