use std::{fs, path::Path};

use serde_json::json;
use syneroym_app_host::types::revocations::AnchorRevocations;
use syneroym_roym_core::{
    clock,
    eep::{self, EepPayload, MAX_EEP_LIFE_SECS, log::EepLogEvent},
    intent::IntentKind,
    method::{
        NoParams,
        obligation::{
            DemandAnsweredInput, DemandDeclineInput, DemandInput, DemandSendInput, EepLogListInput,
            IssueInput, ReceiveInput, ResolveReturnInput, ReturnOutcome, SplitInput,
            SplitRequestInput,
        },
    },
    record::Envelope,
};

use super::{list, list_at, rebuild, rebuild_at};
use crate::app::{
    claim,
    demand::{self, decline, tests::sign_intent},
    drive, issue, receive, resolve, split,
    store::{
        EEPS, ForkRow, HELD, HolderDemandRow, HolderSplitRow, VersionRow, demand_key, fork_key,
        holder_split_key, version_key,
    },
    tests::{Person, claim_input_for, issue_to, person, stub_catalog},
    wire,
};

fn set_anchors(alice: &Person, bob: &Person, now: u64) {
    for host in [&alice.host, &bob.host] {
        for master in [&alice.master_did, &bob.master_did] {
            host.set_anchor(
                master,
                Ok(AnchorRevocations { entries: Vec::new(), signed_at_secs: now }),
            );
        }
    }
}

#[tokio::test]
async fn a_second_list_and_a_rebuild_add_no_entry() {
    let alice = person();
    let bob = person();
    alice.use_service_id();
    bob.use_service_id();
    let now = clock::now_secs();
    set_anchors(&alice, &bob, now);

    let e1 = issue_to(&alice, &bob.master_did).await.envelope;
    issue::issue(
        &alice.host,
        IssueInput {
            agreement: "rec_agr_2".to_string(),
            commitment_id: "c1".to_string(),
            holder_did: bob.master_did.clone(),
            currency: "INR".to_string(),
            face_value_minor: 15_000,
            expires_in_secs: MAX_EEP_LIFE_SECS,
            transferable: true,
            home_exchange: None,
            found_card: None,
        },
    )
    .await
    .unwrap();
    let c_in = claim_input_for("rec_ret_1", "c1", &e1, now + 1000);
    claim::claim(&alice.host, c_in.clone()).await.unwrap();
    claim::claim_confirm(&alice.host, c_in).await.unwrap();
    resolve::resolve_return(
        &alice.host,
        ResolveReturnInput {
            agreement: "rec_ret_1".to_string(),
            commitment_id: "c1".to_string(),
            outcome: ReturnOutcome::Close,
            found_card: None,
        },
    )
    .await
    .unwrap();

    let first = list(&alice.host, EepLogListInput::default()).await.unwrap();
    assert_eq!(first.entries.len(), 3);

    let second = list(&alice.host, EepLogListInput::default()).await.unwrap();
    assert_eq!(
        second.entries.iter().map(|e| &e.id).collect::<Vec<_>>(),
        first.entries.iter().map(|e| &e.id).collect::<Vec<_>>()
    );
    let reb = rebuild(&alice.host, NoParams {}).await.unwrap();
    assert_eq!(reb.made, 0);

    let page1 = list(&alice.host, EepLogListInput { after: None, limit: Some(2) }).await.unwrap();
    assert_eq!(page1.entries.len(), 2);
    let cursor = page1.next.expect("cursor after 2 of 3");
    let page2 =
        list(&alice.host, EepLogListInput { after: Some(cursor), limit: Some(2) }).await.unwrap();
    assert_eq!(page2.entries.len(), 1);
    assert!(page2.next.is_none());
}

fn make_offering_envelope(alice: &Person) -> String {
    sign_intent(alice, IntentKind::Offer, "lesson", None, None)
}

async fn setup_reinstate_and_split(alice: &Person, bob: &Person, now: u64) {
    let e1 = issue_to(alice, &bob.master_did).await.envelope;
    receive::receive(&bob.host, ReceiveInput { envelope: e1.clone() }).await.unwrap();

    let c1 = claim_input_for("rec_ret_rein", "c1", &e1, now + 1_000);
    claim::claim(&alice.host, c1.clone()).await.unwrap();
    claim::claim_confirm(&alice.host, c1).await.unwrap();
    let v2 = resolve::resolve_return(
        &alice.host,
        ResolveReturnInput {
            agreement: "rec_ret_rein".to_string(),
            commitment_id: "c1".to_string(),
            outcome: ReturnOutcome::Reinstate,
            found_card: None,
        },
    )
    .await
    .unwrap()
    .envelope;
    receive::receive(&bob.host, ReceiveInput { envelope: v2.clone() }).await.unwrap();
    let p2: EepPayload = eep::parse_payload(&Envelope::from_json(&v2).unwrap().payload).unwrap();

    let split_out = split::request(
        &bob.host,
        SplitRequestInput { eep_id: p2.eep_id.clone(), version: 2, parts: vec![8_000, 12_000] },
    )
    .await
    .unwrap();
    let split_req = bob
        .host
        .stored_rows(HELD)
        .into_iter()
        .find(|(id, _)| id == &holder_split_key(&split_out.record_id))
        .map(|(_, p)| serde_json::from_slice::<HolderSplitRow>(&p).unwrap())
        .unwrap()
        .envelope;
    split::receive_split(&alice.host, SplitInput { request: split_req, version: v2 })
        .await
        .unwrap();
    drive::drive(&alice.host, NoParams {}).await.unwrap();
}

async fn send_and_deliver_demand(
    alice: &Person,
    bob: &Person,
    eep_id: &str,
    version_env: &str,
) -> (String, HolderDemandRow) {
    let d = demand::send(
        &bob.host,
        DemandSendInput {
            eep_id: eep_id.to_string(),
            version: 1,
            intent_envelope: make_offering_envelope(alice),
            variant_id: None,
            note: None,
            conversation_address: bob.address(),
        },
    )
    .await
    .unwrap();
    let row: HolderDemandRow = bob
        .host
        .stored_rows(HELD)
        .into_iter()
        .find(|(id, _)| id == &demand_key(&d.record_id))
        .map(|(_, p)| serde_json::from_slice(&p).unwrap())
        .unwrap();
    wire::demand(
        &alice.host,
        DemandInput { demand: row.envelope.clone(), version: version_env.to_string() },
    )
    .await
    .unwrap();
    (d.record_id, row)
}

async fn setup_demands_and_fork(alice: &Person, bob: &Person, now: u64) {
    let e2 = issue::issue(
        &alice.host,
        IssueInput {
            agreement: "rec_agr_dmd".to_string(),
            commitment_id: "c1".to_string(),
            holder_did: bob.master_did.clone(),
            currency: "INR".to_string(),
            face_value_minor: 15_000,
            expires_in_secs: MAX_EEP_LIFE_SECS,
            transferable: true,
            home_exchange: None,
            found_card: None,
        },
    )
    .await
    .unwrap()
    .envelope;
    receive::receive(&bob.host, ReceiveInput { envelope: e2.clone() }).await.unwrap();
    let p_e2 = eep::parse_payload(&Envelope::from_json(&e2).unwrap().payload).unwrap();
    let offering_env = make_offering_envelope(alice);
    let rec_id = Envelope::from_json(&offering_env).unwrap().record_id().unwrap();
    alice.host.on_call("catalog", "intent.get", move |_| {
        Ok(json!({
            "result": {
                "envelope": offering_env,
                "record_id": rec_id,
                "intent_id": "int_lesson",
                "kind": "offer",
                "status": "active",
                "updated_at_secs": now,
            }
        })
        .to_string())
    });

    let (d1_id, _) = send_and_deliver_demand(alice, bob, &p_e2.eep_id, &e2).await;
    decline::decline(&alice.host, DemandDeclineInput { record_id: d1_id, reason: None })
        .await
        .unwrap();

    let e2_q = issue::issue(
        &alice.host,
        IssueInput {
            agreement: "rec_agr_dmd_q".to_string(),
            commitment_id: "c1".to_string(),
            holder_did: bob.master_did.clone(),
            currency: "INR".to_string(),
            face_value_minor: 15_000,
            expires_in_secs: MAX_EEP_LIFE_SECS,
            transferable: true,
            home_exchange: None,
            found_card: None,
        },
    )
    .await
    .unwrap()
    .envelope;
    receive::receive(&bob.host, ReceiveInput { envelope: e2_q.clone() }).await.unwrap();
    let p_e2_q = eep::parse_payload(&Envelope::from_json(&e2_q).unwrap().payload).unwrap();
    let (d2_id, _) = send_and_deliver_demand(alice, bob, &p_e2_q.eep_id, &e2_q).await;
    demand::answered(
        &alice.host,
        DemandAnsweredInput {
            demand: d2_id,
            quote_record_id: "rec_quote_d2".to_string(),
            issuer_did: alice.master_did.clone(),
            intent_id: Some("int_lesson".to_string()),
            currency: "INR".to_string(),
            issuer_given: vec![],
        },
    )
    .await
    .unwrap();

    // Coded decline when the offering was withdrawn -> no issuer demand or decline
    // log entry.
    let e2_coded = issue::issue(
        &alice.host,
        IssueInput {
            agreement: "rec_agr_coded".to_string(),
            commitment_id: "c1".to_string(),
            holder_did: bob.master_did.clone(),
            currency: "INR".to_string(),
            face_value_minor: 15_000,
            expires_in_secs: MAX_EEP_LIFE_SECS,
            transferable: true,
            home_exchange: None,
            found_card: None,
        },
    )
    .await
    .unwrap()
    .envelope;
    receive::receive(&bob.host, ReceiveInput { envelope: e2_coded.clone() }).await.unwrap();
    let p_e2_coded = eep::parse_payload(&Envelope::from_json(&e2_coded).unwrap().payload).unwrap();
    alice.host.on_call("catalog", "intent.get", |_| {
        Ok(serde_json::json!({ "result": null }).to_string())
    });
    send_and_deliver_demand(alice, bob, &p_e2_coded.eep_id, &e2_coded).await;
    drive::drive(&alice.host, NoParams {}).await.unwrap();
    setup_caught_up_and_fork(alice, bob, &p_e2.eep_id, now).await;
}

async fn setup_caught_up_and_fork(alice: &Person, bob: &Person, fork_eep_id: &str, now: u64) {
    let e3 = issue::issue(
        &alice.host,
        IssueInput {
            agreement: "rec_agr_cu".to_string(),
            commitment_id: "c1".to_string(),
            holder_did: bob.master_did.clone(),
            currency: "INR".to_string(),
            face_value_minor: 5_000,
            expires_in_secs: MAX_EEP_LIFE_SECS,
            transferable: true,
            home_exchange: None,
            found_card: None,
        },
    )
    .await
    .unwrap()
    .envelope;
    let p3 = eep::parse_payload(&Envelope::from_json(&e3).unwrap().payload).unwrap();
    let mut ver_cu: VersionRow = serde_json::from_slice(
        &alice
            .host
            .stored_rows(EEPS)
            .into_iter()
            .find(|(id, _)| id == &version_key(&p3.eep_id, 1))
            .unwrap()
            .1,
    )
    .unwrap();
    ver_cu.caught_up = true;
    alice.host.set_storage_row(EEPS, &version_key(&p3.eep_id, 1), &ver_cu);
    alice.host.set_storage_row(
        EEPS,
        &fork_key(fork_eep_id, 1, "rec_fork_e2"),
        &ForkRow {
            kind: "fork".to_string(),
            eep_id: fork_eep_id.to_string(),
            version: 1,
            existing_record_id: "rec_orig_e2".to_string(),
            existing_version: 1,
            other_record_id: "rec_fork_e2".to_string(),
            envelope: ver_cu.envelope,
            detected_at_secs: now,
        },
    );
}

#[tokio::test]
async fn every_eep_event_is_logged_once() {
    let alice = person();
    let bob = person();
    alice.use_service_id();
    bob.use_service_id();
    let now = clock::now_secs();
    set_anchors(&alice, &bob, now);
    stub_catalog(&alice.host, &["INR"], 1);

    setup_reinstate_and_split(&alice, &bob, now).await;
    setup_demands_and_fork(&alice, &bob, now).await;

    let out = list_at(&alice.host, EepLogListInput::default(), now).await.unwrap();
    let events: Vec<EepLogEvent> = out.entries.iter().map(|e| e.event).collect();
    for expected in [
        EepLogEvent::EepIssued,
        EepLogEvent::EepReinstated,
        EepLogEvent::EepSplit,
        EepLogEvent::EepSplitPart,
        EepLogEvent::DemandReceived,
        EepLogEvent::DemandDeclined,
        EepLogEvent::DemandQuoted,
        EepLogEvent::EepCaughtUp,
        EepLogEvent::EepForked,
    ] {
        assert!(events.contains(&expected), "missing {expected:?} in {events:?}");
    }
    assert_eq!(events.iter().filter(|e| **e == EepLogEvent::DemandReceived).count(), 2);
    assert_eq!(events.iter().filter(|e| **e == EepLogEvent::DemandDeclined).count(), 1);
    assert_eq!(rebuild_at(&alice.host, now).await.unwrap().made, 0);

    let bob_out = list_at(&bob.host, EepLogListInput::default(), now).await.unwrap();
    assert!(bob_out.entries.iter().any(|e| e.event == EepLogEvent::EepReceived));
    assert!(bob_out.entries.iter().any(|e| e.event == EepLogEvent::DemandSent));
}

#[test]
fn only_the_log_readers_name_the_log() {
    let src_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let allowed = [
        "api.rs",
        "app.rs",
        "app/backup.rs",
        "app/drive/cleanup.rs",
        "app/eeplog.rs",
        "app/resolve.rs",
        "app/statement_part.rs",
        "app/store.rs",
    ];
    let mut violations = Vec::new();
    scan_dir(&src_dir, &src_dir, &allowed, &mut violations);
    assert!(violations.is_empty(), "disallowed log references: {violations:?}");
}

fn scan_dir(root: &Path, dir: &Path, allowed: &[&str], violations: &mut Vec<String>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n == "tests") {
                continue;
            }
            scan_dir(root, &path, allowed, violations);
            continue;
        }
        if path.extension().is_none_or(|e| e != "rs")
            || path.file_name().is_some_and(|n| n == "tests.rs")
        {
            continue;
        }
        let rel = path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
        if allowed.contains(&rel.as_str()) {
            continue;
        }
        let text = fs::read_to_string(&path).unwrap();
        if text.contains("EEP_LOG") || text.contains("eeplog::") {
            violations.push(rel);
        }
    }
}
