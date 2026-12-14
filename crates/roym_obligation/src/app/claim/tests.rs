//! Claim rounds on live EEP versions.

use syneroym_roym_core::{
    clock,
    eep::{self, EepPayload, EepStatus},
    method::obligation::{ClaimReleaseInput, ReleaseWhy},
    record::Envelope,
};

use crate::app::{
    claim,
    store::{
        self, ClaimRow, ConfirmedRow, EEPS, FreeRow, FreeWhy, OPEN_CLAIMS, VersionRow, claim_key,
        confirmed_key, free_key, version_key,
    },
    tests::{
        CURRENCY, FACE, LIFE, Person, claim_input_for, error_code, holder_did, issue_to, person,
        stored_ids,
    },
};

fn seed_version_row(
    alice: &Person,
    eep_id: &str,
    version: u32,
    status: EepStatus,
    holder_did: &str,
    expires_at_secs: u64,
    envelope: &str,
) {
    alice.host.set_storage_row(
        EEPS,
        &version_key(eep_id, version),
        &VersionRow {
            envelope: envelope.to_string(),
            eep_id: eep_id.to_string(),
            version,
            holder_did: holder_did.to_string(),
            status: status.as_str().to_string(),
            expires_at_secs,
            issued_at_secs: clock::now_secs(),
            revocation: "unknown".to_string(),
            caught_up: false,
        },
    );
}

#[tokio::test]
async fn claim_refuses_in_order() {
    let alice = person();
    let bob = holder_did();
    let carol = holder_did();
    let now = clock::now_secs();
    let issued = issue_to(&alice, &bob).await;
    let base = claim_input_for("rec_agr_1", "c1", &issued.envelope, now + 1_000);

    // 1. eep-unknown when no version 1 exists.
    let mut unknown = base.clone();
    unknown.eep_id = "eep_missing".to_string();
    assert_eq!(error_code(&claim::claim(&alice.host, unknown).await.unwrap_err()), "eep-unknown");

    // 2. version-superseded before closed / holder / terms / expiry.
    let mut v2_payload: EepPayload =
        eep::parse_payload(&Envelope::from_json(&issued.envelope).unwrap().payload).unwrap();
    v2_payload.version = 2;
    v2_payload.status = EepStatus::Closed;
    let mut v2_json: serde_json::Value = serde_json::from_str(&issued.envelope).unwrap();
    v2_json["payload"] = serde_json::to_value(&v2_payload).unwrap();
    let v2_str = v2_json.to_string();
    seed_version_row(&alice, &base.eep_id, 2, EepStatus::Closed, &carol, now - 10, &v2_str);
    // Calling for version 1 sees ver:2 -> version-superseded, even if holder
    // mismatches.
    let mut superseded = base.clone();
    superseded.holder_did = carol.clone();
    assert_eq!(
        error_code(&claim::claim(&alice.host, superseded).await.unwrap_err()),
        "version-superseded"
    );

    // 3. eep-closed before not-holder / terms-mismatch / expired.
    let alice2 = person();
    let closed_issued = issue_to(&alice2, &bob).await;
    let mut closed_json: serde_json::Value = serde_json::from_str(&closed_issued.envelope).unwrap();
    closed_json["payload"]["status"] = serde_json::json!("closed");
    let closed_env_str = closed_json.to_string();
    let closed_env = Envelope::from_json(&closed_env_str).unwrap();
    let closed_payload = eep::parse_payload(&closed_env.payload).unwrap();
    seed_version_row(
        &alice2,
        &closed_payload.eep_id,
        1,
        EepStatus::Closed,
        &bob,
        now - 10,
        &closed_env_str,
    );
    let mut closed_in = claim_input_for("rec_agr_c", "c1", &closed_env_str, now + 1_000);
    closed_in.holder_did = carol.clone();
    assert_eq!(error_code(&claim::claim(&alice2.host, closed_in).await.unwrap_err()), "eep-closed");

    // 4. not-holder before terms-mismatch / expired.
    let alice3 = person();
    let issued3 = issue_to(&alice3, &bob).await;
    let base3 = claim_input_for("rec_agr_3", "c1", &issued3.envelope, now + 1_000);
    let mut wrong_holder = base3.clone();
    wrong_holder.holder_did = carol;
    wrong_holder.currency = "USD".to_string();
    assert_eq!(
        error_code(&claim::claim(&alice3.host, wrong_holder).await.unwrap_err()),
        "not-holder"
    );

    // 5. eep-terms-mismatch (record id, face value, currency) before expired.
    let future = now + LIFE + 10;
    let mut bad_rec = base3.clone();
    bad_rec.eep_record = "rec_other".to_string();
    assert_eq!(
        error_code(&claim::claim_at(&alice3.host, &bad_rec, future).await.unwrap_err()),
        "eep-terms-mismatch"
    );
    let mut bad_val = base3.clone();
    bad_val.face_value_minor = FACE + 1;
    assert_eq!(
        error_code(&claim::claim_at(&alice3.host, &bad_val, future).await.unwrap_err()),
        "eep-terms-mismatch"
    );
    let mut bad_cur = base3.clone();
    bad_cur.currency = if CURRENCY == "INR" { "USD".to_string() } else { "INR".to_string() };
    assert_eq!(
        error_code(&claim::claim_at(&alice3.host, &bad_cur, future).await.unwrap_err()),
        "eep-terms-mismatch"
    );

    // 6. eep-expired.
    assert_eq!(
        error_code(&claim::claim_at(&alice3.host, &base3, future).await.unwrap_err()),
        "eep-expired"
    );

    // 7. eep-claimed when another agreement already holds round 1.
    let alice4 = person();
    let issued4 = issue_to(&alice4, &bob).await;
    let first = claim_input_for("rec_agr_a", "c1", &issued4.envelope, now + 1_000);
    let second = claim_input_for("rec_agr_b", "c1", &issued4.envelope, now + 1_000);
    assert_eq!(claim::claim(&alice4.host, first).await.unwrap().round, 1);
    assert_eq!(error_code(&claim::claim(&alice4.host, second).await.unwrap_err()), "eep-claimed");
}

#[tokio::test]
async fn repeat_release_and_reclaim_rounds_behave_as_specified() {
    let alice = person();
    let bob = holder_did();
    let now = clock::now_secs();
    let issued = issue_to(&alice, &bob).await;
    let first = claim_input_for("rec_agr_1", "c1", &issued.envelope, now + 1_000);
    let second = claim_input_for("rec_agr_2", "c1", &issued.envelope, now + 1_000);

    assert_eq!(claim::claim(&alice.host, first.clone()).await.unwrap().round, 1);
    assert_eq!(stored_ids(&alice.host, OPEN_CLAIMS), vec![claim_key(&first.eep_id, 1, 1)]);
    // Repeat succeeds while held, even past the EEP's expiry.
    let past_expiry = now + LIFE + 10;
    assert_eq!(claim::claim_at(&alice.host, &first, past_expiry).await.unwrap().round, 1);

    // Release frees round 1; repeating past expiry now refuses with eep-expired.
    claim::claim_release(
        &alice.host,
        ClaimReleaseInput {
            agreement: "rec_agr_1".to_string(),
            commitment_id: "c1".to_string(),
            why: ReleaseWhy::DealEnded,
        },
    )
    .await
    .unwrap();
    assert!(stored_ids(&alice.host, OPEN_CLAIMS).is_empty());
    assert_eq!(
        error_code(&claim::claim_at(&alice.host, &first, past_expiry).await.unwrap_err()),
        "eep-expired"
    );

    // Before expiry: releasing again is idempotent, and reclaiming takes round 2.
    assert_eq!(claim::claim_at(&alice.host, &first, now).await.unwrap().round, 2);
    assert_eq!(stored_ids(&alice.host, OPEN_CLAIMS), vec![claim_key(&first.eep_id, 1, 2)]);

    // Release round 2, let agreement 2 take round 3, then agreement 1 gets
    // eep-claimed.
    claim::claim_release(
        &alice.host,
        ClaimReleaseInput {
            agreement: "rec_agr_1".to_string(),
            commitment_id: "c1".to_string(),
            why: ReleaseWhy::DealEnded,
        },
    )
    .await
    .unwrap();
    assert!(stored_ids(&alice.host, OPEN_CLAIMS).is_empty());
    assert_eq!(claim::claim(&alice.host, second).await.unwrap().round, 3);
    assert_eq!(stored_ids(&alice.host, OPEN_CLAIMS), vec![claim_key(&first.eep_id, 1, 3)]);
    assert_eq!(error_code(&claim::claim(&alice.host, first).await.unwrap_err()), "eep-claimed");
}

#[tokio::test]
async fn claim_confirm_confirms_or_takes_new_round_after_free() {
    let alice = person();
    let bob = holder_did();
    let now = clock::now_secs();
    let issued = issue_to(&alice, &bob).await;
    let first = claim_input_for("rec_agr_1", "c1", &issued.envelope, now + 1_000);
    let second = claim_input_for("rec_agr_2", "c1", &issued.envelope, now + 1_000);

    assert_eq!(claim::claim(&alice.host, first.clone()).await.unwrap().round, 1);
    assert_eq!(stored_ids(&alice.host, OPEN_CLAIMS), vec![claim_key(&first.eep_id, 1, 1)]);
    // Free round 1 (as drive's safety net would).
    alice.host.set_storage_row(
        EEPS,
        &free_key(&first.eep_id, 1, 1),
        &FreeRow { why: FreeWhy::Lapsed, at_secs: now + 10 },
    );
    // Confirming while free takes round 2 and marks it confirmed.
    let confirmed = claim::claim_confirm(&alice.host, first.clone()).await.unwrap();
    assert_eq!(confirmed.round, 2);
    assert!(!stored_ids(&alice.host, OPEN_CLAIMS).contains(&claim_key(&first.eep_id, 1, 2)));
    let conf_row: Option<ConfirmedRow> = alice
        .host
        .stored_rows(EEPS)
        .into_iter()
        .find(|(id, _)| id == &confirmed_key(&first.eep_id, 1, 2))
        .map(|(_, bytes)| serde_json::from_slice(&bytes).unwrap());
    assert!(conf_row.is_some());

    // Repeating claim-confirm on a confirmed round is idempotent.
    assert_eq!(claim::claim_confirm(&alice.host, first.clone()).await.unwrap().round, 2);

    // If another agreement took the version after round 2 was freed, confirm
    // refuses eep-claimed.
    claim::claim_release(
        &alice.host,
        ClaimReleaseInput {
            agreement: "rec_agr_1".to_string(),
            commitment_id: "c1".to_string(),
            why: ReleaseWhy::DealEnded,
        },
    )
    .await
    .unwrap();
    assert_eq!(claim::claim(&alice.host, second).await.unwrap().round, 3);
    assert_eq!(
        error_code(&claim::claim_confirm(&alice.host, first).await.unwrap_err()),
        "eep-claimed"
    );
}

#[tokio::test]
async fn claim_release_never_frees_another_key_or_after_next_version() {
    let alice = person();
    let bob = holder_did();
    let now = clock::now_secs();
    let issued = issue_to(&alice, &bob).await;
    let first = claim_input_for("rec_agr_1", "c1", &issued.envelope, now + 1_000);

    assert_eq!(claim::claim(&alice.host, first.clone()).await.unwrap().round, 1);
    claim::claim_release(
        &alice.host,
        ClaimReleaseInput {
            agreement: "rec_agr_1".to_string(),
            commitment_id: "c1".to_string(),
            why: ReleaseWhy::DealEnded,
        },
    )
    .await
    .unwrap();

    // Agreement 2 takes round 2. Releasing agreement 1 again must not touch round
    // 2.
    let second = claim_input_for("rec_agr_2", "c1", &issued.envelope, now + 1_000);
    assert_eq!(claim::claim(&alice.host, second.clone()).await.unwrap().round, 2);
    claim::claim_release(
        &alice.host,
        ClaimReleaseInput {
            agreement: "rec_agr_1".to_string(),
            commitment_id: "c1".to_string(),
            why: ReleaseWhy::DealEnded,
        },
    )
    .await
    .unwrap();
    let free2 = alice
        .host
        .stored_rows(EEPS)
        .into_iter()
        .find(|(id, _)| id == &free_key(&first.eep_id, 1, 2));
    assert!(free2.is_none(), "agreement 1 must not free agreement 2's round");

    // Once v+1 exists, release of agreement 2 does not create free: for round 2.
    seed_version_row(
        &alice,
        &first.eep_id,
        2,
        EepStatus::Closed,
        &bob,
        now + LIFE,
        &issued.envelope,
    );
    claim::claim_release(
        &alice.host,
        ClaimReleaseInput {
            agreement: "rec_agr_2".to_string(),
            commitment_id: "c1".to_string(),
            why: ReleaseWhy::CommitmentCancelled,
        },
    )
    .await
    .unwrap();
    let free2_after = alice
        .host
        .stored_rows(EEPS)
        .into_iter()
        .find(|(id, _)| id == &free_key(&first.eep_id, 1, 2));
    assert!(free2_after.is_none(), "release after v+1 is a no-op");
    let _ = alice
        .host
        .stored_rows(EEPS)
        .into_iter()
        .find(|(id, _)| id == &claim_key(&first.eep_id, 1, 2))
        .map(|(_, b)| serde_json::from_slice::<ClaimRow>(&b).unwrap())
        .expect("claim row stays");
}

#[tokio::test]
async fn repeat_restores_missing_open_claim_index() {
    let alice = person();
    let bob = holder_did();
    let now = clock::now_secs();
    let issued = issue_to(&alice, &bob).await;
    let first = claim_input_for("rec_agr_1", "c1", &issued.envelope, now + 1_000);
    let key = claim_key(&first.eep_id, 1, 1);

    assert_eq!(claim::claim(&alice.host, first.clone()).await.unwrap().round, 1);
    assert_eq!(stored_ids(&alice.host, OPEN_CLAIMS), vec![key.clone()]);

    store::delete_row(&alice.host, OPEN_CLAIMS, &key).await.unwrap();
    assert!(stored_ids(&alice.host, OPEN_CLAIMS).is_empty());

    assert_eq!(claim::claim(&alice.host, first.clone()).await.unwrap().round, 1);
    assert_eq!(stored_ids(&alice.host, OPEN_CLAIMS), vec![key]);

    assert_eq!(claim::claim_confirm(&alice.host, first.clone()).await.unwrap().round, 1);
    assert!(stored_ids(&alice.host, OPEN_CLAIMS).is_empty());

    assert_eq!(claim::claim(&alice.host, first).await.unwrap().round, 1);
    assert!(stored_ids(&alice.host, OPEN_CLAIMS).is_empty());
}
