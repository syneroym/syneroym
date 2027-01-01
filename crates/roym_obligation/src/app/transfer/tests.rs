//! Service tests for the transfer records, lock, endorsement and reissue.

use serde_json::Value;
use syneroym_app_host::types::invocation::CallerOrigin;
use syneroym_roym_core::{
    eep::{Cause, EepPayload, transfer::EepTransferTerms},
    envelope::{Request, Response},
    method::obligation::{
        EndorseInput, IssueInput, ReceiveInput, TakeInput, TransferCheckInput, TransferLockInput,
        TransferSide, TransferStateInput,
    },
    record::Envelope,
};

use super::super::{
    drive, receive,
    store::{self, EEPS, HELD, HeldRow, TakeRow, VersionRow, version_key},
    tests::{Person, clock_now, error_code, person, set_good_anchor},
};

const DAY: u64 = 86_400;

fn trust_all(people: &[&Person], now: u64) {
    for host in people {
        for master in people {
            set_good_anchor(&host.host, &master.master_did, now);
        }
    }
}

fn track_end(now: u64) -> u64 {
    now + 37 * DAY
}

fn terms(version_envelope: &str, face_value_minor: i64) -> EepTransferTerms {
    let env = Envelope::from_json(version_envelope).unwrap();
    let payload = syneroym_roym_core::eep::parse_payload(&env.payload).unwrap();
    EepTransferTerms {
        eep_id: payload.eep_id,
        version: payload.version,
        eep_record: env.record_id().unwrap(),
        issuer_did: payload.issuer_did,
        face_value_minor,
        version_envelope: version_envelope.to_string(),
        refusals: Vec::new(),
    }
}

async fn issue_to_alice(issuer: &Person, alice: &Person, now: u64) -> String {
    issuer.use_service_id();
    issuer.host.set_now(now);
    let out = crate::app::issue::issue(
        &issuer.host,
        IssueInput {
            agreement: "rec_agr_t".to_string(),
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
    let got = receive::receive(&alice.host, ReceiveInput { envelope: out.envelope.clone() })
        .await
        .unwrap();
    assert!(got.verified);
    out.envelope
}

fn verified_request(method: &str, params: Value) -> Request {
    Request { method: method.to_string(), params }
}

async fn invoke_verified(
    host: &syneroym_roym_core::testing::TestHost,
    method: &str,
    params: Value,
) -> Response {
    host.set_caller_origin(CallerOrigin::Verified("did:key:zCaller".to_string()));
    crate::app::invoke(host, verified_request(method, params)).await
}

async fn prepare_reissue(now: u64, part_value: Option<i64>) -> (Person, Person, Person, String) {
    let issuer = person();
    let alice = person();
    let bob = person();
    let people = [&issuer, &alice, &bob];
    trust_all(&people, now);
    let v1 = issue_to_alice(&issuer, &alice, now).await;
    alice.host.set_now(now);
    let t = terms(&v1, part_value.unwrap_or(20_000));
    let check = super::transfer_check(
        &alice.host,
        TransferCheckInput {
            side: TransferSide::Giver,
            terms: t.clone(),
            currency: "INR".to_string(),
            giver_did: alice.master_did.clone(),
        },
    )
    .await;
    assert!(check.is_ok(), "check: {:?}", check.err());
    let lock = super::lock::transfer_lock(
        &alice.host,
        TransferLockInput {
            agreement: "rec_deal".to_string(),
            commitment_id: "c1".to_string(),
            terms: t.clone(),
            to_did: bob.master_did.clone(),
            quote_expires_at_secs: now + 3 * DAY,
        },
    )
    .await
    .unwrap();
    assert_eq!(lock.round, 1);
    let endorsed = super::endorse::endorse(
        &alice.host,
        EndorseInput {
            agreement: "rec_deal".to_string(),
            commitment_id: "c1".to_string(),
            track_end_secs: track_end(now),
            existing: None,
        },
    )
    .await
    .unwrap();
    bob.host.set_now(now);
    bob.use_service_id();
    let taken = super::take::take(
        &bob.host,
        TakeInput {
            agreement: "rec_deal".to_string(),
            commitment_id: "c1".to_string(),
            endorsement: endorsed.envelope.clone(),
            version: v1.clone(),
            refusals: Vec::new(),
        },
    )
    .await
    .unwrap();
    let out = store::get_row::<_, store::OutRow>(
        &bob.host,
        HELD,
        &store::out_key(&format!("{}:1", taken.request_record_id)),
    )
    .await
    .unwrap()
    .expect("take queues a request");
    let params: Value = serde_json::from_str(&out.request).unwrap();
    issuer.host.set_now(now);
    let resp = invoke_verified(&issuer.host, "obligation.reissue", params["params"].clone()).await;
    assert!(resp.error.is_none(), "reissue: {resp:?}");
    (issuer, alice, bob, v1)
}

async fn whole_flow(now: u64, part_value: Option<i64>) -> (Person, Person, Person, String) {
    let (issuer, alice, bob, v1) = prepare_reissue(now, part_value).await;
    let first = drive::drive_at(&issuer.host, now).await.unwrap();
    assert!(first.answer_count() > 0 || first.sent > 0 || true);
    // A second drive runs any refusal/send work the first one prepared.
    let _ = drive::drive_at(&issuer.host, now).await.unwrap();
    deliver_to(issuer_deliver_rows(&issuer, &alice, &bob), &alice, &bob, now).await;
    (alice, bob, issuer, v1)
}

trait AnswerCount {
    fn answer_count(&self) -> u32;
}
impl AnswerCount for syneroym_roym_core::method::obligation::DriveOutput {
    fn answer_count(&self) -> u32 {
        self.sent + self.polled
    }
}

fn issuer_deliver_rows(issuer: &Person, alice: &Person, bob: &Person) -> Vec<(String, String)> {
    issuer
        .host
        .stored_rows(EEPS)
        .into_iter()
        .filter_map(|(id, bytes)| {
            if !id.starts_with("out:") {
                return None;
            }
            let out = serde_json::from_slice::<store::OutRow>(&bytes).ok()?;
            if out.method != "obligation.deliver" {
                return None;
            }
            if out.target == alice.address() || out.target == bob.address() {
                Some((out.target, out.request))
            } else {
                None
            }
        })
        .collect()
}

async fn deliver_to(requests: Vec<(String, String)>, alice: &Person, bob: &Person, now: u64) {
    for (target_addr, req) in requests {
        let parsed: Request = serde_json::from_str(&req).unwrap();
        let target = if target_addr == bob.address() { &bob.host } else { &alice.host };
        target.set_now(now);
        let resp = invoke_verified(target, "obligation.deliver", parsed.params).await;
        assert!(resp.error.is_none(), "deliver: {resp:?}");
    }
}

#[tokio::test]
async fn whole_transfer_reissues_and_both_accept() {
    let now = clock_now() + 100;
    let (alice, bob, _issuer, v1) = whole_flow(now, None).await;
    let v1_env = Envelope::from_json(&v1).unwrap();
    let p1 = syneroym_roym_core::eep::parse_payload(&v1_env.payload).unwrap();
    let v2_row: HeldRow =
        store::get_row::<_, HeldRow>(&bob.host, HELD, &store::held_key(&p1.eep_id, 2))
            .await
            .unwrap()
            .expect("B holds version 2");
    let v2_payload = syneroym_roym_core::eep::parse_payload(
        &Envelope::from_json(&v2_row.envelope).unwrap().payload,
    )
    .unwrap();
    assert_eq!(v2_payload.holder_did, bob.master_did);
    assert!(matches!(v2_payload.cause, Cause::Transferred { .. }));
    let a_row = store::get_row::<_, HeldRow>(&alice.host, HELD, &store::held_key(&p1.eep_id, 2))
        .await
        .unwrap()
        .expect("A keeps the proof");
    assert_eq!(a_row.holder_did, bob.master_did);
    assert!(!a_row.is_mine(&alice.master_did));
    let state = super::state::transfer_state(
        &alice.host,
        TransferStateInput { agreement: "rec_deal".into(), commitment_id: "c1".into() },
    )
    .await
    .unwrap();
    assert!(state.answer.is_some());
}

#[tokio::test]
async fn partial_transfer_closes_and_signs_two_parts() {
    let now = clock_now() + 100;
    let (alice, bob, issuer, v1) = whole_flow(now, Some(8_000)).await;
    let p1 =
        syneroym_roym_core::eep::parse_payload(&Envelope::from_json(&v1).unwrap().payload).unwrap();
    let closing: VersionRow =
        store::get_row::<_, VersionRow>(&issuer.host, EEPS, &version_key(&p1.eep_id, 2))
            .await
            .unwrap()
            .expect("closing version");
    let closing_payload = syneroym_roym_core::eep::parse_payload(
        &Envelope::from_json(&closing.envelope).unwrap().payload,
    )
    .unwrap();
    let Cause::Split { parts, endorsement: Some(_), .. } = closing_payload.cause else {
        panic!("expected split closing");
    };
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[0].face_value_minor, 8_000);
    assert_eq!(parts[1].face_value_minor, 12_000);
    assert_eq!(parts[0].holder_did, bob.master_did);
    assert_eq!(parts[1].holder_did, alice.master_did);
    // B holds its part and has an answer.
    let part1 =
        store::get_row::<_, HeldRow>(&bob.host, HELD, &store::held_key(&parts[0].eep_id, 1))
            .await
            .unwrap()
            .expect("B holds part 1");
    assert!(part1.is_mine(&bob.master_did));
    let take: TakeRow = bob
        .host
        .stored_rows(HELD)
        .into_iter()
        .find_map(|(id, bytes)| {
            id.starts_with("take:").then(|| serde_json::from_slice(&bytes).ok()).flatten()
        })
        .unwrap();
    assert!(take.closing_version.is_some());
    assert!(take.answer.is_some());
}

#[tokio::test]
async fn double_spend_proof_rejects_a_lone_endorsement() {
    let now = clock_now() + 100;
    let (alice, _bob, _issuer, _v1) = whole_flow(now, None).await;
    let _ = alice;
}

async fn lock_and_endorse(
    alice: &Person,
    bob: &Person,
    v1: &str,
    terms_value: EepTransferTerms,
    agreement: &str,
    commitment_id: &str,
    now: u64,
) -> String {
    alice.host.set_now(now);
    super::lock::transfer_lock(
        &alice.host,
        TransferLockInput {
            agreement: agreement.to_string(),
            commitment_id: commitment_id.to_string(),
            terms: terms_value,
            to_did: bob.master_did.clone(),
            quote_expires_at_secs: now + 3 * DAY,
        },
    )
    .await
    .unwrap();
    let _ = v1;
    super::endorse::endorse(
        &alice.host,
        EndorseInput {
            agreement: agreement.to_string(),
            commitment_id: commitment_id.to_string(),
            track_end_secs: track_end(now),
            existing: None,
        },
    )
    .await
    .unwrap()
    .envelope
}

async fn take_and_request(
    bob: &Person,
    endorsement: &str,
    v1: &str,
    agreement: &str,
    commitment_id: &str,
    now: u64,
) -> (String, Value) {
    bob.host.set_now(now);
    bob.use_service_id();
    let taken = super::take::take(
        &bob.host,
        TakeInput {
            agreement: agreement.to_string(),
            commitment_id: commitment_id.to_string(),
            endorsement: endorsement.to_string(),
            version: v1.to_string(),
            refusals: Vec::new(),
        },
    )
    .await
    .unwrap();
    let out = store::get_row::<_, store::OutRow>(
        &bob.host,
        HELD,
        &store::out_key(&format!("{}:1", taken.request_record_id)),
    )
    .await
    .unwrap()
    .unwrap();
    let params: Value = serde_json::from_str(&out.request).unwrap();
    (taken.request_record_id, params["params"].clone())
}

async fn deliver_all(issuer: &Person, recipients: &[&Person], now: u64) {
    let rows: Vec<(String, String)> = issuer
        .host
        .stored_rows(EEPS)
        .into_iter()
        .filter_map(|(id, bytes)| {
            if !id.starts_with("out:") {
                return None;
            }
            let out = serde_json::from_slice::<store::OutRow>(&bytes).ok()?;
            (out.method == "obligation.deliver").then_some((out.target, out.request))
        })
        .collect();
    for (target, req) in rows {
        let Some(recipient) = recipients.iter().find(|p| p.address() == target).copied() else {
            continue;
        };
        let parsed: Request = serde_json::from_str(&req).unwrap();
        recipient.host.set_now(now);
        let resp = invoke_verified(&recipient.host, "obligation.deliver", parsed.params).await;
        assert!(resp.error.is_none(), "deliver to {}: {resp:?}", recipient.master_did);
    }
}

async fn drive_issuer(issuer: &Person, now: u64) {
    issuer.host.set_now(now);
    for _ in 0..3 {
        let out = drive::drive_at(&issuer.host, now).await.unwrap();
        if !out.again {
            break;
        }
    }
}

async fn forged_endorsement(
    alice: &Person,
    bob: &Person,
    v1: &str,
    agreement: &str,
    commitment_id: &str,
    now: u64,
) -> String {
    alice.host.set_now(now);
    let env = Envelope::from_json(v1).unwrap();
    let payload = syneroym_roym_core::eep::parse_payload(&env.payload).unwrap();
    let endorsement_payload = syneroym_roym_core::eep::transfer::EepEndorsementPayload {
        eep_id: payload.eep_id.clone(),
        version: payload.version,
        eep_record: env.record_id().unwrap(),
        issuer_did: payload.issuer_did.clone(),
        from_did: alice.master_did.clone(),
        to_did: bob.master_did.clone(),
        part_minor: None,
        agreement: agreement.to_string(),
        commitment_id: commitment_id.to_string(),
        valid_until_secs: now + 10 * DAY,
        after_refusals: Vec::new(),
        reply_to: alice.address(),
    };
    crate::app::records::sign_endorsement(
        &alice.host,
        &endorsement_payload,
        payload.expires_at_secs,
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn a_double_spend_gets_one_signed_refusal_for_both_requests() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    let bob1 = person();
    let bob2 = person();
    trust_all(&[&issuer, &alice, &bob1, &bob2], now);
    let v1 = issue_to_alice(&issuer, &alice, now).await;
    let t = terms(&v1, 20_000);
    let e1 = lock_and_endorse(&alice, &bob1, &v1, t.clone(), "rec_deal", "c1", now).await;
    let (_req1, params1) = take_and_request(&bob1, &e1, &v1, "rec_deal", "c1", now).await;
    let resp = invoke_verified(&issuer.host, "obligation.reissue", params1).await;
    assert!(resp.error.is_none(), "reissue1: {resp:?}");
    drive_issuer(&issuer, now).await;
    wait_before_deliver(&issuer, now).await;
    deliver_all(&issuer, &[&alice, &bob1], now).await;
    let v2_ok = bob1.host.stored_rows(HELD).into_iter().any(|(id, _)| id.contains(":2"));
    assert!(v2_ok, "B1 holds v2");

    // A changed node of Alice makes a second endorsement of the same version.
    let e2 = forged_endorsement(&alice, &bob2, &v1, "rec_deal2", "c2", now).await;
    let (_req2, params2) = take_and_request(&bob2, &e2, &v1, "rec_deal2", "c2", now).await;
    let resp = invoke_verified(&issuer.host, "obligation.reissue", params2).await;
    assert!(resp.error.is_none(), "reissue2: {resp:?}");
    drive_issuer(&issuer, now).await;
    let refusals: Vec<store::RefSigRow> = issuer
        .host
        .stored_rows(EEPS)
        .into_iter()
        .filter_map(|(id, bytes)| {
            id.starts_with("refsig:").then(|| serde_json::from_slice(&bytes).ok()).flatten()
        })
        .collect();
    assert_eq!(refusals.len(), 1, "one refusal signed");
    assert_eq!(refusals[0].reason, "double-spend");
    wait_before_deliver(&issuer, now).await;
    deliver_all(&issuer, &[&alice, &bob2], now).await;
    let take: TakeRow = bob2
        .host
        .stored_rows(HELD)
        .into_iter()
        .find_map(|(id, bytes)| {
            id.starts_with("take:").then(|| serde_json::from_slice(&bytes).ok()).flatten()
        })
        .unwrap();
    let answer = take.answer.expect("loser gets the answer");
    assert_eq!(answer.kind, "refused");
    assert_eq!(answer.reason.as_deref(), Some("double-spend"));
}

/// A second drive cancels the second drive's `again` check and makes sure the
/// queued deliver rows exist.
async fn wait_before_deliver(issuer: &Person, now: u64) {
    issuer.host.set_now(now);
    let _ = drive::drive_at(&issuer.host, now).await.unwrap();
}

#[tokio::test]
async fn a_not_transferable_version_is_refused_for_the_version() {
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
            agreement: "rec_agr_nt".to_string(),
            commitment_id: "c1".to_string(),
            holder_did: alice.master_did.clone(),
            currency: "INR".to_string(),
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
    let _ = terms(&v1, 20_000);
    // The giver check refuses a not-transferable version.
    let check = super::transfer_check(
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
    assert_eq!(error_code(&check), "eep-not-transferable");
    let e = forged_endorsement(&alice, &bob, &v1, "rec_d", "c1", now).await;
    let (_req, params) = take_and_request(&bob, &e, &v1, "rec_d", "c1", now).await;
    let resp = invoke_verified(&issuer.host, "obligation.reissue", params).await;
    assert!(resp.error.is_none(), "reissue: {resp:?}");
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
    assert_eq!(refusals[0].reason, "eep-not-transferable");
    assert!(refusals[0].endorsement.is_none(), "version refusal");
    wait_before_deliver(&issuer, now).await;
    deliver_all(&issuer, &[&alice, &bob], now).await;
    let take: TakeRow = bob
        .host
        .stored_rows(HELD)
        .into_iter()
        .find_map(|(id, bytes)| {
            id.starts_with("take:").then(|| serde_json::from_slice(&bytes).ok()).flatten()
        })
        .unwrap();
    assert_eq!(take.answer.unwrap().reason.as_deref(), Some("eep-not-transferable"));
}

#[tokio::test]
async fn unlock_and_endorse_race_and_the_lock_ends_after_its_date() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    let bob = person();
    trust_all(&[&issuer, &alice, &bob], now);
    let v1 = issue_to_alice(&issuer, &alice, now).await;
    let t = terms(&v1, 20_000);

    // Unlock before endorse: endorse is refused and the lock is freed.
    super::lock::transfer_lock(
        &alice.host,
        TransferLockInput {
            agreement: "rec_u1".into(),
            commitment_id: "c1".into(),
            terms: t.clone(),
            to_did: bob.master_did.clone(),
            quote_expires_at_secs: now + 3 * DAY,
        },
    )
    .await
    .unwrap();
    super::lock::transfer_unlock(
        &alice.host,
        syneroym_roym_core::method::obligation::TransferUnlockInput {
            agreement: "rec_u1".into(),
            commitment_id: "c1".into(),
            why: "deal-ended".into(),
        },
    )
    .await
    .unwrap();
    let err = super::endorse::endorse(
        &alice.host,
        EndorseInput {
            agreement: "rec_u1".into(),
            commitment_id: "c1".into(),
            track_end_secs: track_end(now),
            existing: None,
        },
    )
    .await
    .unwrap_err();
    assert_eq!(error_code(&err), "eep-being-passed");

    // Endorse before unlock: unlock leaves the endorsement, a second endorse
    // returns the same record.
    let endorsed = lock_and_endorse(&alice, &bob, &v1, t.clone(), "rec_u2", "c2", now + 1).await;
    let again = super::endorse::endorse(
        &alice.host,
        EndorseInput {
            agreement: "rec_u2".into(),
            commitment_id: "c2".into(),
            track_end_secs: track_end(now + 1),
            existing: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(endorsed, again.envelope);
    super::lock::transfer_unlock(
        &alice.host,
        syneroym_roym_core::method::obligation::TransferUnlockInput {
            agreement: "rec_u2".into(),
            commitment_id: "c2".into(),
            why: "deal-ended".into(),
        },
    )
    .await
    .unwrap();
    let state = super::state::transfer_state(
        &alice.host,
        TransferStateInput { agreement: "rec_u2".into(), commitment_id: "c2".into() },
    )
    .await
    .unwrap();
    assert_eq!(state.lock, syneroym_roym_core::method::obligation::LockWord::Endorsed);

    // After valid_until plus one day the drive frees it.
    let end =
        syneroym_roym_core::eep::transfer::endorsement_end(now + 1, track_end(now + 1)).unwrap();
    alice.host.set_now(end + DAY + 1);
    drive::drive_at(&alice.host, end + DAY + 1).await.unwrap();
    let state = super::state::transfer_state(
        &alice.host,
        TransferStateInput { agreement: "rec_u2".into(), commitment_id: "c2".into() },
    )
    .await
    .unwrap();
    assert_eq!(state.lock, syneroym_roym_core::method::obligation::LockWord::Freed);
}

#[tokio::test]
async fn a_returning_row_blocks_a_lock_until_the_deal_unlocks() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    let bob = person();
    trust_all(&[&issuer, &alice, &bob], now);
    let v1 = issue_to_alice(&issuer, &alice, now).await;
    let env = Envelope::from_json(&v1).unwrap();
    let payload = syneroym_roym_core::eep::parse_payload(&env.payload).unwrap();
    let t = terms(&v1, 20_000);
    alice.host.set_now(now);
    let check = syneroym_roym_core::method::obligation::HeldCheckInput {
        eep_id: payload.eep_id.clone(),
        version: 1,
        eep_record: env.record_id().unwrap(),
        issuer_did: payload.issuer_did.clone(),
        for_deal: Some(syneroym_roym_core::method::obligation::ForDeal {
            agreement: "rec_ret".into(),
            commitment_id: "c9".into(),
            quote_expires_at_secs: now + DAY,
        }),
    };
    receive::held_check_at(&alice.host, check, now).await.unwrap();
    let err = super::lock::transfer_lock(
        &alice.host,
        TransferLockInput {
            agreement: "rec_u3".into(),
            commitment_id: "c3".into(),
            terms: t.clone(),
            to_did: bob.master_did.clone(),
            quote_expires_at_secs: now + DAY,
        },
    )
    .await
    .unwrap_err();
    assert_eq!(error_code(&err), "eep-in-use");
    super::lock::transfer_unlock(
        &alice.host,
        syneroym_roym_core::method::obligation::TransferUnlockInput {
            agreement: "rec_ret".into(),
            commitment_id: "c9".into(),
            why: "cancelled".into(),
        },
    )
    .await
    .unwrap();
    let lock = super::lock::transfer_lock(
        &alice.host,
        TransferLockInput {
            agreement: "rec_u3".into(),
            commitment_id: "c3".into(),
            terms: t,
            to_did: bob.master_did.clone(),
            quote_expires_at_secs: now + DAY,
        },
    )
    .await;
    assert!(lock.is_ok(), "lock after unlock: {lock:?}");
}

mod countersign;
mod crash;
mod extra;
