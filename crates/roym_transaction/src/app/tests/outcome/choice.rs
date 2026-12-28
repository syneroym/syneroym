//! What the node's own choice of records keeps: what stands behind a "not
//! received", and no more than a record may hold.

use syneroym_roym_core::{
    reputation::records::{EvidencePayload, ResponsePayload},
    testing::deal::record_id_of,
    transaction::DealRole,
};

use super::{DONE, RETURN, Rig};
use crate::app::outcome_ops;

#[tokio::test]
async fn a_not_received_commitment_goes_in_with_the_givers_claim() {
    let rig = Rig::new(DealRole::Counterparty, &[(DealRole::QuoteAuthor, DONE)]).await;
    let claim = rig.claim(0).await;

    rig.publish(&["c1"]).await.unwrap();

    assert_eq!(rig.shown(), [claim]);
    let payload: EvidencePayload = rig.last_payload();
    assert_eq!(payload.not_received, ["c1"]);
}

#[tokio::test]
async fn the_claim_behind_a_not_received_stays_when_records_leave_for_size() {
    let owed = [(DealRole::QuoteAuthor, DONE); 2];
    let rig = Rig::new(DealRole::Counterparty, &owed).await;
    rig.claim(0).await;
    let behind = rig.claim(1).await;

    let (host, agreement) = (&rig.fix.host, &rig.deal.agreement);
    let named = ["c2".to_string()];
    let kept = outcome_ops::never_leaving(host, agreement, &rig.fix.master_did, &named).await;

    assert_eq!(kept.unwrap(), [behind]);
}

#[tokio::test]
async fn a_response_holds_sixteen_records_of_the_nodes_own_choice() {
    let owed = [(DealRole::QuoteAuthor, RETURN); 9];
    let rig = Rig::new(DealRole::Counterparty, &owed).await;
    let (mut own, mut failures) = (Vec::new(), Vec::new());
    for at in 0..owed.len() {
        own.push(rig.confirm(at).await);
        failures.push(rig.fail(at).await);
    }

    let out = rig.respond(rig.response_input()).await.unwrap();

    assert_eq!(out.left_out, own[7..]);
    let payload: ResponsePayload = rig.last_payload();
    let shown: Vec<String> = payload.records.iter().map(|r| record_id_of(r)).collect();
    assert_eq!(shown, [&failures[..], &own[..7]].concat());
}
