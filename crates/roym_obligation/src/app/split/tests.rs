use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use serde_json::{Value, json};
use syneroym_app_host::types::{
    invocation::CallerOrigin, revocations::AnchorRevocations, signing::Principal,
};
use syneroym_roym_core::{
    eep::{
        EepPayload, MIN_EEP_LIFE_SECS,
        requests::{DeclineCode, EepDeclinePayload, EepSplitRequestPayload, SplitPartRequest},
    },
    envelope::Request,
    method::{
        NoParams,
        obligation::{IssueInput, SplitRequestInput},
    },
    record::{Envelope, RECORD_EEP, RECORD_EEP_DECLINE, RECORD_EEP_SPLIT_REQUEST, RecordDraft},
    testing::TestHost,
};

use super::*;
use crate::app::{
    self, claim, drive, issue,
    store::{
        ClaimRow, EEPS, HELD, OUTBOX, OutRow, VersionRow, claim_key, held_key, req_key, version_key,
    },
    tests::{
        Person, claim_input_for, clock_now, error_code, held_ids, issue_to, person, stored_ids,
        stored_versions,
    },
};

fn row_json(host: &TestHost, collection: &str, id: &str) -> Option<String> {
    host.stored_rows(collection)
        .into_iter()
        .find(|(k, _)| k == id)
        .and_then(|(_, v)| String::from_utf8(v).ok())
}

fn set_good_anchor(host: &TestHost, master_did: &str, now: u64) {
    host.set_anchor(master_did, Ok(AnchorRevocations { entries: Vec::new(), signed_at_secs: now }));
}

fn setup_pair(now: u64) -> (Person, Person) {
    let alice = person();
    let bob = person();
    alice.use_service_id();
    bob.use_service_id();
    set_good_anchor(&alice.host, &alice.master_did, now);
    set_good_anchor(&alice.host, &bob.master_did, now);
    set_good_anchor(&bob.host, &alice.master_did, now);
    set_good_anchor(&bob.host, &bob.master_did, now);
    (alice, bob)
}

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

fn queued_delivers(host: &TestHost) -> Vec<OutRow> {
    host.stored_rows(EEPS)
        .into_iter()
        .filter_map(|(id, bytes)| {
            if !id.starts_with("out:") {
                return None;
            }
            let out = serde_json::from_slice::<OutRow>(&bytes).ok()?;
            (out.method == "obligation.deliver").then_some(out)
        })
        .collect()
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

    // Race injection: when Alice signs the closing version of the split,
    // an open claim row appears on (eep_id, 1, 1) before create_rows runs.
    let race_host = alice.host.clone();
    let race_eep = eep_id.clone();
    let injected = Arc::new(AtomicBool::new(false));
    let injected_flag = injected.clone();
    let cert_json = alice.cert_json.clone();
    let master_did = alice.master_did.clone();
    let service_did = alice.service_did.clone();
    let key = alice.service_key.clone();
    alice.host.set_record_signer(move |draft, principal, stamp| {
        let payload: Value = serde_json::from_str(&draft.payload).unwrap();
        let is_closing_v2 = payload.get("version").and_then(Value::as_u64) == Some(2);
        if draft.record_type == RECORD_EEP
            && is_closing_v2
            && !injected_flag.swap(true, Ordering::SeqCst)
        {
            let claim_row = ClaimRow {
                agreement: "rec_other_agr".to_string(),
                commitment_id: "c1".to_string(),
                quote_expires_at_secs: stamp + 1_000,
                created_at_secs: stamp,
            };
            race_host.set_storage_row(EEPS, &claim_key(&race_eep, 1, 1), &claim_row);
        }
        let (issuer, delegation) = match principal {
            Principal::Service => (service_did.clone(), None),
            Principal::Delegated(_) => (master_did.clone(), Some(cert_json.clone())),
        };
        let core = RecordDraft {
            version: draft.version,
            record_type: draft.record_type,
            subject: draft.subject,
            payload,
            expires_at_secs: draft.expires_at_secs,
            supersedes: draft.supersedes,
        };
        let (mut env, bytes) = Envelope::unsigned(core, issuer, delegation, stamp).unwrap();
        env.attach_signature(z32::encode(&key.sign(&bytes).to_bytes())).unwrap();
        Ok(env.to_json().unwrap())
    });

    let split_req = split_request_json(&bob, &v1_env, &[10_000, 10_000]);
    alice.host.set_caller_origin(CallerOrigin::Verified("did:key:zRelay".to_string()));
    let resp = app::invoke(
        &alice.host,
        Request {
            method: "obligation.split".into(),
            params: json!({ "request": split_req, "version": v1_env }),
        },
    )
    .await;
    assert!(resp.error.is_none(), "limit split failed: {resp:?}");
    assert!(row_json(&alice.host, EEPS, &version_key(&eep_id, 2)).is_none());
    let pending: Vec<String> = stored_ids(&alice.host, OUTBOX)
        .into_iter()
        .filter(|id| id.starts_with("pending:"))
        .collect();
    assert_eq!(pending.len(), 1, "only the coded decline's pending row remains");
    let decls: Vec<EepDeclinePayload> = queued_delivers(&alice.host)
        .into_iter()
        .filter_map(|o| o.request.contains("eep-claimed").then(|| parse_decline(&o)))
        .collect();
    assert_eq!(decls.len(), 1);
    assert_eq!(decls[0].code, Some(DeclineCode::EepClaimed));

    // Pre-existing claim on another EEP wins and forces split to decline
    // eep-claimed.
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
    let lost_resp = app::invoke(
        &alice.host,
        Request {
            method: "obligation.split".into(),
            params: json!({ "request": lost_req, "version": v_claimed }),
        },
    )
    .await;
    assert!(lost_resp.error.is_none());
    let lost_decls: Vec<EepDeclinePayload> = queued_delivers(&alice.host)
        .into_iter()
        .filter_map(|o| o.request.contains("eep-claimed").then(|| parse_decline(&o)))
        .collect();
    assert_eq!(lost_decls.len(), 2);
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
    let all_decls = queued_delivers(&alice.host);
    assert_eq!(all_decls.len(), 2);
    let part_decl = parse_decline(&all_decls[1]);
    assert_eq!(part_decl.code, Some(DeclineCode::SplitLimit));
    assert!(part_decl.reason.is_none());
}
