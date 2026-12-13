use serde_json::json;
use syneroym_roym_core::{
    deal::CommitmentKind,
    eep::requests::{IssuerGivenLine, PriceCheck},
    intent::IntentKind,
    method::{
        NoParams,
        obligation::{DemandAnsweredInput, DemandGetInput, DemandSendInput},
    },
    record::Envelope,
};

use super::{setup_held_eep, sign_intent};
use crate::app::{
    demand,
    tests::{error_code, person},
};

#[tokio::test]
#[expect(
    clippy::too_many_lines,
    reason = "one scenario keeps the holder and issuer answers and their first-answer rule \
              together"
)]
async fn holder_demand_answered_checks_price_and_preserves_first_answer() {
    let (alice, bob, card_v1, eep_id) = setup_held_eep().await;
    let offering = sign_intent(&alice, IntentKind::Offer, "tea", Some("var-sm"), None);
    let sent = demand::send(
        &bob.host,
        DemandSendInput {
            eep_id: eep_id.clone(),
            version: 1,
            intent_envelope: offering,
            variant_id: Some("var-sm".to_string()),
            note: None,
            conversation_address: "did:key:roym-conv-bob".to_string(),
        },
    )
    .await
    .unwrap();

    // Wrong issuer is refused.
    let carol = person();
    let err = demand::answered(
        &bob.host,
        DemandAnsweredInput {
            demand: sent.record_id.clone(),
            quote_record_id: "rec_q0".to_string(),
            issuer_did: carol.master_did.clone(),
            intent_id: Some("int_tea".to_string()),
            currency: "INR".to_string(),
            issuer_given: vec![IssuerGivenLine {
                kind: CommitmentKind::Fulfilment,
                declared_value_minor: 5_000,
            }],
        },
    )
    .await
    .unwrap_err();
    assert_eq!(error_code(&err), "not-issuer");

    // First answer above variant price (10_000) records Above and "quoted".
    let check = demand::answered(
        &bob.host,
        DemandAnsweredInput {
            demand: sent.record_id.clone(),
            quote_record_id: "rec_q1".to_string(),
            issuer_did: alice.master_did.clone(),
            intent_id: Some("int_tea".to_string()),
            currency: "INR".to_string(),
            issuer_given: vec![IssuerGivenLine {
                kind: CommitmentKind::Fulfilment,
                declared_value_minor: 12_000,
            }],
        },
    )
    .await
    .unwrap();
    assert_eq!(check, PriceCheck::Above { listed_minor: 10_000, declared_minor: 12_000 });

    let view =
        demand::get(&bob.host, DemandGetInput { record_id: sent.record_id.clone() }).await.unwrap();
    assert_eq!(view.state, "quoted");
    assert_eq!(view.answer.as_ref().map(|a| a.record_id.as_str()), Some("rec_q1"));
    assert_eq!(
        view.price_check,
        Some(PriceCheck::Above { listed_minor: 10_000, declared_minor: 12_000 })
    );

    // A second answer preserves the first answer and price check on HELD.
    let second = demand::answered(
        &bob.host,
        DemandAnsweredInput {
            demand: sent.record_id.clone(),
            quote_record_id: "rec_q2".to_string(),
            issuer_did: alice.master_did.clone(),
            intent_id: Some("int_tea".to_string()),
            currency: "INR".to_string(),
            issuer_given: vec![IssuerGivenLine {
                kind: CommitmentKind::Fulfilment,
                declared_value_minor: 10_000,
            }],
        },
    )
    .await
    .unwrap();
    assert_eq!(second, PriceCheck::Within);
    let view_after =
        demand::get(&bob.host, DemandGetInput { record_id: sent.record_id.clone() }).await.unwrap();
    assert_eq!(view_after.answer.as_ref().map(|a| a.record_id.as_str()), Some("rec_q1"));
    assert_eq!(
        view_after.price_check,
        Some(PriceCheck::Above { listed_minor: 10_000, declared_minor: 12_000 })
    );

    // Issuer side marks received demand as quoted.
    let catalog_offering = sign_intent(&alice, IntentKind::Offer, "tea", Some("var-sm"), None);
    let catalog_rec = Envelope::from_json(&catalog_offering).unwrap().record_id().unwrap();
    alice.host.on_call("catalog", "intent.get", move |_| {
        Ok(json!({
            "result": {
                "envelope": catalog_offering,
                "record_id": catalog_rec,
                "intent_id": "int_tea",
                "kind": "offer",
                "status": "active",
                "updated_at_secs": 1000,
            }
        })
        .to_string())
    });
    let list_bob = demand::list(&bob.host, NoParams {}).await.unwrap();
    assert_eq!(list_bob.sent.len(), 1);
    let demand_env = view_after.demand_envelope;
    crate::app::wire::demand(
        &alice.host,
        syneroym_roym_core::method::obligation::DemandInput {
            demand: demand_env,
            version: card_v1,
        },
    )
    .await
    .unwrap();

    let unknown = demand::answered(
        &alice.host,
        DemandAnsweredInput {
            demand: "rec_missing".to_string(),
            quote_record_id: "rec_q1".to_string(),
            issuer_did: alice.master_did.clone(),
            intent_id: None,
            currency: "INR".to_string(),
            issuer_given: vec![],
        },
    )
    .await
    .unwrap_err();
    assert_eq!(error_code(&unknown), "demand-unknown");

    let check_issuer = demand::answered(
        &alice.host,
        DemandAnsweredInput {
            demand: sent.record_id.clone(),
            quote_record_id: "rec_q1".to_string(),
            issuer_did: alice.master_did.clone(),
            intent_id: Some("int_tea".to_string()),
            currency: "INR".to_string(),
            issuer_given: vec![],
        },
    )
    .await
    .unwrap();
    assert_eq!(check_issuer, PriceCheck::NotChecked);
    let issuer_view =
        demand::get(&alice.host, DemandGetInput { record_id: sent.record_id }).await.unwrap();
    assert_eq!(issuer_view.state, "quoted");
    assert_eq!(issuer_view.answer.as_ref().map(|a| a.record_id.as_str()), Some("rec_q1"));
}
