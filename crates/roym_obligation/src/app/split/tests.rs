use serde_json::{Value, json};
use syneroym_app_host::types::invocation::CallerOrigin;
use syneroym_roym_core::{
    eep::{
        self, Cause, EepPayload, EepStatus, MIN_EEP_LIFE_SECS, Origin,
        requests::{DeclineCode, EepDeclinePayload, EepSplitRequestPayload, SplitPartRequest},
    },
    envelope::Request,
    method::{
        NoParams,
        obligation::{IssueInput, SplitRequestInput},
    },
    record::{Envelope, RECORD_EEP, RECORD_EEP_DECLINE, RECORD_EEP_SPLIT_REQUEST, RecordDraft},
};

use super::*;
use crate::app::{
    self, claim, drive, issue, limits,
    store::{
        COUNTERS, ClaimRow, CounterRow, EEPS, FreeRow, FreeWhy, HELD, OUTBOX, OutRow,
        PendingOutboxRow, PendingRowIndex, PendingSplitRow, SplitReqRow, VersionRow, claim_key,
        counter_key, free_key, held_key, out_key, pending_outbox_key, pending_split_key,
        pending_split_row_key, req_key, sent_key, version_key,
    },
    tests::{
        Person, claim_input_for, clock_now, error_code, held_ids, issue_to, person, person_cert_at,
        queued_delivers, row_json, set_good_anchor, setup_pair, stored_ids, stored_versions,
    },
};

async fn setup_held_eep(alice: &Person, bob: &Person, agreement: &str, face_value: i64) -> String {
    let issued = issue::issue(
        &alice.host,
        IssueInput {
            agreement: agreement.to_string(),
            commitment_id: "c1".to_string(),
            holder_did: bob.master_did.clone(),
            currency: "INR".to_string(),
            face_value_minor: face_value,
            expires_in_secs: MIN_EEP_LIFE_SECS,
            transferable: true,
            home_exchange: None,
            found_card: None,
        },
    )
    .await
    .unwrap();
    let rec = app::invoke(
        &bob.host,
        Request {
            method: "obligation.receive".into(),
            params: json!({ "envelope": issued.envelope }),
        },
    )
    .await;
    assert!(rec.error.is_none(), "receive failed: {rec:?}");
    issued.envelope
}

fn split_request_json(holder: &Person, version_env: &str, parts: &[i64]) -> String {
    let ver = Envelope::from_json(version_env).unwrap();
    let payload: EepPayload = serde_json::from_value(ver.payload.clone()).unwrap();
    let req_payload = EepSplitRequestPayload {
        eep_id: payload.eep_id.clone(),
        version: payload.version,
        eep_record: ver.record_id().unwrap(),
        issuer_did: payload.issuer_did,
        parts: parts
            .iter()
            .map(|&face_value_minor| SplitPartRequest { face_value_minor, holder_did: None })
            .collect(),
        endorsement: None,
        reply_to: holder.address(),
    };
    let draft = RecordDraft {
        version: 1,
        record_type: RECORD_EEP_SPLIT_REQUEST.to_string(),
        subject: payload.eep_id,
        payload: json!(req_payload),
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut env, bytes) = Envelope::unsigned(
        draft,
        holder.master_did.clone(),
        Some(holder.cert_json.clone()),
        clock_now(),
    )
    .unwrap();
    env.attach_signature(z32::encode(&holder.service_key.sign(&bytes).to_bytes())).unwrap();
    env.to_json().unwrap()
}

fn parse_decline(out: &OutRow) -> EepDeclinePayload {
    let req: Value = serde_json::from_str(&out.request).unwrap();
    let decl_str = req["params"]["records"][0].as_str().unwrap();
    let env = Envelope::from_json(decl_str).unwrap();
    serde_json::from_value(env.payload).unwrap()
}

#[tokio::test]
async fn split_one_write_repeat_non_holder_and_expired_behave_as_specified() {
    let now = clock_now();
    let (alice, bob) = setup_pair(now);
    let carol = person();
    set_good_anchor(&alice.host, &carol.master_did, now);
    let v1_env = setup_held_eep(&alice, &bob, "rec_split_1", 20_000).await;
    let eep_id_1 =
        Envelope::from_json(&v1_env).unwrap().payload["eep_id"].as_str().unwrap().to_string();

    // Holder signs and sends a split into two parts [8_000, 12_000].
    let split_out = request(
        &bob.host,
        SplitRequestInput { eep_id: eep_id_1.clone(), version: 1, parts: vec![8_000, 12_000] },
    )
    .await
    .unwrap();
    assert!(split_out.record_id.starts_with("rec_"));
    assert!(row_json(&bob.host, HELD, &holder_split_key(&split_out.record_id)).is_some());

    let out_raw = row_json(&bob.host, HELD, &out_key(&split_out.record_id)).unwrap();
    let out: OutRow = serde_json::from_str(&out_raw).unwrap();
    assert!(out.deposit_first);
    let req_params: Value = serde_json::from_str(&out.request).unwrap();

    alice.host.set_caller_origin(CallerOrigin::Verified("did:key:zRelay".to_string()));
    let resp = app::invoke(
        &alice.host,
        Request { method: "obligation.split".into(), params: req_params["params"].clone() },
    )
    .await;
    assert!(resp.error.is_none(), "split failed: {resp:?}");
    drive::drive(&alice.host, NoParams {}).await.unwrap();

    // Atomic state: closing v2 + 2 SplitPart v1s + confirmed split claim.
    let claim_row = row_json(&alice.host, EEPS, &claim_key(&eep_id_1, 1, 1)).unwrap();
    let claim: ClaimRow = serde_json::from_str(&claim_row).unwrap();
    assert_eq!(claim.commitment_id, "split");
    assert_eq!(claim.agreement, split_out.record_id);
    assert!(row_json(&alice.host, EEPS, &confirmed_key(&eep_id_1, 1, 1)).is_some());
    assert!(row_json(&alice.host, EEPS, &req_key(&split_out.record_id)).is_some());

    let versions = stored_versions(&alice.host);
    assert_eq!(versions.len(), 4);
    let v2 = versions.iter().find(|v| v.eep_id == eep_id_1 && v.version == 2).unwrap();
    assert_eq!(v2.status, "closed");

    // Repeat returns {} without signing anything new.
    let signs_before = alice.signs();
    let repeat_resp = app::invoke(
        &alice.host,
        Request { method: "obligation.split".into(), params: req_params["params"].clone() },
    )
    .await;
    assert!(repeat_resp.error.is_none());
    assert_eq!(alice.signs(), signs_before);

    // Non-holder receives error-only not-holder (zero rows).
    let non_holder_req = split_request_json(&carol, &v1_env, &[8_000, 12_000]);
    let bad_resp = app::invoke(
        &alice.host,
        Request {
            method: "obligation.split".into(),
            params: json!({ "request": non_holder_req, "version": v1_env }),
        },
    )
    .await;
    assert_eq!(error_code(&bad_resp), "not-holder");

    // Expired EEP produces a coded eep-expired decline.
    let v_exp = issue_to(&alice, &bob.master_did).await.envelope;
    let exp_env = Envelope::from_json(&v_exp).unwrap();
    let exp_id = exp_env.payload["eep_id"].as_str().unwrap().to_string();
    let mut stored_exp: VersionRow =
        serde_json::from_str(&row_json(&alice.host, EEPS, &version_key(&exp_id, 1)).unwrap())
            .unwrap();
    stored_exp.expires_at_secs = now - 1;
    alice.host.set_storage_row(EEPS, &version_key(&exp_id, 1), &stored_exp);

    let exp_req = split_request_json(&bob, &v_exp, &[8_000, 12_000]);
    let exp_resp = app::invoke(
        &alice.host,
        Request {
            method: "obligation.split".into(),
            params: json!({ "request": exp_req, "version": v_exp }),
        },
    )
    .await;
    assert!(exp_resp.error.is_none(), "expired split should decline cleanly: {exp_resp:?}");
    drive::drive(&alice.host, NoParams {}).await.unwrap();
    let decls: Vec<EepDeclinePayload> = queued_delivers(&alice.host)
        .into_iter()
        .filter_map(|o| {
            let r: Value = serde_json::from_str(&o.request).ok()?;
            let s = r["params"]["records"][0].as_str()?;
            let e = Envelope::from_json(s).ok()?;
            (e.record_type == RECORD_EEP_DECLINE).then(|| parse_decline(&o))
        })
        .collect();
    assert!(decls.iter().any(|d| d.code == Some(DeclineCode::EepExpired)));
}

#[tokio::test]
async fn split_race_with_claim_allows_only_one_winner_and_cleans_pending() {
    let now = clock_now();
    let (alice, bob) = setup_pair(now);
    let v1_env = setup_held_eep(&alice, &bob, "rec_split_race", 20_000).await;
    let eep_id =
        Envelope::from_json(&v1_env).unwrap().payload["eep_id"].as_str().unwrap().to_string();

    // Inject an open claim on round 1 before `create_rows` in `receive_split`,
    // matching `claim_key(eep_id, 1, 1)` when `pending_split` has already been
    // staged in `eeps`.
    alice.host.set_storage_row(
        EEPS,
        &pending_split_row_key("rec_split_crash"),
        &PendingSplitRow {
            request_record_id: "rec_split_crash".to_string(),
            round: 1,
            request_envelope: "invalid".to_string(),
            version_envelope: "invalid".to_string(),
            created_at_secs: now,
        },
    );
    alice.host.set_storage_row(
        OUTBOX,
        &pending_split_key("rec_split_crash"),
        &PendingRowIndex { row_id: pending_split_row_key("rec_split_crash") },
    );
    // An orphan `pendingsplit:` without `req:` must be ignored cleanly by drive
    // without crashing or signing.
    drive::drive(&alice.host, NoParams {}).await.unwrap();
    assert!(row_json(&alice.host, EEPS, &version_key(&eep_id, 2)).is_none());

    // Pre-existing claim on the EEP wins and forces split to decline
    // eep-claimed cleanly once drive signs the coded decline.
    let v_claimed = setup_held_eep(&alice, &bob, "rec_split_preclaim", 20_000).await;
    let claimed = claim::claim_at(
        &alice.host,
        &claim_input_for("rec_other_agr", "c1", &v_claimed, now + 1_000),
        now,
    )
    .await
    .unwrap();
    assert_eq!(claimed.round, 1);
    let lost_req = split_request_json(&bob, &v_claimed, &[10_000, 10_000]);
    alice.host.set_caller_origin(CallerOrigin::Verified("did:key:zRelay".to_string()));
    let lost_resp = app::invoke(
        &alice.host,
        Request {
            method: "obligation.split".into(),
            params: json!({ "request": lost_req, "version": v_claimed }),
        },
    )
    .await;
    assert!(lost_resp.error.is_none());
    drive::drive(&alice.host, NoParams {}).await.unwrap();
    let polls: Vec<String> =
        stored_ids(&alice.host, OUTBOX).into_iter().filter(|id| id.starts_with("poll:")).collect();
    assert_eq!(polls.len(), 1, "only the coded decline was queued for polling");
    assert!(!stored_ids(&alice.host, OUTBOX).iter().any(|id| id.starts_with("pendingdecline:")));
    let lost_decls: Vec<EepDeclinePayload> = queued_delivers(&alice.host)
        .into_iter()
        .filter_map(|o| o.request.contains("eep-claimed").then(|| parse_decline(&o)))
        .collect();
    assert_eq!(lost_decls.len(), 1);
    assert_eq!(lost_decls[0].code, Some(DeclineCode::EepClaimed));
}

#[tokio::test]
async fn split_of_16_parts_delivers_two_batches_and_holder_acknowledges_every_part() {
    let now = clock_now();
    let (alice, bob) = setup_pair(now);
    let v1_env = setup_held_eep(&alice, &bob, "rec_split_16", 16_000).await;
    let eep_id =
        Envelope::from_json(&v1_env).unwrap().payload["eep_id"].as_str().unwrap().to_string();

    let parts = vec![1_000; 16];
    let split_out =
        request(&bob.host, SplitRequestInput { eep_id: eep_id.clone(), version: 1, parts })
            .await
            .unwrap();
    let out_raw = row_json(&bob.host, HELD, &out_key(&split_out.record_id)).unwrap();
    let out: OutRow = serde_json::from_str(&out_raw).unwrap();
    let req_params: Value = serde_json::from_str(&out.request).unwrap();

    alice.host.set_caller_origin(CallerOrigin::Verified("did:key:zRelay".to_string()));
    let resp = app::invoke(
        &alice.host,
        Request { method: "obligation.split".into(), params: req_params["params"].clone() },
    )
    .await;
    assert!(resp.error.is_none(), "limit split failed: {resp:?}");
    drive::drive(&alice.host, NoParams {}).await.unwrap();

    let delivers = queued_delivers(&alice.host);
    assert_eq!(delivers.len(), 2, "closing v2 + 16 parts must span two deliver calls");
    let first: Value = serde_json::from_str(&delivers[0].request).unwrap();
    let second: Value = serde_json::from_str(&delivers[1].request).unwrap();
    assert_eq!(first["params"]["records"].as_array().unwrap().len(), 16);
    assert_eq!(second["params"]["records"].as_array().unwrap().len(), 1);

    // Bob's drive polls pending rows and deliver stores all 17 versions + 17 acks.
    bob.host.set_caller_origin(CallerOrigin::Verified("did:key:zRelay".to_string()));
    for call in [first, second] {
        let d_resp = app::invoke(
            &bob.host,
            Request { method: "obligation.deliver".into(), params: call["params"].clone() },
        )
        .await;
        assert!(d_resp.error.is_none(), "deliver failed: {d_resp:?}");
    }
    drive::drive(&bob.host, NoParams {}).await.unwrap();
    let held_versions: Vec<String> =
        held_ids(&bob.host).into_iter().filter(|id| id.starts_with("held:")).collect();
    assert_eq!(held_versions.len(), 18, "original v1 + closing v2 + 16 new parts");
    let acks: Vec<String> =
        held_ids(&bob.host).into_iter().filter(|id| id.starts_with("ack:")).collect();
    assert_eq!(acks.len(), 18, "every held record including all 16 split parts is acknowledged");
    assert!(held_ids(&bob.host).contains(&held_key(&eep_id, 2)));

    // Issuer drive drains pending outbox entries to queued calls.
    drive::drive(&alice.host, NoParams {}).await.unwrap();
    assert!(row_json(&alice.host, EEPS, &req_send_key(&split_out.record_id, 1)).is_some());
}

/// Alice's store holds a pending split whose version expired one second
/// before the drive, plus an unrelated unsent `out:` row.
/// Signs a live version that expires one second before the drive runs.
fn expired_version_env(alice: &Person, bob: &Person, now: u64) -> (String, String) {
    let eep_id = eep::eep_id(
        &alice.master_did,
        &Origin::Issued { agreement: "rec_split_late", commitment_id: "c1" },
    )
    .unwrap();
    let payload = EepPayload {
        eep_id: eep_id.clone(),
        version: 1,
        prior: None,
        status: EepStatus::Live,
        issuer_did: alice.master_did.clone(),
        holder_did: bob.master_did.clone(),
        issuer_address: alice.address(),
        currency: "INR".to_string(),
        face_value_minor: 20_000,
        expires_at_secs: now - 1,
        transferable: true,
        home_exchange: None,
        cause: Cause::Issued {
            agreement: "rec_split_late".to_string(),
            commitment_id: "c1".to_string(),
        },
    };
    let draft = RecordDraft {
        version: 1,
        record_type: RECORD_EEP.to_string(),
        subject: eep_id.clone(),
        payload: json!(payload),
        expires_at_secs: Some(payload.expires_at_secs),
        supersedes: None,
    };
    let (mut env, bytes) =
        Envelope::unsigned(draft, alice.master_did.clone(), Some(alice.cert_json.clone()), now - 5)
            .unwrap();
    env.attach_signature(z32::encode(&alice.service_key.sign(&bytes).to_bytes())).unwrap();
    (eep_id, env.to_json().unwrap())
}

fn stage_expired_split(now: u64) -> (Person, Person, String, String, &'static str) {
    let alice = person_cert_at(now - 3_600);
    let bob = person();
    alice.use_service_id();
    bob.use_service_id();
    set_good_anchor(&alice.host, &alice.master_did, now);
    set_good_anchor(&alice.host, &bob.master_did, now);

    let (eep_id, v_env) = expired_version_env(&alice, &bob, now);
    let req_env = split_request_json(&bob, &v_env, &[8_000, 12_000]);
    let req_id = Envelope::from_json(&req_env).unwrap().record_id().unwrap();
    let pending_row_key = pending_split_row_key(&req_id);
    alice.host.set_storage_row(
        EEPS,
        &pending_row_key,
        &PendingSplitRow {
            request_record_id: req_id.clone(),
            round: 1,
            request_envelope: req_env,
            version_envelope: v_env,
            created_at_secs: now,
        },
    );
    alice.host.set_storage_row(
        OUTBOX,
        &pending_split_key(&req_id),
        &PendingRowIndex { row_id: pending_row_key },
    );
    alice.host.set_storage_row(
        EEPS,
        &claim_key(&eep_id, 1, 1),
        &ClaimRow {
            agreement: req_id.clone(),
            commitment_id: "split".to_string(),
            quote_expires_at_secs: now,
            created_at_secs: now,
            purpose: crate::app::store::ClaimPurpose::Split,
        },
    );
    alice.host.set_storage_row(
        EEPS,
        &req_key(&req_id),
        &SplitReqRow {
            request_record_id: req_id.clone(),
            eep_id: eep_id.clone(),
            version: 1,
            parts_count: 2,
            created_at_secs: now,
        },
    );

    let other_key = "rec_other_send";
    alice.host.set_storage_row(
        EEPS,
        &out_key(other_key),
        &OutRow {
            target: bob.address(),
            method: "obligation.holdings".to_string(),
            request: "{}".to_string(),
            retry_until_secs: now + 86_400,
            deposit_first: false,
        },
    );
    alice.host.set_storage_row(
        OUTBOX,
        &pending_outbox_key(other_key),
        &PendingOutboxRow {
            collection: EEPS.to_string(),
            answer_row_id: "decline:rec_other_send".to_string(),
            created_at_secs: now,
        },
    );
    (alice, bob, req_id, eep_id, other_key)
}

#[tokio::test]
async fn split_admitted_before_expiry_declines_and_frees_its_claim_at_drive_time() {
    let now = clock_now();
    let (alice, _bob, req_id, eep_id, other_key) = stage_expired_split(now);

    drive::drive(&alice.host, NoParams {}).await.unwrap();

    let free: FreeRow =
        serde_json::from_str(&row_json(&alice.host, EEPS, &free_key(&eep_id, 1, 1)).unwrap())
            .unwrap();
    assert_eq!(free.why, FreeWhy::Lapsed);
    assert!(
        stored_ids(&alice.host, EEPS).contains(&sent_key(other_key)),
        "an unrelated row still sends in the same pass"
    );
    assert!(!stored_ids(&alice.host, OUTBOX).iter().any(|id| id.starts_with("pendingsplit:")));

    // The next pass signs and queues the coded eep-expired decline.
    drive::drive(&alice.host, NoParams {}).await.unwrap();
    let declined = queued_delivers(&alice.host)
        .into_iter()
        .map(|out| parse_decline(&out))
        .find(|decline| decline.answers == req_id)
        .expect("one decline for the expired split");
    assert_eq!(declined.code, Some(DeclineCode::EepExpired));
}

#[tokio::test]
async fn a_failing_pending_split_waits_for_the_next_normal_pass() {
    let now = clock_now();
    let alice = person();
    alice.use_service_id();
    let req_id = "rec_split_fail";
    alice.host.set_storage_row(
        EEPS,
        &pending_split_row_key(req_id),
        &PendingSplitRow {
            request_record_id: req_id.to_string(),
            round: 1,
            request_envelope: "invalid".to_string(),
            version_envelope: "invalid".to_string(),
            created_at_secs: now,
        },
    );
    alice.host.set_storage_row(
        OUTBOX,
        &pending_split_key(req_id),
        &PendingRowIndex { row_id: pending_split_row_key(req_id) },
    );
    alice.host.set_storage_row(
        EEPS,
        &req_key(req_id),
        &SplitReqRow {
            request_record_id: req_id.to_string(),
            eep_id: "eep_fail".to_string(),
            version: 1,
            parts_count: 2,
            created_at_secs: now,
        },
    );

    let out = drive::drive(&alice.host, NoParams {}).await.unwrap();
    assert!(!out.again, "a row that failed is not a reason to run again");
    assert!(stored_ids(&alice.host, OUTBOX).contains(&pending_split_key(req_id)));
}

#[tokio::test]
async fn an_expired_split_with_a_full_decline_cap_still_frees_its_claim() {
    let now = clock_now();
    let (alice, _bob, req_id, eep_id, other_key) = stage_expired_split(now);
    let bucket = now / limits::DAY_BUCKET_SECS;
    alice.host.set_storage_row(
        COUNTERS,
        &counter_key(&format!("day:decline:{eep_id}:1"), bucket),
        &CounterRow { n: limits::DECLINE_DAY_LIMIT },
    );

    let out = drive::drive(&alice.host, NoParams {}).await.unwrap();

    assert!(!out.again, "a full decline cap is not a reason to run again");
    let free: FreeRow =
        serde_json::from_str(&row_json(&alice.host, EEPS, &free_key(&eep_id, 1, 1)).unwrap())
            .unwrap();
    assert_eq!(free.why, FreeWhy::Lapsed);
    assert!(!stored_ids(&alice.host, OUTBOX).contains(&pending_split_key(&req_id)));
    assert!(stored_ids(&alice.host, EEPS).contains(&sent_key(other_key)));
}

#[tokio::test]
async fn split_decline_over_limit_names_the_limit() {
    let now = clock_now();
    let (alice, bob) = setup_pair(now);

    // Issue 60 live EEPs held by Bob, then split one into 6 parts (60 - 1 + 6 = 65
    // > 64).
    let mut target_env = String::new();
    for i in 0..60 {
        let issued = issue::issue(
            &alice.host,
            IssueInput {
                agreement: format!("rec_lim_{i}"),
                commitment_id: "c1".to_string(),
                holder_did: bob.master_did.clone(),
                currency: "INR".to_string(),
                face_value_minor: 6_000,
                expires_in_secs: MIN_EEP_LIFE_SECS,
                transferable: true,
                home_exchange: None,
                found_card: None,
            },
        )
        .await
        .unwrap();
        if i == 0 {
            target_env = issued.envelope;
        }
    }

    let req = split_request_json(&bob, &target_env, &[1_000; 6]);
    alice.host.set_caller_origin(CallerOrigin::Verified("did:key:zRelay".to_string()));
    let resp = app::invoke(
        &alice.host,
        Request {
            method: "obligation.split".into(),
            params: json!({ "request": req, "version": target_env }),
        },
    )
    .await;
    assert!(resp.error.is_none(), "limit split failed: {resp:?}");
    drive::drive(&alice.host, NoParams {}).await.unwrap();
    let decls = queued_delivers(&alice.host);
    assert_eq!(decls.len(), 1);
    let declined = parse_decline(&decls[0]);
    assert_eq!(declined.code, Some(DeclineCode::SplitLimit));
    assert!(declined.reason.is_none());

    // A part below one major unit (100 minor for INR) also declines with
    // split-limit.
    let small_env = setup_held_eep(&alice, &bob, "rec_small_part", 200).await;
    let small_req = split_request_json(&bob, &small_env, &[50, 150]);
    let small_resp = app::invoke(
        &alice.host,
        Request {
            method: "obligation.split".into(),
            params: json!({ "request": small_req, "version": small_env }),
        },
    )
    .await;
    assert!(small_resp.error.is_none());
    drive::drive(&alice.host, NoParams {}).await.unwrap();
    let all_decls = queued_delivers(&alice.host);
    assert_eq!(all_decls.len(), 2);
    let part_decl = parse_decline(&all_decls[1]);
    assert_eq!(part_decl.code, Some(DeclineCode::SplitLimit));
    assert!(part_decl.reason.is_none());
}
