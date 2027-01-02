//! A crash after any write of a reissue or a refusal is finished by the next
//! drive with one version and one answer.

use super::*;
use crate::app::store::{AnswerRow, EEPS};

async fn recover_and_check(
    issuer: &Person,
    alice: &Person,
    bob: &Person,
    now: u64,
    skip: usize,
    v1: &str,
) {
    for _ in 0..6 {
        let _ = drive::drive_at(&issuer.host, now).await.unwrap();
    }
    let eep_id = {
        let env = Envelope::from_json(v1).unwrap();
        syneroym_roym_core::eep::parse_payload(&env.payload).unwrap().eep_id
    };
    let versions: Vec<store::VersionRow> = issuer
        .host
        .stored_rows(EEPS)
        .into_iter()
        .filter_map(|(id, bytes)| {
            id.starts_with("ver:").then(|| serde_json::from_slice(&bytes).ok()).flatten()
        })
        .filter(|row: &store::VersionRow| row.eep_id == eep_id && row.version == 2)
        .collect();
    assert_eq!(versions.len(), 1, "exactly one version 2 (skip {skip})");
    let answers: Vec<AnswerRow> = issuer
        .host
        .stored_rows(EEPS)
        .into_iter()
        .filter_map(|(id, bytes)| {
            id.starts_with("answer:").then(|| serde_json::from_slice(&bytes).ok()).flatten()
        })
        .collect();
    assert_eq!(answers.len(), 1, "one answer for the endorsement");
    assert_eq!(answers[0].outcome.as_ref().map(|o| o.kind.as_str()), Some("reissued"));
    deliver_all(issuer, &[alice, bob], now).await;
    let take: TakeRow = bob
        .host
        .stored_rows(HELD)
        .into_iter()
        .find_map(|(id, bytes)| {
            id.starts_with("take:").then(|| serde_json::from_slice(&bytes).ok()).flatten()
        })
        .expect("B has a take row");
    assert!(take.answer.is_some(), "B received the answer after recovery");
}

async fn crash_at_each_write(part: Option<i64>) {
    let now = clock_now() + 100;
    let mut completed_at = None;
    for skip in 0..24 {
        let (issuer, alice, bob, v1) = prepare_reissue(now, part).await;
        issuer.host.set_now(now);
        issuer.host.crash_on_write_skip(EEPS, "*", skip);
        let run = drive::drive_at(&issuer.host, now).await;
        if run.is_ok() {
            completed_at = Some(skip);
            break;
        }
        assert!(issuer.host.was_crashed_write_hit(), "skip {skip} hit a write");
        issuer.host.restart();
        recover_and_check(&issuer, &alice, &bob, now, skip, &v1).await;
    }
    assert!(completed_at.is_some(), "the drive finishes without a crash");
}

#[tokio::test]
async fn a_whole_reissue_survives_a_stop_after_any_write() {
    crash_at_each_write(None).await;
}

#[tokio::test]
async fn a_partial_reissue_survives_a_stop_after_any_write() {
    crash_at_each_write(Some(8_000)).await;
}

#[tokio::test]
async fn a_version_refusal_survives_a_stop_after_any_write() {
    let now = clock_now() + 100;
    let mut completed_at = None;
    for skip in 0..16 {
        let (alice, _bob, issuer, v1) = whole_flow(now, None).await;
        let bob2 = person();
        trust_all(&[&issuer, &alice, &bob2], now);
        bob2.use_service_id();
        let e = forged_endorsement(&alice, &bob2, &v1, "rec_deal2", "c2", now).await;
        let (_req, params) = take_and_request(&bob2, &e, &v1, "rec_deal2", "c2", now).await;
        issuer.host.set_now(now);
        let resp = invoke_verified(&issuer.host, "obligation.reissue", params).await;
        assert!(resp.error.is_none(), "refused request: {resp:?}");
        issuer.host.set_now(now);
        issuer.host.crash_on_write_skip(EEPS, "*", skip);
        let run = drive::drive_at(&issuer.host, now).await;
        if run.is_ok() {
            completed_at = Some(skip);
            break;
        }
        issuer.host.restart();
        for _ in 0..4 {
            let _ = drive::drive_at(&issuer.host, now).await.unwrap();
        }
        let refs: Vec<store::RefSigRow> = issuer
            .host
            .stored_rows(EEPS)
            .into_iter()
            .filter_map(|(id, bytes)| {
                id.starts_with("refsig:").then(|| serde_json::from_slice(&bytes).ok()).flatten()
            })
            .collect();
        assert_eq!(refs.len(), 1, "one signed refusal after crash at {skip}");
    }
    assert!(completed_at.is_some(), "the drive finishes without a crash");
}

#[tokio::test]
async fn an_answer_refusal_survives_a_stop_after_any_write() {
    let now = clock_now() + 100;
    let mut completed_at = None;
    for skip in 0..20 {
        let issuer = person();
        let alice = person();
        let bob = person();
        trust_all(&[&issuer, &alice, &bob], now);
        let v1 = issue_to_alice(&issuer, &alice, now).await;
        let env = Envelope::from_json(&v1).unwrap();
        let vp = syneroym_roym_core::eep::parse_payload(&env.payload).unwrap();
        let t = terms(&v1, 20_000);
        let e = lock_and_endorse(&alice, &bob, &v1, t, "rec_ref", "c1", now).await;
        let (_req, params) = take_and_request(&bob, &e, &v1, "rec_ref", "c1", now).await;
        issuer.host.set_storage_row(
            EEPS,
            &store::claim_key(&vp.eep_id, 1, 1),
            &store::ClaimRow {
                agreement: "rec_return".into(),
                commitment_id: "c9".into(),
                quote_expires_at_secs: now + DAY,
                created_at_secs: now,
                purpose: store::ClaimPurpose::Return,
            },
        );
        issuer.host.set_now(now);
        let resp = invoke_verified(&issuer.host, "obligation.reissue", params).await;
        assert!(resp.error.is_none(), "refused request: {resp:?}");
        issuer.host.set_now(now);
        issuer.host.crash_on_write_skip(EEPS, "*", skip);
        let run = drive::drive_at(&issuer.host, now).await;
        if run.is_ok() {
            completed_at = Some(skip);
            break;
        }
        issuer.host.restart();
        for _ in 0..5 {
            let _ = drive::drive_at(&issuer.host, now).await.unwrap();
        }
        let refs: Vec<store::RefSigRow> = issuer
            .host
            .stored_rows(EEPS)
            .into_iter()
            .filter_map(|(id, bytes)| {
                id.starts_with("refsig:").then(|| serde_json::from_slice(&bytes).ok()).flatten()
            })
            .collect();
        assert_eq!(refs.len(), 1, "one signed answer refusal after crash at {skip}");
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
    assert!(completed_at.is_some(), "the drive finishes without a crash");
}
