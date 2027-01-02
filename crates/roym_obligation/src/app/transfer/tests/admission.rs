//! Admission cases, outbox index safety and two drives at one time.

use syneroym_app_host::types::revocations::RevocationReadError;
use syneroym_roym_core::{
    eep::{
        self,
        transfer::{EepEndorsementPayload, EepReissueRequestPayload},
    },
    record::Envelope,
    testing::TestHost,
};

use super::*;
use crate::app::{
    drive, reissue,
    store::{self, AnswerRow, CounterRow, EEPS, OUTBOX, OutRow, PendingOutboxRow, VersionRow},
};

fn junk_count(host: &TestHost) -> u64 {
    host.stored_rows(store::COUNTERS)
        .into_iter()
        .filter(|(id, _)| id.starts_with("count:junk:"))
        .filter_map(|(_, bytes)| serde_json::from_slice::<CounterRow>(&bytes).ok())
        .map(|row| row.n)
        .sum()
}

#[tokio::test]
async fn admission_refusals_store_no_row_and_grow_the_junk_counter() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    let bob = person();
    let carol = person();
    trust_all(&[&issuer, &alice, &bob, &carol], now);
    let v1 = issue_to_alice(&issuer, &alice, now).await;
    let v1_env = Envelope::from_json(&v1).unwrap();
    let vp = eep::parse_payload(&v1_env.payload).unwrap();
    let t = terms(&v1, 20_000);
    let endorsement = lock_and_endorse(&alice, &bob, &v1, t, "rec_adm", "c1", now).await;
    let (_req, params) = take_and_request(&bob, &endorsement, &v1, "rec_adm", "c1", now).await;
    let req_payload: EepReissueRequestPayload = serde_json::from_value(
        Envelope::from_json(params["request"].as_str().unwrap()).unwrap().payload,
    )
    .unwrap();
    let end_payload: EepEndorsementPayload =
        serde_json::from_value(Envelope::from_json(&endorsement).unwrap().payload).unwrap();

    let mut cases = Vec::new();
    // The endorsement field is not an endorsement.
    let mut bad = params.clone();
    bad["endorsement"] = Value::String(v1.clone());
    cases.push(bad);

    // The request is signed by a stranger.
    carol.host.set_now(now);
    let carol_req =
        crate::app::records::sign_reissue_request(&carol.host, &req_payload).await.unwrap();
    let mut bad = params.clone();
    bad["request"] = Value::String(carol_req);
    cases.push(bad);

    // The endorsement lives longer than 30 days.
    alice.host.set_now(now);
    let mut long_end = end_payload.clone();
    long_end.valid_until_secs = now + 30 * DAY + 100;
    let long_env =
        crate::app::records::sign_endorsement(&alice.host, &long_end, vp.expires_at_secs)
            .await
            .unwrap();
    let long_id = Envelope::from_json(&long_env).unwrap().record_id().unwrap();
    let mut long_req = req_payload.clone();
    long_req.endorsement = long_id.clone();
    bob.host.set_now(now);
    let long_req_env =
        crate::app::records::sign_reissue_request(&bob.host, &long_req).await.unwrap();
    cases.push(serde_json::json!({
        "request": long_req_env,
        "version": v1,
        "endorsement": long_env,
        "refusals": [],
        "first_deposit": null,
    }));

    // The endorsement names a refusal that is not supplied.
    let mut with_refusal = end_payload.clone();
    with_refusal.after_refusals = vec!["rec_random_refusal".to_string()];
    let bad_ref_end =
        crate::app::records::sign_endorsement(&alice.host, &with_refusal, vp.expires_at_secs)
            .await
            .unwrap();
    let bad_ref_id = Envelope::from_json(&bad_ref_end).unwrap().record_id().unwrap();
    let mut bad_ref_req = req_payload.clone();
    bad_ref_req.endorsement = bad_ref_id;
    let bad_ref_req_env =
        crate::app::records::sign_reissue_request(&bob.host, &bad_ref_req).await.unwrap();
    cases.push(serde_json::json!({
        "request": bad_ref_req_env,
        "version": v1,
        "endorsement": bad_ref_end,
        "refusals": [],
        "first_deposit": null,
    }));

    for (index, bad) in cases.into_iter().enumerate() {
        let eeps_before = issuer.host.stored_rows(EEPS).len();
        let held_before = issuer.host.stored_rows(HELD).len();
        let junk_before = junk_count(&issuer.host);
        issuer.host.set_now(now);
        let resp = invoke_verified(&issuer.host, "obligation.reissue", bad).await;
        assert_eq!(error_code(&resp), "eep-invalid", "case {index}");
        assert_eq!(issuer.host.stored_rows(EEPS).len(), eeps_before, "case {index} EEPS");
        assert_eq!(issuer.host.stored_rows(HELD).len(), held_before, "case {index} HELD");
        assert_eq!(junk_count(&issuer.host), junk_before + 1, "case {index} junk");
    }

    // An unreadable anchor answers retry-later and stores nothing.
    issuer.host.set_anchor(&bob.master_did, Err(RevocationReadError::Unreadable("offline".into())));
    let eeps_before = issuer.host.stored_rows(EEPS).len();
    issuer.host.set_now(now);
    let resp = invoke_verified(&issuer.host, "obligation.reissue", params.clone()).await;
    assert_eq!(error_code(&resp), "retry-later");
    assert_eq!(issuer.host.stored_rows(EEPS).len(), eeps_before);
}

#[tokio::test]
async fn deleting_an_outbox_index_keeps_the_row_that_has_its_out_row() {
    let host = TestHost::default();
    let out = OutRow {
        target: "did:key:zTarget".into(),
        method: "obligation.reissue".into(),
        request: "{}".into(),
        retry_until_secs: 1,
        deposit_first: true,
    };
    let pending = PendingOutboxRow {
        collection: EEPS.into(),
        answer_row_id: "anssend:r:1:0:1".into(),
        created_at_secs: 1,
    };
    host.set_storage_row(EEPS, &store::out_key("k1"), &out);
    host.set_storage_row(OUTBOX, &store::pending_outbox_key("k1"), &pending);
    host.set_storage_row(OUTBOX, &store::pending_outbox_key("k2"), &pending);
    reissue::rows::delete_pending_keys(
        &host,
        &["pending:k1".to_string(), "pending:k2".to_string()],
    )
    .await;
    let kept: Option<PendingOutboxRow> =
        store::get_row(&host, OUTBOX, &store::pending_outbox_key("k1")).await.unwrap();
    assert!(kept.is_some(), "the winner's index stays while its out row exists");
    let gone: Option<PendingOutboxRow> =
        store::get_row(&host, OUTBOX, &store::pending_outbox_key("k2")).await.unwrap();
    assert!(gone.is_none(), "an index with no out row is removed");
}

#[tokio::test]
async fn two_drives_at_one_time_leave_one_answer_and_one_version() {
    let now = clock_now() + 100;
    let (issuer, _alice, _bob, v1) = prepare_reissue(now, Some(8_000)).await;
    issuer.host.set_now(now);
    let (first, second) =
        tokio::join!(drive::drive_at(&issuer.host, now), drive::drive_at(&issuer.host, now));
    assert!(first.is_ok(), "first drive: {first:?}");
    assert!(second.is_ok(), "second drive: {second:?}");
    let answers: Vec<AnswerRow> = issuer
        .host
        .stored_rows(EEPS)
        .into_iter()
        .filter_map(|(id, bytes)| {
            id.starts_with("answer:").then(|| serde_json::from_slice(&bytes).ok()).flatten()
        })
        .collect();
    assert_eq!(answers.len(), 1, "one answer row");
    assert_eq!(answers[0].outcome.as_ref().map(|o| o.kind.as_str()), Some("reissued"));
    let p1 = eep::parse_payload(&Envelope::from_json(&v1).unwrap().payload).unwrap();
    let versions: Vec<VersionRow> = issuer
        .host
        .stored_rows(EEPS)
        .into_iter()
        .filter_map(|(id, bytes)| {
            id.starts_with("ver:").then(|| serde_json::from_slice(&bytes).ok()).flatten()
        })
        .filter(|row: &VersionRow| row.eep_id == p1.eep_id)
        .collect();
    assert_eq!(versions.iter().filter(|row| row.version == 2).count(), 1, "one closing version");
}
