use syneroym_app_host::types::revocations::AnchorRevocations;
use syneroym_roym_core::{
    clock,
    eep::{self, Cause, EepStatus, MAX_EEP_LIFE_SECS, log::EepLogEvent},
    method::{
        NoParams,
        obligation::{
            DeliverInput, IssueInput, OutstandingTotal, ReceiveInput, SplitInput,
            SplitRequestInput, StatementPartInput,
        },
    },
    record::Envelope,
    statement::{EepRole, MAX_SAFE_INTEGER},
};

use super::{outstanding, outstanding_at, statement_part, statement_part_at};
use crate::app::{
    drive, issue, receive, split,
    store::{
        EEPS, ForkRow, HELD, HolderSplitRow, OutRow, VersionRow, fork_key, holder_split_key,
        version_key,
    },
    tests::{Person, error_code, holder_did, issue_to, person},
};

fn bump_version_env(envelope: &str, version: u32, status: EepStatus, expires_at: u64) -> String {
    let mut val: serde_json::Value = serde_json::from_str(envelope).unwrap();
    val["payload"]["version"] = serde_json::json!(version);
    val["payload"]["status"] = serde_json::json!(status.as_str());
    val["payload"]["expires_at_secs"] = serde_json::json!(expires_at);
    val.to_string()
}

async fn issue_one(
    alice: &Person,
    agreement: &str,
    holder: &str,
    currency: &str,
    face_value_minor: i64,
) -> String {
    issue::issue(
        &alice.host,
        IssueInput {
            agreement: agreement.to_string(),
            commitment_id: "c1".to_string(),
            holder_did: holder.to_string(),
            currency: currency.to_string(),
            face_value_minor,
            expires_in_secs: MAX_EEP_LIFE_SECS,
            transferable: true,
            home_exchange: None,
            found_card: None,
        },
    )
    .await
    .unwrap()
    .envelope
}

fn seed_fork(
    alice: &Person,
    base_env: &str,
    existing_version: u32,
    other_record_id: &str,
    fork_env: String,
    now: u64,
) {
    let base = Envelope::from_json(base_env).unwrap();
    let fork = eep::parse_payload(&Envelope::from_json(&fork_env).unwrap().payload).unwrap();
    alice.host.set_storage_row(
        EEPS,
        &fork_key(&fork.eep_id, fork.version, other_record_id),
        &ForkRow {
            kind: "fork".to_string(),
            eep_id: fork.eep_id,
            version: fork.version,
            existing_record_id: base.record_id().unwrap(),
            existing_version,
            other_record_id: other_record_id.to_string(),
            envelope: fork_env,
            detected_at_secs: now,
        },
    );
}

#[tokio::test]
async fn outstanding_counts_live_versions_and_both_fork_versions() {
    let alice = person();
    alice.use_service_id();
    let bob = holder_did();
    let now = clock::now_secs();

    let eep1 = issue_to(&alice, &bob).await.envelope;
    let eep2 = issue_one(&alice, "rec_agr_2", &bob, "INR", 30_000).await;
    issue_one(&alice, "rec_agr_eur", &bob, "EUR", 15_000).await;

    let closed_env = issue_one(&alice, "rec_agr_closed", &bob, "INR", 5_000).await;
    let closed_p = eep::parse_payload(&Envelope::from_json(&closed_env).unwrap().payload).unwrap();
    alice.host.set_storage_row(
        EEPS,
        &version_key(&closed_p.eep_id, 2),
        &VersionRow {
            envelope: bump_version_env(&closed_env, 2, EepStatus::Closed, closed_p.expires_at_secs),
            eep_id: closed_p.eep_id,
            version: 2,
            holder_did: bob.clone(),
            status: "closed".to_string(),
            expires_at_secs: closed_p.expires_at_secs,
            issued_at_secs: now,
            revocation: "good".to_string(),
            caught_up: false,
        },
    );

    let exp_env = issue_one(&alice, "rec_agr_exp", &bob, "INR", 7_000).await;
    let exp_p = eep::parse_payload(&Envelope::from_json(&exp_env).unwrap().payload).unwrap();
    alice.host.set_storage_row(
        EEPS,
        &version_key(&exp_p.eep_id, 1),
        &VersionRow {
            envelope: bump_version_env(&exp_env, 1, EepStatus::Live, now - 1),
            eep_id: exp_p.eep_id,
            version: 1,
            holder_did: bob.clone(),
            status: "live".to_string(),
            expires_at_secs: now - 1,
            issued_at_secs: now,
            revocation: "good".to_string(),
            caught_up: false,
        },
    );

    let p1 = eep::parse_payload(&Envelope::from_json(&eep1).unwrap().payload).unwrap();
    let mut fork_same_val: serde_json::Value = serde_json::from_str(&eep1).unwrap();
    fork_same_val["signature"] = serde_json::json!("sig_fork_same");
    seed_fork(&alice, &eep1, 1, "rec_fork_same", fork_same_val.to_string(), now);

    let p2 = eep::parse_payload(&Envelope::from_json(&eep2).unwrap().payload).unwrap();
    let fork_stale_env = bump_version_env(&eep2, 2, EepStatus::Live, p2.expires_at_secs);
    seed_fork(&alice, &eep2, 1, "rec_fork_stale", fork_stale_env, now);

    let out = outstanding_at(&alice.host, now).await.unwrap();
    assert_eq!(
        out.totals,
        vec![
            OutstandingTotal { currency: "EUR".to_string(), count: 1, total_minor: 15_000 },
            OutstandingTotal { currency: "INR".to_string(), count: 3, total_minor: 70_000 },
        ]
    );

    let mut big_val: serde_json::Value = serde_json::from_str(&eep1).unwrap();
    big_val["payload"]["face_value_minor"] = serde_json::json!(MAX_SAFE_INTEGER);
    big_val["payload"]["cause"] = serde_json::to_value(Cause::Issued {
        agreement: "rec_big".to_string(),
        commitment_id: "c1".to_string(),
    })
    .unwrap();
    alice.host.set_storage_row(
        EEPS,
        &version_key(&p1.eep_id, 1),
        &VersionRow {
            envelope: big_val.to_string(),
            eep_id: p1.eep_id,
            version: 1,
            holder_did: bob,
            status: "live".to_string(),
            expires_at_secs: p1.expires_at_secs,
            issued_at_secs: now,
            revocation: "good".to_string(),
            caught_up: false,
        },
    );
    let err = outstanding(&alice.host, Default::default()).await.unwrap_err();
    assert_eq!(error_code(&err), "statement-total-overflow");
}

async fn split_and_deliver(
    issuer: &Person,
    holder: &Person,
    eep_id: &str,
    version_env: &str,
    split_at: u64,
) {
    let split_out = split::request(
        &holder.host,
        SplitRequestInput { eep_id: eep_id.to_string(), version: 1, parts: vec![8_000, 12_000] },
    )
    .await
    .unwrap();
    let split_req = holder
        .host
        .stored_rows(HELD)
        .into_iter()
        .find(|(id, _)| id == &holder_split_key(&split_out.record_id))
        .map(|(_, p)| serde_json::from_slice::<HolderSplitRow>(&p).unwrap())
        .unwrap()
        .envelope;
    issuer.host.set_now(split_at);
    split::receive_split(
        &issuer.host,
        SplitInput { request: split_req, version: version_env.to_string() },
    )
    .await
    .unwrap();
    drive::drive(&issuer.host, NoParams {}).await.unwrap();
    let deliver_req = issuer
        .host
        .stored_rows(EEPS)
        .into_iter()
        .find(|(id, _)| id.starts_with("out:"))
        .map(|(_, p)| serde_json::from_slice::<OutRow>(&p).unwrap().request)
        .unwrap();
    let val: serde_json::Value = serde_json::from_str(&deliver_req).unwrap();
    let deliver_in: DeliverInput = serde_json::from_value(val["params"].clone()).unwrap();
    holder.host.set_now(split_at + 10);
    receive::deliver(&holder.host, deliver_in).await.unwrap();
}

#[tokio::test]
async fn statement_part_lists_positions_and_events() {
    let alice = person();
    let bob = person();
    alice.use_service_id();
    bob.use_service_id();
    let t0 = clock::now_secs();
    for host in [&alice.host, &bob.host] {
        for master in [&alice.master_did, &bob.master_did] {
            host.set_anchor(
                master,
                Ok(AnchorRevocations { entries: Vec::new(), signed_at_secs: t0 }),
            );
        }
    }

    issue_to(&alice, &bob.master_did).await;
    let e_exp = issue_one(&alice, "rec_agr_exp", &bob.master_did, "INR", 12_000).await;
    let exp_p = eep::parse_payload(&Envelope::from_json(&e_exp).unwrap().payload).unwrap();
    let exp_at = t0 + 100;
    alice.host.set_storage_row(
        EEPS,
        &version_key(&exp_p.eep_id, 1),
        &VersionRow {
            envelope: bump_version_env(&e_exp, 1, EepStatus::Live, exp_at),
            eep_id: exp_p.eep_id,
            version: 1,
            holder_did: bob.master_did.clone(),
            status: "live".to_string(),
            expires_at_secs: exp_at,
            issued_at_secs: t0,
            revocation: "good".to_string(),
            caught_up: false,
        },
    );

    let e_held = issue_one(&bob, "rec_agr_held", &alice.master_did, "INR", 20_000).await;
    let held_p = eep::parse_payload(&Envelope::from_json(&e_held).unwrap().payload).unwrap();
    receive::receive(&alice.host, ReceiveInput { envelope: e_held.clone() }).await.unwrap();
    split_and_deliver(&bob, &alice, &held_p.eep_id, &e_held, t0 + 50).await;

    let err =
        statement_part(&alice.host, StatementPartInput { from_secs: t0 + 10, to_secs: t0 + 10 })
            .await
            .unwrap_err();
    assert_eq!(error_code(&err), "bad-period");

    let part = statement_part_at(
        &alice.host,
        StatementPartInput { from_secs: t0 + 10, to_secs: t0 + 200 },
        t0 + 200,
    )
    .await
    .unwrap();
    assert_eq!(part.outstanding_at_start.len(), 3);
    assert_eq!(part.outstanding_at_start[0].role, EepRole::Issuer);
    assert_eq!(part.outstanding_at_start[2].role, EepRole::Holder);
    assert_eq!(part.outstanding_at_end.len(), 3);
    assert_eq!(part.outstanding_at_end[0].role, EepRole::Issuer);
    assert_eq!(part.outstanding_at_end[1].role, EepRole::Holder);
    assert_eq!(part.outstanding_at_end[2].role, EepRole::Holder);
    let mut ev_types: Vec<EepLogEvent> = part.events.iter().map(|e| e.event).collect();
    ev_types.sort();
    assert_eq!(
        ev_types,
        vec![
            EepLogEvent::EepSplit,
            EepLogEvent::EepSplitPart,
            EepLogEvent::EepSplitPart,
            EepLogEvent::EepExpired,
        ]
    );
}
