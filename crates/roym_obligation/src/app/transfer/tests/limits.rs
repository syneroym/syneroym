//! The transfer drive leaves rows that wait for a new day out of its work
//! count.

use super::*;
use crate::app::store::{self, AnswerRow, EEPS, IssuerDemandRow, LateRow, PendingReissueRow};

async fn issue_named(issuer: &Person, alice: &Person, agreement: &str, now: u64) -> String {
    issuer.use_service_id();
    issuer.host.set_now(now);
    crate::app::issue::issue(
        &issuer.host,
        IssueInput {
            agreement: agreement.to_string(),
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
    .unwrap()
    .envelope
}

fn late_row(v1: &str, eep_id: &str, endorsement: &str, request_id: &str, now: u64) -> LateRow {
    let endorsement_id = Envelope::from_json(endorsement).unwrap().record_id().unwrap();
    LateRow {
        kind: "late".into(),
        request_record_id: request_id.into(),
        request_envelope: String::new(),
        version_envelope: v1.to_string(),
        endorsement_envelope: endorsement.to_string(),
        endorsement_id,
        eep_id: eep_id.to_string(),
        version: 1,
        eep_record: Envelope::from_json(v1).unwrap().record_id().unwrap(),
        reply_to_request: "did:key:zRequest".into(),
        reply_to_endorsement: "did:key:zEndorse".into(),
        arrived_at_secs: now - 8 * DAY,
        created_at_secs: now - 7 * DAY - 60,
    }
}

#[tokio::test]
async fn sixty_due_late_requests_of_one_version_do_not_hide_another() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    let bob = person();
    trust_all(&[&issuer, &alice, &bob], now);
    let v1 = issue_to_alice(&issuer, &alice, now).await;
    let p1 =
        syneroym_roym_core::eep::parse_payload(&Envelope::from_json(&v1).unwrap().payload).unwrap();
    let other_v1 = issue_named(&issuer, &alice, "rec_agr_other", now).await;
    let other_p =
        syneroym_roym_core::eep::parse_payload(&Envelope::from_json(&other_v1).unwrap().payload)
            .unwrap();
    for i in 0..60 {
        let agreement = format!("rec_late60_{i:02}");
        let endorsement = forged_endorsement(&alice, &bob, &v1, &agreement, "c1", now).await;
        let row = late_row(&v1, &p1.eep_id, &endorsement, &format!("rec_req_late60_{i:02}"), now);
        issuer.host.set_storage_row(EEPS, &format!("late:aaa_same_{i:02}"), &row);
    }
    let other_endorsement =
        forged_endorsement(&alice, &bob, &other_v1, "rec_late_other", "c1", now).await;
    let other_row =
        late_row(&other_v1, &other_p.eep_id, &other_endorsement, "rec_req_late_other", now);
    let other_id = other_row.endorsement_id.clone();
    issuer.host.set_storage_row(EEPS, "late:zzz_other", &other_row);
    issuer.host.set_now(now);
    let out = drive::drive_at(&issuer.host, now).await.unwrap();
    let answer = store::get_row::<_, AnswerRow>(&issuer.host, EEPS, &store::answer_key(&other_id))
        .await
        .unwrap();
    assert!(answer.is_some(), "the other due late request was answered in the first run");
    let left = issuer
        .host
        .stored_rows(EEPS)
        .into_iter()
        .filter(|(id, _)| id.starts_with("late:aaa_same_"))
        .count();
    assert_eq!(left, 55, "five late requests of the capped version were answered");
    assert!(!out.again, "rows that wait for the next day are not more work today");
}

#[tokio::test]
async fn pending_reissues_waiting_on_the_decline_cap_are_not_more_work() {
    let now = clock_now() + 100;
    let issuer = person();
    let alice = person();
    let bob = person();
    trust_all(&[&issuer, &alice, &bob], now);
    let v1 = issue_to_alice(&issuer, &alice, now).await;
    let p1 =
        syneroym_roym_core::eep::parse_payload(&Envelope::from_json(&v1).unwrap().payload).unwrap();
    let endorsement = forged_endorsement(&alice, &bob, &v1, "rec_pend_wait", "c1", now).await;
    let endorsement_id = Envelope::from_json(&endorsement).unwrap().record_id().unwrap();
    for _ in 0..5 {
        crate::app::limits::take_decline_day(&issuer.host, &p1.eep_id, 1, now).await.unwrap();
    }
    let demand = IssuerDemandRow {
        kind: "demand".into(),
        envelope: "rec_demand_env".into(),
        version_envelope: v1.clone(),
        eep_id: p1.eep_id.clone(),
        version: 1,
        holder_did: alice.master_did.clone(),
        intent_id: "rec_intent".into(),
        variant_id: None,
        reply_to: alice.address(),
        conversation_address: "conv".into(),
        answer_by_secs: now + 7 * DAY,
        reached_at_secs: now,
        via_mailbox: None,
        state: "received".into(),
        answered_at_secs: None,
        quote_record_id: None,
    };
    issuer.host.set_storage_row(EEPS, "dmd:rec_wait", &demand);
    let done = store::DoneRow {
        kind: "reissued".into(),
        at_secs: now,
        record_id: "rec_done".into(),
        envelopes: Vec::new(),
    };
    issuer.host.set_storage_row(EEPS, &store::done_key(&endorsement_id), &done);
    for i in 0..51 {
        let pending = PendingReissueRow {
            kind: "pendreissue".into(),
            request_record_id: format!("rec_req_wait_{i:02}"),
            request_envelope: String::new(),
            version_envelope: v1.clone(),
            endorsement_envelope: endorsement.clone(),
            endorsement_id: endorsement_id.clone(),
            eep_id: p1.eep_id.clone(),
            version: 1,
            eep_record: Envelope::from_json(&v1).unwrap().record_id().unwrap(),
            round: 1,
            part_minor: None,
            reply_to_request: alice.address(),
            reply_to_endorsement: alice.address(),
            arrived_at_secs: now,
            created_at_secs: now,
        };
        issuer.host.set_storage_row(EEPS, &format!("pendreissue:aaa_wait_{i:02}"), &pending);
    }
    issuer.host.set_now(now);
    let out = drive::drive_at(&issuer.host, now).await.unwrap();
    let pending_left = issuer
        .host
        .stored_rows(EEPS)
        .into_iter()
        .filter(|(id, _)| id.starts_with("pendreissue:aaa_wait_"))
        .count();
    assert_eq!(pending_left, 51, "the rows stay for the next day");
    assert!(!out.again, "rows that wait for the decline cap are not more work today");
}
