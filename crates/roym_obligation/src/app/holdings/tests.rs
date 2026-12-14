use serde_json::{Value, json};
use syneroym_app_host::types::{invocation::CallerOrigin, revocations::AnchorRevocations};
use syneroym_roym_core::{
    eep::{Cause, EepPayload, EepStatus, MIN_EEP_LIFE_SECS, Origin, eep_id},
    envelope::Request,
    method::{
        NoParams,
        obligation::{HoldingsRequestInput, IssueInput},
    },
    record::{Envelope, RECORD_EEP_HOLDINGS_REQUEST, RecordDraft},
    testing::TestHost,
};

use super::*;
use crate::app::{
    self, drive, issue, records,
    store::{EEPS, HELD, OutRow, VersionRow, held_key, holdings_req_key, out_key, version_key},
    tests::{Person, clock_now, error_code, held_ids, issue_to, person, stored_ids},
};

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

fn holdings_request_json(holder: &Person, issuer_did: &str, reply_to: &str) -> String {
    let payload = EepHoldingsRequestPayload {
        issuer_did: issuer_did.to_string(),
        reply_to: reply_to.to_string(),
    };
    let draft = RecordDraft {
        version: 1,
        record_type: RECORD_EEP_HOLDINGS_REQUEST.to_string(),
        subject: issuer_did.to_string(),
        payload: json!(payload),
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

fn row_json(host: &TestHost, collection: &str, id: &str) -> Option<String> {
    host.stored_rows(collection)
        .into_iter()
        .find(|(k, _)| k == id)
        .and_then(|(_, v)| String::from_utf8(v).ok())
}

async fn seed_live_closed_expired(alice: &Person, holder: &str, now: u64) -> String {
    let mut eep0_id = String::new();
    for i in 0..19 {
        let out = issue::issue(
            &alice.host,
            IssueInput {
                agreement: format!("rec_hold_{i}"),
                commitment_id: "c1".to_string(),
                holder_did: holder.to_string(),
                currency: "INR".to_string(),
                face_value_minor: 5_000,
                expires_in_secs: MIN_EEP_LIFE_SECS,
                transferable: true,
                found_card: None,
            },
        )
        .await
        .unwrap();
        let env = Envelope::from_json(&out.envelope).unwrap();
        let id = env.payload["eep_id"].as_str().unwrap().to_string();
        if i == 0 {
            eep0_id = id.clone();
            let v1_payload: EepPayload = serde_json::from_value(env.payload.clone()).unwrap();
            let v2_env = records::sign_next_version(
                &alice.host,
                &v1_payload,
                &env.record_id().unwrap(),
                EepStatus::Live,
                Cause::Reinstated {
                    agreement: "rec_hold_0".to_string(),
                    commitment_id: "c2".to_string(),
                },
                v1_payload.expires_at_secs,
            )
            .await
            .unwrap();
            let verified2 = records::verify_eep(&alice.host, &v2_env, now).await.unwrap().0;
            let row2 = issue::build_row(&v2_env, &verified2).unwrap();
            alice.host.set_storage_row(EEPS, &version_key(&id, 2), &row2);
        } else if i == 17 {
            let mut row: VersionRow =
                serde_json::from_str(&row_json(&alice.host, EEPS, &version_key(&id, 1)).unwrap())
                    .unwrap();
            row.status = "closed".to_string();
            alice.host.set_storage_row(EEPS, &version_key(&id, 1), &row);
        } else if i == 18 {
            let mut row: VersionRow =
                serde_json::from_str(&row_json(&alice.host, EEPS, &version_key(&id, 1)).unwrap())
                    .unwrap();
            row.expires_at_secs = now - 1;
            alice.host.set_storage_row(EEPS, &version_key(&id, 1), &row);
        }
    }
    eep0_id
}

#[tokio::test]
async fn holdings_returns_only_latest_live_versions_in_batches_and_enforces_hourly_and_holder_rules()
 {
    let now = clock_now();
    let (alice, bob) = setup_pair(now);
    let carol = person();
    set_good_anchor(&alice.host, &carol.master_did, now);

    // Carol holds nothing from Alice -> error only eep-unknown, zero rows.
    let carol_req = holdings_request_json(&carol, &alice.master_did, &carol.address());
    let carol_id = Envelope::from_json(&carol_req).unwrap().record_id().unwrap();
    alice.host.set_caller_origin(CallerOrigin::Verified("did:key:zRelay".to_string()));
    let resp = app::invoke(
        &alice.host,
        Request { method: "obligation.holdings".into(), params: json!({ "request": carol_req }) },
    )
    .await;
    assert_eq!(error_code(&resp), "eep-unknown");
    assert!(row_json(&alice.host, EEPS, &holdings_req_key(&carol_id)).is_none());

    // Issue 17 live v1 EEPs to Bob, supersede #0 to v2, plus one closed and one
    // expired.
    let eep0_id = seed_live_closed_expired(&alice, &bob.master_did, now).await;

    // Bob requests his holdings and receives 17 live latest versions across 2
    // batches.
    let hold_out = request(
        &bob.host,
        HoldingsRequestInput {
            issuer_did: alice.master_did.clone(),
            issuer_address: alice.address(),
        },
    )
    .await
    .unwrap();
    let bob_out: OutRow =
        serde_json::from_str(&row_json(&bob.host, HELD, &out_key(&hold_out.record_id)).unwrap())
            .unwrap();
    let req_params: Value = serde_json::from_str(&bob_out.request).unwrap();
    let resp = app::invoke(
        &alice.host,
        Request { method: "obligation.holdings".into(), params: req_params["params"].clone() },
    )
    .await;
    assert!(resp.error.is_none(), "holdings failed: {resp:?}");

    let delivers = queued_delivers(&alice.host);
    assert_eq!(delivers.len(), 2, "17 latest live versions span 16 + 1 batches");
    let batch1: Value = serde_json::from_str(&delivers[0].request).unwrap();
    let batch2: Value = serde_json::from_str(&delivers[1].request).unwrap();
    assert_eq!(batch1["params"]["records"].as_array().unwrap().len(), 16);
    assert_eq!(batch2["params"]["records"].as_array().unwrap().len(), 1);

    // Bob has empty storage except his holdings request and accepts v2 directly
    // without v1.
    bob.host.set_caller_origin(CallerOrigin::Verified("did:key:zRelay".to_string()));
    for call in [batch1, batch2] {
        let d_resp = app::invoke(
            &bob.host,
            Request { method: "obligation.deliver".into(), params: call["params"].clone() },
        )
        .await;
        assert!(d_resp.error.is_none(), "holdings deliver failed: {d_resp:?}");
    }
    let held_keys: Vec<String> =
        held_ids(&bob.host).into_iter().filter(|id| id.starts_with("held:")).collect();
    assert_eq!(held_keys.len(), 17);
    assert!(held_keys.contains(&held_key(&eep0_id, 2)));
    assert!(!held_keys.contains(&held_key(&eep0_id, 1)));

    // Issuer drive clears pending outbox entries for holdingsend.
    drive::drive(&alice.host, NoParams {}).await.unwrap();
    assert!(stored_ids(&alice.host, EEPS).contains(&holding_send_key(&hold_out.record_id, 1)));

    // Second holdings request in the same hour is refused rate-limited with no rows
    // written.
    let second_req =
        holdings_request_json(&bob, &alice.master_did, &format!("{}-2", bob.address()));
    let second_id = Envelope::from_json(&second_req).unwrap().record_id().unwrap();
    let second_resp = app::invoke(
        &alice.host,
        Request { method: "obligation.holdings".into(), params: json!({ "request": second_req }) },
    )
    .await;
    assert_eq!(error_code(&second_resp), "rate-limited");
    assert!(row_json(&alice.host, EEPS, &holdings_req_key(&second_id)).is_none());

    // Sanity check unused eep_id/Origin helpers aren't needed; verify zero
    // closed/expired included.
    let closed_id = eep_id(
        &alice.master_did,
        &Origin::Issued { agreement: "rec_hold_17", commitment_id: "c1" },
    )
    .unwrap();
    assert!(!held_keys.contains(&held_key(&closed_id, 1)));
    let _ = issue_to;
}
