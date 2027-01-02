//! Service tests for the review findings on admission, matching and repeats.

use syneroym_app_host::types::deposit_proofs::{CheckedDeposit, KeyStatus};
use syneroym_roym_core::{
    eep::{EepPayload, transfer::EepEndorsementPayload},
    method::{
        NoParams,
        obligation::{DeliverInput, SplitRequestInput},
    },
    record::Envelope,
};

use super::*;
use crate::app::{
    drive, split,
    store::{self, AnswerRow, EEPS, HELD, LockAnswerRow, RefSigRow, VersionRow},
    views,
};

async fn version_rows(issuer: &Person, eep_id: &str) -> Vec<VersionRow> {
    issuer
        .host
        .stored_rows(EEPS)
        .into_iter()
        .filter_map(|(id, bytes)| {
            id.starts_with("ver:").then(|| serde_json::from_slice(&bytes).ok()).flatten()
        })
        .filter(|row: &VersionRow| row.eep_id == eep_id)
        .collect()
}

#[tokio::test]
async fn a_closed_stored_version_and_a_split_closing_version_are_not_reissued() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    let bob = person();
    trust_all(&[&issuer, &alice, &bob], now);
    let v1 = issue_to_alice(&issuer, &alice, now).await;
    let env = Envelope::from_json(&v1).unwrap();
    let p1 = syneroym_roym_core::eep::parse_payload(&env.payload).unwrap();

    // I's stored copy says closed even though the sent text says live.
    let mut row: VersionRow = issuer
        .host
        .stored_rows(EEPS)
        .into_iter()
        .find_map(|(id, bytes)| {
            id.starts_with("ver:").then(|| serde_json::from_slice(&bytes).ok()).flatten()
        })
        .unwrap();
    row.status = "closed".to_string();
    issuer.host.set_storage_row(EEPS, &store::version_key(&p1.eep_id, 1), &row);
    let e = forged_endorsement(&alice, &bob, &v1, "rec_closed", "c1", now + 1).await;
    let (_req, params) = take_and_request(&bob, &e, &v1, "rec_closed", "c1", now + 1).await;
    issuer.host.set_now(now + 2);
    let resp = invoke_verified(&issuer.host, "obligation.reissue", params).await;
    assert_eq!(error_code(&resp), "eep-invalid");
    assert!(
        !issuer.host.stored_rows(EEPS).iter().any(|(id, _)| id.starts_with("answer:")),
        "no answer row after a refused closed version"
    );

    // A partial transfer's closing version (status closed) cannot be endorsed.
    let issuer2 = person();
    let alice2 = person();
    let bob2 = person();
    trust_all(&[&issuer2, &alice2, &bob2], now);
    let v = issue_to_alice(&issuer2, &alice2, now).await;
    let t2 = terms(&v, 8_000);
    let e_part = lock_and_endorse(&alice2, &bob2, &v, t2, "rec_deal", "c1", now).await;
    let (_req, params) = take_and_request(&bob2, &e_part, &v, "rec_deal", "c1", now).await;
    let resp = invoke_verified(&issuer2.host, "obligation.reissue", params).await;
    assert!(resp.error.is_none());
    drive_issuer(&issuer2, now).await;
    wait_before_deliver(&issuer2, now).await;
    deliver_all(&issuer2, &[&alice2, &bob2], now).await;
    let p =
        syneroym_roym_core::eep::parse_payload(&Envelope::from_json(&v).unwrap().payload).unwrap();
    let closing = version_rows(&issuer2, &p.eep_id)
        .await
        .into_iter()
        .find(|row| row.version == 2)
        .expect("closing version");
    let closing_payload = syneroym_roym_core::eep::parse_payload(
        &Envelope::from_json(&closing.envelope).unwrap().payload,
    )
    .unwrap();
    let end_payload = EepEndorsementPayload {
        eep_id: closing_payload.eep_id.clone(),
        version: closing_payload.version,
        eep_record: Envelope::from_json(&closing.envelope).unwrap().record_id().unwrap(),
        issuer_did: closing_payload.issuer_did.clone(),
        from_did: alice2.master_did.clone(),
        to_did: bob2.master_did.clone(),
        part_minor: None,
        agreement: "rec_closed2".into(),
        commitment_id: "c2".into(),
        valid_until_secs: now + 2 + 10 * DAY,
        after_refusals: Vec::new(),
        reply_to: alice2.address(),
    };
    alice2.host.set_now(now + 2);
    let e2 = crate::app::records::sign_endorsement(
        &alice2.host,
        &end_payload,
        closing_payload.expires_at_secs,
    )
    .await
    .unwrap();
    let end_env = Envelope::from_json(&e2).unwrap();
    let req_payload = syneroym_roym_core::eep::transfer::EepReissueRequestPayload {
        eep_id: closing_payload.eep_id.clone(),
        version: closing_payload.version,
        eep_record: end_payload.eep_record.clone(),
        endorsement: end_env.record_id().unwrap(),
        reply_to: bob2.address(),
    };
    bob2.host.set_now(now + 2);
    let req_env =
        crate::app::records::sign_reissue_request(&bob2.host, &req_payload).await.unwrap();
    let params2 = serde_json::json!({
        "request": req_env,
        "version": closing.envelope,
        "endorsement": e2,
        "refusals": [],
        "first_deposit": null,
    });
    issuer2.host.set_now(now + 3);
    let resp = invoke_verified(&issuer2.host, "obligation.reissue", params2).await;
    assert_eq!(error_code(&resp), "eep-invalid");
}

async fn checked_reissue_proof(
    _issuer: &Person,
    bob: &Person,
    endorsement: &str,
    version: &str,
    agreement: &str,
    commitment: &str,
    now: u64,
) -> (serde_json::Value, String) {
    let (req_id, mut params) =
        take_and_request(bob, endorsement, version, agreement, commitment, now).await;
    params["first_deposit"] = Value::String("proof".to_string());
    let out = store::get_row::<_, store::OutRow>(
        &bob.host,
        HELD,
        &store::out_key(&format!("{req_id}:1")),
    )
    .await
    .unwrap()
    .unwrap();
    (params, out.request)
}

#[tokio::test]
async fn a_proof_for_another_destination_or_before_the_endorsement_is_ignored() {
    let now = clock_now() + 100;
    for (destination, stored_at) in [
        ("did:key:roym-obligation-other".to_string(), now - 20 * DAY),
        (String::new(), now - 20 * DAY),
    ] {
        let issuer = person();
        let alice = person();
        let bob = person();
        trust_all(&[&issuer, &alice, &bob], now);
        let v1 = issue_to_alice(&issuer, &alice, now).await;
        let v1_expiry =
            syneroym_roym_core::eep::parse_payload(&Envelope::from_json(&v1).unwrap().payload)
                .unwrap()
                .expires_at_secs;
        let t = terms(&v1, 20_000);
        let endorsement = lock_and_endorse(&alice, &bob, &v1, t, "rec_proof", "c1", now).await;
        let (params, request) =
            checked_reissue_proof(&issuer, &bob, &endorsement, &v1, "rec_proof", "c1", now).await;
        let destination = if destination.is_empty() { issuer.address() } else { destination };
        let stored = if stored_at == now - 20 * DAY && destination == issuer.address() {
            now - 20 * DAY
        } else {
            stored_at
        };
        let checked = CheckedDeposit {
            destination,
            sender: bob.master_did.clone(),
            mailbox: "did:key:roym-mailbox-i".to_string(),
            stored_at_secs: stored,
            sent_at_secs: stored,
            request,
            sender_key_status: KeyStatus::Good,
            final_receipt: None,
        };
        issuer.host.set_deposit_proof_check(move |_, _| Ok(checked.clone()));
        issuer.host.set_now(now);
        let resp = invoke_verified(&issuer.host, "obligation.reissue", params.clone()).await;
        assert!(resp.error.is_none(), "reissue: {resp:?}");
        drive_issuer(&issuer, now).await;
        let eep_id =
            syneroym_roym_core::eep::parse_payload(&Envelope::from_json(&v1).unwrap().payload)
                .unwrap()
                .eep_id;
        let v2 = version_rows(&issuer, &eep_id)
            .await
            .into_iter()
            .find(|row| row.version == 2)
            .expect("v2");
        let v2_expiry = syneroym_roym_core::eep::parse_payload(
            &Envelope::from_json(&v2.envelope).unwrap().payload,
        )
        .unwrap()
        .expires_at_secs;
        assert_eq!(v2_expiry, v1_expiry, "bad proof left the expiry unchanged");
    }
}

#[tokio::test]
async fn a_version_for_another_holder_is_not_taken_by_a_take_or_a_lock() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    let bob = person();
    let carol = person();
    trust_all(&[&issuer, &alice, &bob, &carol], now);
    let v1 = issue_to_alice(&issuer, &alice, now).await;
    let v1_env = Envelope::from_json(&v1).unwrap();
    let p1 = syneroym_roym_core::eep::parse_payload(&v1_env.payload).unwrap();
    let t = terms(&v1, 20_000);
    alice.host.set_now(now);
    crate::app::transfer::lock::transfer_lock(
        &alice.host,
        TransferLockInput {
            agreement: "rec_wrong".into(),
            commitment_id: "c1".into(),
            terms: t.clone(),
            to_did: bob.master_did.clone(),
            quote_expires_at_secs: now + 3 * DAY,
        },
    )
    .await
    .unwrap();
    let endorsement = crate::app::transfer::endorse::endorse(
        &alice.host,
        syneroym_roym_core::method::obligation::EndorseInput {
            agreement: "rec_wrong".into(),
            commitment_id: "c1".into(),
            track_end_secs: track_end(now),
            existing: None,
        },
    )
    .await
    .unwrap()
    .envelope;
    let (req_id, _params) = take_and_request(&bob, &endorsement, &v1, "rec_wrong", "c1", now).await;
    let end_id = Envelope::from_json(&endorsement).unwrap().record_id().unwrap();

    issuer.host.set_now(now);
    let wrong = EepPayload {
        eep_id: p1.eep_id.clone(),
        version: 2,
        prior: Some(v1_env.record_id().unwrap()),
        status: p1.status,
        issuer_did: p1.issuer_did.clone(),
        holder_did: carol.master_did.clone(),
        issuer_address: p1.issuer_address.clone(),
        currency: p1.currency.clone(),
        face_value_minor: p1.face_value_minor,
        expires_at_secs: p1.expires_at_secs,
        transferable: p1.transferable,
        home_exchange: p1.home_exchange.clone(),
        cause: Cause::Transferred { endorsement: end_id },
    };
    let envelope = crate::app::records::sign_eep_payload(&issuer.host, &wrong).await.unwrap();

    for (target, answers) in [(&bob, Some(req_id.clone())), (&alice, None)] {
        target.host.set_now(now);
        let resp = invoke_verified(
            &target.host,
            "obligation.deliver",
            serde_json::to_value(DeliverInput { answers, records: vec![envelope.clone()] })
                .unwrap(),
        )
        .await;
        assert!(resp.error.is_some(), "the wrong-holder version is not taken");
    }
    let take: TakeRow = bob
        .host
        .stored_rows(HELD)
        .into_iter()
        .find_map(|(id, bytes)| {
            id.starts_with("take:").then(|| serde_json::from_slice(&bytes).ok()).flatten()
        })
        .unwrap();
    assert!(take.answer.is_none(), "B did not record the wrong answer");
    assert!(
        !bob.host.stored_rows(HELD).iter().any(|(id, _)| id == &store::held_key(&p1.eep_id, 2)),
        "B did not store the wrong-holder version"
    );
    let lock_answer = alice.host.stored_rows(HELD).into_iter().find_map(|(id, bytes)| {
        id.starts_with("lockanswer:").then(|| serde_json::from_slice(&bytes).ok()).flatten()
    });
    let answer: Option<LockAnswerRow> = lock_answer;
    assert!(answer.is_none(), "A did not record the wrong-holder answer");
}

#[tokio::test]
async fn a_missing_winner_answer_falls_back_to_eep_claimed_with_the_next_version() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    let bob = person();
    let bob2 = person();
    trust_all(&[&issuer, &alice, &bob, &bob2], now);
    let v1 = issue_to_alice(&issuer, &alice, now).await;
    let t = terms(&v1, 20_000);
    let e1 = lock_and_endorse(&alice, &bob, &v1, t.clone(), "rec_win", "c1", now).await;
    let winner_id = Envelope::from_json(&e1).unwrap().record_id().unwrap();
    let (_req1, params1) = take_and_request(&bob, &e1, &v1, "rec_win", "c1", now).await;
    let resp = invoke_verified(&issuer.host, "obligation.reissue", params1).await;
    assert!(resp.error.is_none());
    drive_issuer(&issuer, now).await;
    wait_before_deliver(&issuer, now).await;
    deliver_all(&issuer, &[&alice, &bob], now).await;

    issuer.host.remove_storage_row(EEPS, &store::answer_key(&winner_id));
    let e2 = forged_endorsement(&alice, &bob2, &v1, "rec_lose", "c2", now).await;
    let (_req2, params2) = take_and_request(&bob2, &e2, &v1, "rec_lose", "c2", now).await;
    let resp = invoke_verified(&issuer.host, "obligation.reissue", params2).await;
    assert!(resp.error.is_none(), "losing request: {resp:?}");
    drive_issuer(&issuer, now).await;
    let sigs: Vec<RefSigRow> = issuer
        .host
        .stored_rows(EEPS)
        .into_iter()
        .filter_map(|(id, bytes)| {
            id.starts_with("refsig:").then(|| serde_json::from_slice(&bytes).ok()).flatten()
        })
        .collect();
    assert_eq!(sigs.len(), 1);
    assert_eq!(sigs[0].reason, "eep-claimed");
    let env = Envelope::from_json(&sigs[0].envelope).unwrap();
    let refusal: syneroym_roym_core::eep::transfer::EepReissueRefusalPayload =
        serde_json::from_value(env.payload.clone()).unwrap();
    assert!(matches!(
        refusal.used_by,
        Some(syneroym_roym_core::eep::transfer::UsedBy::NextVersion { .. })
    ));
    assert!(
        syneroym_roym_core::eep::transfer::check_refusal(&refusal, &{
            let opts = syneroym_roym_core::record::VerifyOptions::new(now).allowing_expired();
            syneroym_roym_core::record::verify(&env, &opts).unwrap()
        })
        .is_ok()
    );
}

#[tokio::test]
async fn a_repeat_of_a_pending_answer_is_retry_later_and_queues_nothing() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    let bob = person();
    trust_all(&[&issuer, &alice, &bob], now);
    let v1 = issue_to_alice(&issuer, &alice, now).await;
    let t = terms(&v1, 20_000);
    let e = lock_and_endorse(&alice, &bob, &v1, t, "rec_pending", "c1", now).await;
    let (_req, params) = take_and_request(&bob, &e, &v1, "rec_pending", "c1", now).await;
    let first = invoke_verified(&issuer.host, "obligation.reissue", params.clone()).await;
    assert!(first.error.is_none());
    let second = invoke_verified(&issuer.host, "obligation.reissue", params).await;
    assert_eq!(error_code(&second), "retry-later");
    let answers: Vec<AnswerRow> = issuer
        .host
        .stored_rows(EEPS)
        .into_iter()
        .filter_map(|(id, bytes)| {
            id.starts_with("answer:").then(|| serde_json::from_slice(&bytes).ok()).flatten()
        })
        .collect();
    assert_eq!(answers.len(), 1);
}

#[tokio::test]
async fn a_repeated_partial_answer_sends_b_only_its_part_and_b_takes_only_that_part() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    let bob = person();
    trust_all(&[&issuer, &alice, &bob], now);
    let v1 = issue_to_alice(&issuer, &alice, now).await;
    let t = terms(&v1, 8_000);
    let e = lock_and_endorse(&alice, &bob, &v1, t, "rec_part", "c1", now).await;
    let (_req, params) = take_and_request(&bob, &e, &v1, "rec_part", "c1", now).await;
    let resp = invoke_verified(&issuer.host, "obligation.reissue", params.clone()).await;
    assert!(resp.error.is_none());
    drive_issuer(&issuer, now).await;
    wait_before_deliver(&issuer, now).await;
    deliver_all(&issuer, &[&alice, &bob], now).await;

    let before: std::collections::HashSet<String> =
        issuer.host.stored_rows(EEPS).into_iter().map(|(id, _)| id).collect();
    issuer.host.set_now(now + 3_600);
    let again = invoke_verified(&issuer.host, "obligation.reissue", params).await;
    assert!(again.error.is_none(), "repeat: {again:?}");
    let new_outs: Vec<store::OutRow> = issuer
        .host
        .stored_rows(EEPS)
        .into_iter()
        .filter_map(|(id, bytes)| {
            (id.starts_with("out:") && !before.contains(&id))
                .then(|| serde_json::from_slice(&bytes).ok())
                .flatten()
        })
        .collect();
    for out in &new_outs {
        let req: Value = serde_json::from_str(&out.request).unwrap();
        let records = req["params"]["records"].as_array().unwrap();
        if out.target == bob.address() {
            assert_eq!(records.len(), 2, "B gets the closing version and its part");
        } else if out.target == alice.address() {
            assert_eq!(records.len(), 3, "A gets the closing version and both parts");
        }
    }
    assert_eq!(new_outs.len(), 2, "one call for each address");

    // A closing version and the other part sent to B do not add A's part.
    let p1 =
        syneroym_roym_core::eep::parse_payload(&Envelope::from_json(&v1).unwrap().payload).unwrap();
    let rows = version_rows(&issuer, &p1.eep_id).await;
    let closing = rows.iter().find(|r| r.version == 2).unwrap();
    let closing_payload = syneroym_roym_core::eep::parse_payload(
        &Envelope::from_json(&closing.envelope).unwrap().payload,
    )
    .unwrap();
    let Cause::Split { parts, .. } = closing_payload.cause else { panic!() };
    let part2_env = store::get_row::<_, VersionRow>(
        &issuer.host,
        EEPS,
        &store::version_key(&parts[1].eep_id, 1),
    )
    .await
    .unwrap()
    .unwrap()
    .envelope;
    bob.host.set_now(now);
    let resp = invoke_verified(
        &bob.host,
        "obligation.deliver",
        serde_json::to_value(DeliverInput {
            answers: None,
            records: vec![closing.envelope.clone(), part2_env],
        })
        .unwrap(),
    )
    .await;
    assert!(resp.error.is_none(), "deliver: {resp:?}");
    assert!(
        !bob.host
            .stored_rows(HELD)
            .iter()
            .any(|(id, _)| id == &store::held_key(&parts[1].eep_id, 1)),
        "B takes no part that names A"
    );
}

#[tokio::test]
async fn every_endorsement_refusal_counts_against_the_daily_limit() {
    let real_now = clock_now() + 200;
    let issuer = person();
    let alice = crate::app::tests::person_cert_at(real_now - 3_000);
    let bob = person();
    trust_all(&[&issuer, &alice, &bob], real_now);
    let v1 = issue_to_alice(&issuer, &alice, real_now).await;
    let env = Envelope::from_json(&v1).unwrap();
    let vp = syneroym_roym_core::eep::parse_payload(&env.payload).unwrap();
    let end_payload = EepEndorsementPayload {
        eep_id: vp.eep_id.clone(),
        version: vp.version,
        eep_record: env.record_id().unwrap(),
        issuer_did: vp.issuer_did.clone(),
        from_did: alice.master_did.clone(),
        to_did: bob.master_did.clone(),
        part_minor: None,
        agreement: "rec_limit_ref".into(),
        commitment_id: "c1".into(),
        valid_until_secs: real_now - 300,
        after_refusals: Vec::new(),
        reply_to: alice.address(),
    };
    alice.host.set_now(real_now - 1_000);
    let short =
        crate::app::records::sign_endorsement(&alice.host, &end_payload, vp.expires_at_secs)
            .await
            .unwrap();
    let (_req, params) = take_and_request(&bob, &short, &v1, "rec_limit_ref", "c1", real_now).await;
    for _ in 0..5 {
        crate::app::limits::take_refusal_day(&issuer.host, &vp.eep_id, vp.version, clock_now())
            .await
            .unwrap();
    }
    issuer.host.set_now(clock_now());
    let resp = invoke_verified(&issuer.host, "obligation.reissue", params).await;
    assert_eq!(error_code(&resp), "retry-later");
}

#[tokio::test]
async fn giver_check_and_lock_share_the_part_and_currency_checks_and_receiver_rejects_self() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    let bob = person();
    trust_all(&[&issuer, &alice, &bob], now);
    let v1 = issue_to_alice(&issuer, &alice, now).await;
    let mut t = terms(&v1, 20_000);

    // Wrong currency on the giver side.
    let resp = crate::app::transfer::transfer_check(
        &alice.host,
        TransferCheckInput {
            side: TransferSide::Giver,
            terms: t.clone(),
            currency: "USD".into(),
            giver_did: alice.master_did.clone(),
        },
    )
    .await
    .unwrap_err();
    assert_eq!(error_code(&resp), "eep-terms-mismatch");

    // A part under one major unit on both check and lock.
    t.face_value_minor = 50;
    let resp = crate::app::transfer::transfer_check(
        &alice.host,
        TransferCheckInput {
            side: TransferSide::Giver,
            terms: t.clone(),
            currency: "INR".into(),
            giver_did: alice.master_did.clone(),
        },
    )
    .await
    .unwrap_err();
    assert_eq!(error_code(&resp), "eep-invalid");
    let resp = crate::app::transfer::lock::transfer_lock(
        &alice.host,
        TransferLockInput {
            agreement: "rec_small".into(),
            commitment_id: "c1".into(),
            terms: t,
            to_did: bob.master_did.clone(),
            quote_expires_at_secs: now + DAY,
        },
    )
    .await
    .unwrap_err();
    assert_eq!(error_code(&resp), "eep-invalid");

    // The receiver cannot be the giver or the issuer.
    let t = terms(&v1, 20_000);
    for (host, giver) in [(&alice, alice.master_did.clone()), (&issuer, alice.master_did.clone())] {
        let resp = crate::app::transfer::transfer_check(
            &host.host,
            TransferCheckInput {
                side: TransferSide::Receiver,
                terms: t.clone(),
                currency: "INR".into(),
                giver_did: giver,
            },
        )
        .await
        .unwrap_err();
        assert_eq!(error_code(&resp), "eep-transfer-party");
    }
}

#[tokio::test]
async fn a_split_with_no_answer_stops_blocking_after_seven_days() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    let bob = person();
    trust_all(&[&issuer, &alice, &bob], now);
    let v1 = issue_to_alice(&issuer, &alice, now).await;
    alice.host.set_now(now);
    split::request(
        &alice.host,
        SplitRequestInput {
            eep_id: terms(&v1, 20_000).eep_id,
            version: 1,
            parts: vec![10_000, 10_000],
        },
    )
    .await
    .unwrap();
    let t = terms(&v1, 20_000);
    assert!(
        crate::app::transfer::in_use(&alice.host, &t.eep_id, 1, now + 7 * DAY - 1).await.unwrap(),
        "the open split still blocks inside seven days"
    );
    assert!(
        !crate::app::transfer::in_use(&alice.host, &t.eep_id, 1, now + 7 * DAY).await.unwrap(),
        "the open split stops blocking at seven days"
    );
}

#[tokio::test]
async fn the_wallet_shows_a_pending_reissue_as_passing_and_a_split_gets_retry_later() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    let bob = person();
    trust_all(&[&issuer, &alice, &bob], now);
    let v1 = issue_to_alice(&issuer, &alice, now).await;
    let p1 =
        syneroym_roym_core::eep::parse_payload(&Envelope::from_json(&v1).unwrap().payload).unwrap();
    // Forge the endorsement so Alice's own lock does not block her split.
    let endorsement = forged_endorsement(&alice, &bob, &v1, "rec_pass", "c1", now).await;
    let (_req, params) = take_and_request(&bob, &endorsement, &v1, "rec_pass", "c1", now).await;
    let resp = invoke_verified(&issuer.host, "obligation.reissue", params).await;
    assert!(resp.error.is_none());

    let list = views::list(&issuer.host, NoParams {}).await.unwrap();
    assert_eq!(list.issued[0].state, "passing");
    let got = views::get(
        &issuer.host,
        syneroym_roym_core::method::obligation::EepGetInput {
            eep_id: p1.eep_id.clone(),
            version: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(got.state, "passing");

    // A split request while the reissue claim round is pending gets retry-later.
    alice.host.set_now(now);
    split::request(
        &alice.host,
        SplitRequestInput { eep_id: p1.eep_id.clone(), version: 1, parts: vec![10_000, 10_000] },
    )
    .await
    .unwrap();
    let split_out = alice
        .host
        .stored_rows(HELD)
        .into_iter()
        .filter_map(|(id, bytes)| {
            id.starts_with("out:")
                .then(|| serde_json::from_slice::<store::OutRow>(&bytes).ok())
                .flatten()
        })
        .find(|out| out.method == "obligation.split")
        .expect("split call");
    let req: Value = serde_json::from_str(&split_out.request).unwrap();
    issuer.host.set_now(now);
    let resp = invoke_verified(&issuer.host, "obligation.split", req["params"].clone()).await;
    assert_eq!(error_code(&resp), "retry-later");
}

#[tokio::test]
async fn a_bad_reissue_row_does_not_stop_a_good_one() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    let bob = person();
    let bob2 = person();
    trust_all(&[&issuer, &alice, &bob, &bob2], now);
    let v1 = issue_to_alice(&issuer, &alice, now).await;
    let t = terms(&v1, 20_000);
    let good_e = lock_and_endorse(&alice, &bob, &v1, t, "rec_good", "c1", now).await;
    let (_req, good_params) = take_and_request(&bob, &good_e, &v1, "rec_good", "c1", now).await;
    // Add a pending row whose endorsement cannot be parsed.
    issuer.host.set_storage_row(
        EEPS,
        "pendreissue:rec_bad",
        &store::PendingReissueRow {
            kind: "pendreissue".into(),
            request_record_id: "rec_bad".into(),
            request_envelope: "junk".into(),
            version_envelope: "junk".into(),
            endorsement_envelope: "junk".into(),
            endorsement_id: "rec_bad".into(),
            eep_id: "eep_bad".into(),
            version: 1,
            eep_record: "rec_bad".into(),
            round: 1,
            part_minor: None,
            reply_to_request: alice.address(),
            reply_to_endorsement: alice.address(),
            arrived_at_secs: now,
            created_at_secs: now,
        },
    );
    let resp = invoke_verified(&issuer.host, "obligation.reissue", good_params).await;
    assert!(resp.error.is_none());
    let out = drive::drive_at(&issuer.host, now).await.unwrap();
    assert!(out.transfer_errors >= 1, "the bad row counted an error");
    let answers = issuer
        .host
        .stored_rows(EEPS)
        .into_iter()
        .filter(|(id, _)| id.starts_with("answer:"))
        .count();
    assert_eq!(answers, 1, "the good request was answered");
}
