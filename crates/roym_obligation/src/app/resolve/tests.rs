//! `obligation.resolve-return` and `obligation.receive` above version 1.

use syneroym_roym_core::{
    clock,
    eep::{
        self, Cause, EepStatus,
        log::{EepLogEntry, EepLogEvent},
    },
    method::obligation::{ReceiveInput, ResolveReturnInput, ReturnOutcome},
    paging,
    record::Envelope,
};

use crate::app::{
    claim, issue, receive, records, resolve,
    store::{self, EEP_LOG, EEPS, HELD, HeldRow, VersionRow, held_key, version_key},
    tests::{
        AGREEMENT, COMMITMENT, Person, claim_input_for, error_code, holder_did, issue_input,
        issue_to, person,
    },
};

fn resolve_input(outcome: ReturnOutcome, found_card: Option<String>) -> ResolveReturnInput {
    ResolveReturnInput {
        agreement: AGREEMENT.to_string(),
        commitment_id: COMMITMENT.to_string(),
        outcome,
        found_card,
    }
}

fn returned(commitment_id: &str) -> Cause {
    Cause::Returned { agreement: AGREEMENT.to_string(), commitment_id: commitment_id.to_string() }
}

async fn claim_and_confirm(alice: &Person, envelope: &str) -> u32 {
    let now = clock::now_secs();
    let input = claim_input_for(AGREEMENT, COMMITMENT, envelope, now + 1_000);
    claim::claim(&alice.host, input.clone()).await.unwrap();
    claim::claim_confirm(&alice.host, input).await.unwrap().round
}

#[tokio::test]
async fn resolve_return_signs_once_and_repeats_the_stored_version() {
    let alice = person();
    let bob = holder_did();
    let issued = issue_to(&alice, &bob).await;
    claim_and_confirm(&alice, &issued.envelope).await;

    let started = clock::now_secs();
    let before = alice.signs();
    let out = resolve::resolve_return(&alice.host, resolve_input(ReturnOutcome::Close, None))
        .await
        .unwrap();
    assert_eq!(alice.signs(), before + 1);

    let v1 = Envelope::from_json(&issued.envelope).unwrap();
    let v2 = Envelope::from_json(&out.envelope).unwrap();
    let p2 = eep::parse_payload(&v2.payload).unwrap();
    assert_eq!(p2.version, 2);
    assert_eq!(p2.status, EepStatus::Closed);
    assert_eq!(p2.prior.as_deref(), Some(v1.record_id().unwrap().as_str()));
    assert_eq!(p2.cause, returned(COMMITMENT));
    assert!(p2.expires_at_secs >= started + eep::RESOLVED_VERSION_MIN_LIFE_SECS);

    let again = resolve::resolve_return(&alice.host, resolve_input(ReturnOutcome::Close, None))
        .await
        .unwrap();
    assert_eq!(again.envelope, out.envelope);
    assert_eq!(alice.signs(), before + 1, "a repeat signs nothing");

    let err = resolve::resolve_return(&alice.host, resolve_input(ReturnOutcome::Reinstate, None))
        .await
        .unwrap_err();
    assert_eq!(error_code(&err), "version-superseded");
}

#[tokio::test]
async fn resolve_return_uses_the_later_expiry_for_a_close_and_a_reinstatement() {
    for outcome in [ReturnOutcome::Close, ReturnOutcome::Reinstate] {
        let alice = person();
        let bob = holder_did();
        let issued = issue_to(&alice, &bob).await;
        claim_and_confirm(&alice, &issued.envelope).await;

        let v1 = Envelope::from_json(&issued.envelope).unwrap();
        let p1 = eep::parse_payload(&v1.payload).unwrap();
        let after = p1.expires_at_secs + 10;
        let out = resolve::resolve_return_at(&alice.host, resolve_input(outcome, None), after)
            .await
            .unwrap();
        let v2 = Envelope::from_json(&out.envelope).unwrap();
        let p2 = eep::parse_payload(&v2.payload).unwrap();
        assert_eq!(p2.version, 2);
        assert_eq!(
            p2.expires_at_secs,
            after + eep::RESOLVED_VERSION_MIN_LIFE_SECS,
            "the expiry is max(original, now + 30 days)"
        );
        assert!(
            p2.expires_at_secs >= p1.expires_at_secs,
            "the later expiry is never earlier than the returned version's"
        );
        let (verified, _) = records::verify_eep(&alice.host, &out.envelope, after).await.unwrap();
        assert!(eep::check_return_version(&verified, &facts_for(&p1, &v1)).is_ok());
    }
}

fn facts_for(prior: &eep::EepPayload, envelope: &Envelope) -> eep::ReturnFacts {
    eep::ReturnFacts {
        agreement: AGREEMENT.to_string(),
        commitment_id: COMMITMENT.to_string(),
        eep_id: prior.eep_id.clone(),
        prior: envelope.record_id().unwrap(),
        version: prior.version + 1,
        issuer_did: prior.issuer_did.clone(),
        holder_did: prior.holder_did.clone(),
    }
}

#[tokio::test]
async fn resolve_return_stores_a_found_card_and_signs_nothing() {
    let alice = person();
    let bob = holder_did();
    let issued = issue_to(&alice, &bob).await;
    claim_and_confirm(&alice, &issued.envelope).await;

    let v1 = Envelope::from_json(&issued.envelope).unwrap();
    let p1 = eep::parse_payload(&v1.payload).unwrap();
    let card = records::sign_next_version(
        &alice.host,
        &p1,
        &v1.record_id().unwrap(),
        EepStatus::Closed,
        returned(COMMITMENT),
        p1.expires_at_secs,
    )
    .await
    .unwrap();

    let before = alice.signs();
    let out = resolve::resolve_return(
        &alice.host,
        resolve_input(ReturnOutcome::Close, Some(card.clone())),
    )
    .await
    .unwrap();
    assert_eq!(alice.signs(), before, "the found card is stored, not signed again");
    assert_eq!(out.envelope, card);
    assert!(
        store::get_row::<_, VersionRow>(&alice.host, EEPS, &version_key(&p1.eep_id, 2))
            .await
            .unwrap()
            .is_some()
    );
}

#[tokio::test]
async fn resolve_return_accepts_a_found_card_of_either_outcome() {
    let alice = person();
    let bob = holder_did();
    let issued = issue_to(&alice, &bob).await;
    claim_and_confirm(&alice, &issued.envelope).await;

    let v1 = Envelope::from_json(&issued.envelope).unwrap();
    let p1 = eep::parse_payload(&v1.payload).unwrap();
    let card = records::sign_next_version(
        &alice.host,
        &p1,
        &v1.record_id().unwrap(),
        EepStatus::Live,
        Cause::Reinstated {
            agreement: AGREEMENT.to_string(),
            commitment_id: COMMITMENT.to_string(),
        },
        p1.expires_at_secs + eep::RESOLVED_VERSION_MIN_LIFE_SECS,
    )
    .await
    .unwrap();

    let before = alice.signs();
    let out = resolve::resolve_return(
        &alice.host,
        resolve_input(ReturnOutcome::Close, Some(card.clone())),
    )
    .await
    .unwrap();
    assert_eq!(alice.signs(), before);
    assert_eq!(out.envelope, card);
}

#[tokio::test]
async fn resolve_return_needs_a_confirmed_round() {
    let alice = person();
    let bob = holder_did();
    let issued = issue_to(&alice, &bob).await;
    let now = clock::now_secs();
    let input = claim_input_for(AGREEMENT, COMMITMENT, &issued.envelope, now + 1_000);
    claim::claim(&alice.host, input).await.unwrap();

    let err = resolve::resolve_return(&alice.host, resolve_input(ReturnOutcome::Close, None))
        .await
        .unwrap_err();
    assert_eq!(error_code(&err), "claim-not-held");
}

async fn issue_to_commitment(alice: &Person, holder: &str, commitment_id: &str) -> String {
    alice.use_service_id();
    let mut input = issue_input(holder);
    input.commitment_id = commitment_id.to_string();
    issue::issue(&alice.host, input).await.unwrap().envelope
}

#[tokio::test]
async fn receive_of_a_later_version_needs_the_held_prior_and_a_matching_chain() {
    let alice = person();
    let bob = person();
    let issued = issue_to(&alice, &bob.master_did).await;
    receive::receive(&bob.host, ReceiveInput { envelope: issued.envelope.clone() }).await.unwrap();

    let v1 = Envelope::from_json(&issued.envelope).unwrap();
    let p1 = eep::parse_payload(&v1.payload).unwrap();
    let good = records::sign_next_version(
        &alice.host,
        &p1,
        &v1.record_id().unwrap(),
        EepStatus::Closed,
        returned(COMMITMENT),
        p1.expires_at_secs,
    )
    .await
    .unwrap();

    // A broken chain: the prior row exists but the version names another one.
    let broken = records::sign_next_version(
        &alice.host,
        &p1,
        "rec_not_the_prior",
        EepStatus::Closed,
        returned(COMMITMENT),
        p1.expires_at_secs,
    )
    .await
    .unwrap();
    let err = receive::receive(&bob.host, ReceiveInput { envelope: broken }).await.unwrap_err();
    assert_eq!(error_code(&err), "eep-terms-mismatch");
    assert!(
        store::get_row::<_, HeldRow>(&bob.host, HELD, &held_key(&p1.eep_id, 2))
            .await
            .unwrap()
            .is_none()
    );

    receive::receive(&bob.host, ReceiveInput { envelope: good }).await.unwrap();
    assert!(
        store::get_row::<_, HeldRow>(&bob.host, HELD, &held_key(&p1.eep_id, 2))
            .await
            .unwrap()
            .is_some()
    );

    // No held prior at all: the version is refused and nothing is stored.
    let carol = person();
    let carol_v1 = issue_to_commitment(&alice, &carol.master_did, "c2").await;
    let c1 = Envelope::from_json(&carol_v1).unwrap();
    let cp1 = eep::parse_payload(&c1.payload).unwrap();
    let carol_v2 = records::sign_next_version(
        &alice.host,
        &cp1,
        &c1.record_id().unwrap(),
        EepStatus::Closed,
        Cause::Returned { agreement: AGREEMENT.to_string(), commitment_id: "c2".to_string() },
        cp1.expires_at_secs,
    )
    .await
    .unwrap();
    let err = receive::receive(&carol.host, ReceiveInput { envelope: carol_v2 }).await.unwrap_err();
    assert_eq!(error_code(&err), "eep-terms-mismatch");
    assert!(
        store::get_row::<_, HeldRow>(&carol.host, HELD, &held_key(&cp1.eep_id, 2))
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn a_superseded_return_logs_one_conflict() {
    let alice = person();
    let bob = holder_did();
    let issued = issue_to(&alice, &bob).await;
    claim_and_confirm(&alice, &issued.envelope).await;

    resolve::resolve_return(&alice.host, resolve_input(ReturnOutcome::Close, None)).await.unwrap();

    for _ in 0..2 {
        let err =
            resolve::resolve_return(&alice.host, resolve_input(ReturnOutcome::Reinstate, None))
                .await
                .unwrap_err();
        assert_eq!(error_code(&err), "version-superseded");
    }

    let entries: Vec<EepLogEntry> = paging::query_all(&alice.host, EEP_LOG, None).await.unwrap();
    let conflicts: Vec<&EepLogEntry> =
        entries.iter().filter(|e| e.event == EepLogEvent::EepConflict).collect();
    assert_eq!(conflicts.len(), 1);
    assert_eq!(conflicts[0].version, 2);
    assert_eq!(conflicts[0].agreement.as_deref(), Some(AGREEMENT));
}
