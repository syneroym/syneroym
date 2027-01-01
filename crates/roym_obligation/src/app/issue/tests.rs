//! `issue` and `can-issue`.

use std::sync::Arc;

use serde_json::json;
use syneroym_roym_core::{
    clock,
    eep::{IssueFacts, MAX_EEP_LIFE_SECS, MIN_EEP_LIFE_SECS, Origin},
    method::obligation::CanIssueInput,
    record::{Envelope, VerifiedRecord},
};

use crate::app::{
    issue::{self, build_row, store_under_fence},
    records,
    tests::{
        AGREEMENT, COMMITMENT, CURRENCY, FACE, LIFE, error_code, holder_did, install_signer,
        issue_input, issue_to, person, person_with_offset, stored_versions, stub_catalog,
    },
};

#[tokio::test]
async fn issuing_twice_signs_once_and_returns_the_stored_version() {
    let alice = person();
    let holder = holder_did();
    let first = issue_to(&alice, &holder).await;
    let second = issue_to(&alice, &holder).await;

    assert_eq!(first.envelope, second.envelope);
    assert_eq!(alice.signs(), 1);
    let rows = stored_versions(&alice.host);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].version, 1);
    assert_eq!(rows[0].holder_did, holder);
    assert_eq!(rows[0].status, "live");
    assert_eq!(rows[0].revocation, "unknown");
}

#[tokio::test]
async fn a_matching_found_card_is_stored_and_nothing_is_signed() {
    let alice = person();
    let holder = holder_did();
    let card = issue_to(&alice, &holder).await.envelope;

    // A restore loses the row; the card is still in the conversation.
    alice.host.remove_storage_row(crate::app::store::EEPS, &{
        let row = stored_versions(&alice.host).remove(0);
        crate::app::store::version_key(&row.eep_id, row.version)
    });
    let before = alice.signs();
    let mut input = issue_input(&holder);
    input.found_card = Some(card.clone());
    let out = issue::issue(&alice.host, input).await.unwrap();

    assert_eq!(out.envelope, card);
    assert_eq!(alice.signs(), before, "a found card must not be signed again");
    assert_eq!(stored_versions(&alice.host).len(), 1);
}

#[tokio::test]
async fn a_found_card_that_does_not_match_is_refused_and_stores_nothing() {
    let alice = person();
    let holder = holder_did();
    let card = issue_to(&alice, &holder).await.envelope;
    alice.host.remove_storage_row(crate::app::store::EEPS, &{
        let row = stored_versions(&alice.host).remove(0);
        crate::app::store::version_key(&row.eep_id, row.version)
    });

    // The same card, for another commitment: the id and the cause differ.
    let mut input = issue_input(&holder);
    input.commitment_id = "c2".to_string();
    input.found_card = Some(card);
    let err = issue::issue(&alice.host, input).await.unwrap_err();
    assert_eq!(error_code(&err), "eep-terms-mismatch");
    assert!(stored_versions(&alice.host).is_empty());
}

#[tokio::test]
async fn a_first_stamp_outside_the_window_signs_once_more() {
    // The parity harness pins the host clock 240 s ahead of the wall clock.
    let alice = person_with_offset(240);
    let holder = holder_did();
    issue_to(&alice, &holder).await;

    assert_eq!(alice.signs(), 2, "the issuer signs twice to land inside the window");
    let row = stored_versions(&alice.host).remove(0);
    let lives = row.expires_at_secs.saturating_sub(row.issued_at_secs);
    assert_eq!(lives, LIFE);
}

#[tokio::test]
async fn a_version_that_misses_the_window_twice_answers_issue_clock_gap() {
    let alice = person();
    // Each signature's stamp is 90 s later than the one before, more than
    // the 60-second allowance.
    install_signer(&alice, Arc::new(move |call| 90 * (call + 1)));

    let holder = holder_did();
    alice.use_service_id();
    let err = issue::issue(&alice.host, issue_input(&holder)).await.unwrap_err();
    assert_eq!(error_code(&err), "issue-clock-gap");
    assert!(stored_versions(&alice.host).is_empty());
}

#[tokio::test]
async fn a_life_outside_seven_days_to_five_years_is_refused() {
    let alice = person();
    for life in [MIN_EEP_LIFE_SECS - 1, MAX_EEP_LIFE_SECS + 1] {
        let mut input = issue_input(&holder_did());
        input.expires_in_secs = life;
        let err = issue::issue(&alice.host, input).await.unwrap_err();
        assert_eq!(error_code(&err), "eep-life-range");
    }
}

#[tokio::test]
async fn an_unknown_currency_and_a_bad_face_value_are_refused() {
    let alice = person();
    let mut input = issue_input(&holder_did());
    input.currency = "XYZ".to_string();
    assert_eq!(error_code(&issue::issue(&alice.host, input).await.unwrap_err()), "eep-invalid");

    let mut input = issue_input(&holder_did());
    input.face_value_minor = 0;
    assert_eq!(error_code(&issue::issue(&alice.host, input).await.unwrap_err()), "eep-invalid");
}

#[tokio::test]
async fn a_fence_loser_returns_the_stored_version_and_keeps_one_row() {
    let alice = person();
    let holder = holder_did();
    let facts = IssueFacts {
        agreement: AGREEMENT.to_string(),
        commitment_id: COMMITMENT.to_string(),
        issuer_did: alice.master_did.clone(),
        holder_did: holder.clone(),
        currency: CURRENCY.to_string(),
        face_value_minor: FACE,
        expires_in_secs: LIFE,
        transferable: true,
        home_exchange: None,
    };
    alice.use_service_id();
    let now = clock::now_secs();
    let first =
        records::sign_eep_version(&alice.host, &facts, &alice.address(), now + LIFE).await.unwrap();
    let verified: VerifiedRecord =
        issue::verify_issued(&alice.host, &first, &facts, now).await.unwrap();
    let row = build_row(&first, &verified).unwrap();
    assert_eq!(store_under_fence(&alice.host, &row).await.unwrap(), first);

    // A second, different signature for the same (eep_id, version) loses.
    let other = records::sign_eep_version(&alice.host, &facts, &alice.address(), now + LIFE - 1)
        .await
        .unwrap();
    assert_ne!(other, first);
    let verified: VerifiedRecord =
        issue::verify_issued(&alice.host, &other, &facts, now).await.unwrap();
    let other_row = build_row(&other, &verified).unwrap();
    assert_eq!(store_under_fence(&alice.host, &other_row).await.unwrap(), first);
    assert_eq!(stored_versions(&alice.host).len(), 1);
}

#[tokio::test]
async fn can_issue_refuses_no_offering_then_another_currency_then_allows() {
    let alice = person();
    stub_catalog(&alice.host, &[], 0);
    let err = issue::can_issue(&alice.host, CanIssueInput { currency: CURRENCY.into() })
        .await
        .unwrap_err();
    assert_eq!(error_code(&err), "no-active-offering");

    stub_catalog(&alice.host, &["USD"], 1);
    let err = issue::can_issue(&alice.host, CanIssueInput { currency: CURRENCY.into() })
        .await
        .unwrap_err();
    assert_eq!(error_code(&err), "currency-not-offered");

    stub_catalog(&alice.host, &["USD", CURRENCY], 2);
    let out =
        issue::can_issue(&alice.host, CanIssueInput { currency: CURRENCY.into() }).await.unwrap();
    assert!(out.ok);
}

#[tokio::test]
async fn an_offering_with_no_price_offers_no_currency() {
    let alice = person();
    // The catalog method answers the set; a quote-only offering adds no code.
    stub_catalog(&alice.host, &[], 1);
    let err = issue::can_issue(&alice.host, CanIssueInput { currency: CURRENCY.into() })
        .await
        .unwrap_err();
    assert_eq!(error_code(&err), "currency-not-offered");
}

#[tokio::test]
async fn the_issue_carries_the_derived_id_and_the_cause() {
    let alice = person();
    let holder = holder_did();
    let out = issue_to(&alice, &holder).await;
    let env = Envelope::from_json(&out.envelope).unwrap();
    let expected = Origin::Issued { agreement: AGREEMENT, commitment_id: COMMITMENT };
    let expected = syneroym_roym_core::eep::eep_id(&alice.master_did, &expected).unwrap();
    assert_eq!(env.payload["eep_id"], expected);
    assert_eq!(env.payload["cause"]["kind"], "issued");
    assert_eq!(env.payload["face_value_minor"], FACE);
    assert_eq!(env.payload["issuer_address"], alice.address());
    assert_eq!(env.payload["currency"], CURRENCY);
    assert_eq!(env.payload["transferable"], true);
    assert_eq!(env.payload["prior"], json!(null));
}
