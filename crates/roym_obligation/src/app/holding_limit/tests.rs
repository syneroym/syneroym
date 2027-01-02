use serde_json::json;
use syneroym_roym_core::{
    clock,
    eep::{self, MAX_EEP_LIFE_SECS},
    envelope::Request,
    method::{
        NoParams,
        obligation::{IssueInput, LimitCheckInput, LimitReturnItem, LimitSetInput, ReceiveInput},
    },
    record::Envelope,
    statement::MAX_SAFE_INTEGER,
};

use super::{check, list, set};
use crate::app::{
    self, issue,
    receive::receive,
    store::{
        ForkRow, HELD, HolderDemandRow, HolderHoldingsRow, SendState, demand_key, fork_key,
        holder_holdings_key,
    },
    tests::{Person, error_code, person},
};

async fn issue_and_receive(
    issuer: &Person,
    holder: &Person,
    agreement: &str,
    currency: &str,
    face_value_minor: i64,
) -> String {
    let envelope = issue::issue(
        &issuer.host,
        IssueInput {
            agreement: agreement.to_string(),
            commitment_id: "c1".to_string(),
            holder_did: holder.master_did.clone(),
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
    .envelope;
    receive(&holder.host, ReceiveInput { envelope: envelope.clone() }).await.unwrap();
    envelope
}

fn seed_non_counted_held_rows(
    holder: &Person,
    issuer: &Person,
    eep_inr: &str,
    eep_id: &str,
    now: u64,
) {
    holder.host.set_storage_row(
        HELD,
        &fork_key(eep_id, 1, "rec_holder_fork"),
        &ForkRow {
            kind: "fork".to_string(),
            eep_id: eep_id.to_string(),
            version: 1,
            existing_record_id: Envelope::from_json(eep_inr).unwrap().record_id().unwrap(),
            existing_version: 1,
            other_record_id: "rec_holder_fork".to_string(),
            envelope: eep_inr.to_string(),
            detected_at_secs: now,
        },
    );
    holder.host.set_storage_row(
        HELD,
        &demand_key("rec_d_open"),
        &HolderDemandRow {
            kind: "demand".to_string(),
            envelope: "{}".to_string(),
            eep_id: eep_id.to_string(),
            version: 1,
            issuer_did: issuer.master_did.clone(),
            intent_envelope: "{}".to_string(),
            variant_id: None,
            answer_by_secs: now + 1000,
            send: SendState::new("key_d".to_string()),
            answer: None,
            price_check: None,
        },
    );
    holder.host.set_storage_row(
        HELD,
        &holder_holdings_key("rec_h_open"),
        &HolderHoldingsRow {
            kind: "holdings".to_string(),
            request_record_id: "rec_h_open".to_string(),
            envelope: "{}".to_string(),
            holder_did: holder.master_did.clone(),
            issuer_did: issuer.master_did.clone(),
            issuer_address: issuer.address(),
            send: SendState::new("key_h".to_string()),
        },
    );
}

async fn assert_invalid_inputs(bob: &Person, alice_did: &str) {
    for bad in [
        LimitSetInput {
            issuer_did: "not-a-did".into(),
            currency: "INR".into(),
            max_minor: Some(1),
        },
        LimitSetInput {
            issuer_did: bob.master_did.clone(),
            currency: "INR".into(),
            max_minor: Some(1),
        },
        LimitSetInput {
            issuer_did: alice_did.to_string(),
            currency: "inr".into(),
            max_minor: Some(1),
        },
        LimitSetInput {
            issuer_did: alice_did.to_string(),
            currency: "INR".into(),
            max_minor: Some(-1),
        },
        LimitSetInput {
            issuer_did: alice_did.to_string(),
            currency: "INR".into(),
            max_minor: Some(MAX_SAFE_INTEGER + 1),
        },
    ] {
        assert_eq!(error_code(&set(&bob.host, bad).await.unwrap_err()), "limit-invalid");
    }
    let neg_check = LimitCheckInput {
        issuer_did: alice_did.to_string(),
        currency: "INR".to_string(),
        add_minor: -1,
        returning: vec![],
    };
    assert_eq!(error_code(&check(&bob.host, neg_check).await.unwrap_err()), "limit-invalid");

    // Calling `limit.set` without the `max_minor` key must fail parameter
    // parsing (-32602) rather than silently removing the limit as `null`.
    let missing = app::invoke(
        &bob.host,
        Request {
            method: "limit.set".to_string(),
            params: json!({ "issuer_did": alice_did, "currency": "INR" }),
        },
    )
    .await;
    assert_eq!(missing.error.as_ref().map(|e| e.code), Some(-32602));
}

#[tokio::test]
async fn limit_set_list_check_and_remove() {
    let bob = person();
    let alice = person();
    let carol = person();
    for p in [&bob, &alice, &carol] {
        p.use_service_id();
    }
    let now = clock::now_secs();
    assert_invalid_inputs(&bob, &alice.master_did).await;

    let eep_inr = issue_and_receive(&alice, &bob, "rec_agr_inr", "INR", 20_000).await;
    let eep_eur = issue_and_receive(&alice, &bob, "rec_agr_eur", "EUR", 15_000).await;
    issue_and_receive(&carol, &bob, "rec_agr_carol", "INR", 50_000).await;
    let p_inr = eep::parse_payload(&Envelope::from_json(&eep_inr).unwrap().payload).unwrap();
    let p_eur = eep::parse_payload(&Envelope::from_json(&eep_eur).unwrap().payload).unwrap();
    seed_non_counted_held_rows(&bob, &alice, &eep_inr, &p_inr.eep_id, now);

    set(
        &bob.host,
        LimitSetInput {
            issuer_did: alice.master_did.clone(),
            currency: "INR".to_string(),
            max_minor: Some(25_000),
        },
    )
    .await
    .unwrap();
    let listed = list(&bob.host, NoParams {}).await.unwrap();
    assert_eq!(listed.limits.len(), 1);
    assert_eq!(listed.limits[0].held_minor, 20_000);
    assert_eq!(listed.limits[0].max_minor, 25_000);

    let within = check(
        &bob.host,
        LimitCheckInput {
            issuer_did: alice.master_did.clone(),
            currency: "INR".to_string(),
            add_minor: 5_000,
            returning: vec![],
        },
    )
    .await
    .unwrap();
    assert_eq!(within.held_minor, 20_000);
    assert_eq!(within.projected_minor, 25_000);
    assert!(!within.over);

    let over = check(
        &bob.host,
        LimitCheckInput {
            issuer_did: alice.master_did.clone(),
            currency: "INR".to_string(),
            add_minor: 5_001,
            returning: vec![],
        },
    )
    .await
    .unwrap();
    assert!(over.over);

    let netted = check(
        &bob.host,
        LimitCheckInput {
            issuer_did: alice.master_did.clone(),
            currency: "INR".to_string(),
            add_minor: 10_000,
            returning: vec![
                LimitReturnItem { eep_id: p_inr.eep_id.clone(), version: 1 },
                LimitReturnItem { eep_id: p_inr.eep_id, version: 1 },
                LimitReturnItem { eep_id: "eep_unknown".to_string(), version: 1 },
                LimitReturnItem { eep_id: p_eur.eep_id, version: 1 },
            ],
        },
    )
    .await
    .unwrap();
    assert_eq!(netted.held_minor, 20_000);
    assert_eq!(netted.projected_minor, 10_000);
    assert!(!netted.over);

    set(
        &bob.host,
        LimitSetInput {
            issuer_did: alice.master_did.clone(),
            currency: "INR".to_string(),
            max_minor: None,
        },
    )
    .await
    .unwrap();
    assert!(list(&bob.host, NoParams {}).await.unwrap().limits.is_empty());
}
