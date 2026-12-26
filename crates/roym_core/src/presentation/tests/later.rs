//! The commitment failures and steps a presentation carries.

use serde_json::json;

use super::{
    extension::{slot_terms, with_extension},
    *,
};
use crate::{
    commitment_failure::{COMMITMENT_FAILURE_VERSION, CommitmentFailurePayload, FailureReason},
    deal::{CommitmentKind, DealTerms, ExtensionRef, ResourceKind, SettlementRole},
    record::{RECORD_COMMITMENT_FAILURE, RECORD_STEP},
    step::STEP_VERSION,
    testing::sd::{PlainStep, conceal_step},
};

const CONVERSATION: &str = "conv_music_deal_1234";

fn failure_payload(fix: &TestDealFixture, commitment_id: &str) -> CommitmentFailurePayload {
    CommitmentFailurePayload {
        agreement: fix.quote_record_id.clone(),
        conversation: CONVERSATION.to_string(),
        commitment_id: commitment_id.to_string(),
        reason: FailureReason::ReservationLost,
    }
}

fn failure(key: &Identity, payload: &CommitmentFailurePayload, issued_at: u64) -> String {
    sign_test_record(
        key,
        RECORD_COMMITMENT_FAILURE,
        COMMITMENT_FAILURE_VERSION,
        &payload.agreement,
        serde_json::to_value(payload).unwrap(),
        None,
        issued_at,
    )
}

/// The giver's step on `c1`, as the manifest of the scheduling extension
/// declares it.
fn started(fix: &TestDealFixture) -> PlainStep {
    PlainStep {
        agreement: fix.quote_record_id.clone(),
        conversation: CONVERSATION.to_string(),
        commitment_id: "c1".to_string(),
        counterparty_did: fix.counterparty_did.clone(),
        quote_author_did: fix.author_did.clone(),
        role: SettlementRole::Giver,
        extension: ExtensionRef { id: "scheduling".to_string(), version: 1 },
        step_type: "scheduling/started".to_string(),
        data: json!({}),
    }
}

/// The signed step and the disclosure of its hidden data.
fn step(key: &Identity, plain: PlainStep, issued_at: u64) -> (String, Vec<String>) {
    let agreement = plain.agreement.clone();
    let (payload, disclosures) = conceal_step(plain, issued_at);
    let envelope = sign_test_record(
        key,
        RECORD_STEP,
        STEP_VERSION,
        &agreement,
        serde_json::to_value(&payload).unwrap(),
        None,
        issued_at,
    );
    (envelope, disclosures)
}

/// The quote, both halves and `later`, with every field hidden.
fn presented(fix: &TestDealFixture, later: Vec<String>) -> Presentation {
    let mut records =
        vec![fix.quote_env.clone(), fix.author_half_env.clone(), fix.cp_half_env.clone()];
    records.extend(later);
    Presentation { presentation_version: 1, records, disclosures: Vec::new() }
}

fn code_of(fix: &TestDealFixture, later: Vec<String>) -> &'static str {
    verify_presentation(&presented(fix, later), 2_000).expect_err("refused").code()
}

fn snapshot(fix: &TestDealFixture, commitment_ids: &[&str]) -> String {
    let payload = AgreementProgressPayload {
        agreement: fix.quote_record_id.clone(),
        conversation: CONVERSATION.to_string(),
        counterparty_did: fix.counterparty_did.clone(),
        quote_author_did: fix.author_did.clone(),
        seq: 3,
        state: AgreementState::Cancelled,
        formed_as: FormedAs::Quote,
        state_reason: None,
        cancel_reason: Some(CancelReason::Other),
        commitments: commitment_ids
            .iter()
            .map(|id| CommitmentProgress {
                commitment_id: (*id).to_string(),
                state: CommitmentState::Failed,
                reason: None,
                claimed: None,
                halves: Vec::new(),
            })
            .collect(),
    };
    sign_test_record(
        &fix.author_key,
        RECORD_AGREEMENT_PROGRESS,
        AGREEMENT_PROGRESS_VERSION,
        &fix.quote_record_id,
        serde_json::to_value(&payload).unwrap(),
        None,
        1_400,
    )
}

#[test]
fn a_failure_and_two_steps_verify_and_show_in_the_view() {
    let fix = setup_test_deal(slot_terms());
    let lost = failure(&fix.author_key, &failure_payload(&fix, "c1"), 1_300);
    let (first, _) = step(&fix.author_key, started(&fix), 1_100);
    let (second, _) = step(&fix.author_key, started(&fix), 1_200);
    let records = vec![snapshot(&fix, &["c1", "c2"]), lost, first, second];

    let view = verify_presentation(&presented(&fix, records), 2_000).expect("verifies");

    let shown = view.snapshot.expect("snapshot");
    assert_eq!(
        (shown.seq, shown.state, shown.issued_at_secs),
        (3, AgreementState::Cancelled, 1_400)
    );
    assert_eq!(view.failures.len(), 1);
    assert_eq!(view.failures[0].commitment_id, "c1");
    assert_eq!(view.failures[0].reason, FailureReason::ReservationLost);
    assert_eq!(view.failures[0].issuer, fix.author_did);
    assert_eq!(view.failures[0].issued_at_secs, 1_300);
    let steps: Vec<_> = view.steps.iter().map(|s| (s.issued_at_secs, s.role)).collect();
    assert_eq!(steps, vec![(1_100, SettlementRole::Giver), (1_200, SettlementRole::Giver)]);
    assert_eq!(view.steps[0].step_type, "scheduling/started");
    assert_eq!(view.records.len(), 7);
}

/// The terms of a deal in which `c1` gives an EEP back to its issuer.
fn eep_return_terms() -> DealTerms {
    let mut terms = sample_two_commitment_terms();
    let c1 = &mut terms.commitments[0];
    c1.resource_kind = ResourceKind::Eep;
    c1.kind = CommitmentKind::EepReturn;
    c1.window = None;
    c1.eep = Some(json!({
        "eep_id": "eep_1",
        "version": 1,
        "eep_record": "rec_1",
        "face_value_minor": c1.declared_value_minor,
    }));
    terms
}

#[test]
fn the_receiver_of_an_eep_return_signs_its_failure() {
    let fix = setup_test_deal(eep_return_terms());
    let mut claimed = failure_payload(&fix, "c1");
    claimed.reason = FailureReason::EepClaimed;

    let by_receiver = failure(&fix.cp_key, &claimed, 1_300);
    let view = verify_presentation(&presented(&fix, vec![by_receiver]), 2_000).expect("verifies");
    assert_eq!(view.failures[0].issuer, fix.counterparty_did);
    assert_eq!(view.failures[0].reason, FailureReason::EepClaimed);

    let by_giver = failure(&fix.author_key, &claimed, 1_300);
    assert_eq!(code_of(&fix, vec![by_giver]), "party-mismatch");
}

#[test]
fn a_failure_that_does_not_fit_the_deal_is_refused() {
    let fix = setup_test_deal(slot_terms());
    let signed = |change: fn(&mut CommitmentFailurePayload)| {
        let mut payload = failure_payload(&fix, "c1");
        change(&mut payload);
        failure(&fix.author_key, &payload, 1_300)
    };
    let cases = [
        ("another deal", signed(|p| p.agreement = "rec_other".to_string()), "multiple-deals"),
        ("another conversation", signed(|p| p.conversation = "conv_x".into()), "multiple-deals"),
        ("unknown commitment", signed(|p| p.commitment_id = "c9".into()), "commitment-mismatch"),
        ("nothing held", signed(|p| p.commitment_id = "c2".into()), "commitment-mismatch"),
        ("wrong reason", signed(|p| p.reason = FailureReason::EepClaimed), "commitment-mismatch"),
        (
            "wrong signer",
            failure(&fix.cp_key, &failure_payload(&fix, "c1"), 1_300),
            "party-mismatch",
        ),
    ];

    for (name, record, code) in cases {
        assert_eq!(code_of(&fix, vec![record]), code, "{name}");
    }
    let first = failure(&fix.author_key, &failure_payload(&fix, "c1"), 1_300);
    let second = failure(&fix.author_key, &failure_payload(&fix, "c1"), 1_301);
    assert_eq!(code_of(&fix, vec![first, second]), "duplicate-record");
}

#[test]
fn a_step_that_does_not_fit_the_deal_is_refused() {
    let fix = setup_test_deal(slot_terms());
    let stranger = substrate::derive_did_key(&Identity::generate().unwrap().public_key());
    let signed = |key: &Identity, change: &dyn Fn(&mut PlainStep)| {
        let mut plain = started(&fix);
        change(&mut plain);
        step(key, plain, 1_100).0
    };
    let author = &fix.author_key;
    let cases = [
        ("another deal", signed(author, &|p| p.agreement = "rec_other".into()), "multiple-deals"),
        (
            "another conversation",
            signed(author, &|p| p.conversation = "conv_x".into()),
            "multiple-deals",
        ),
        (
            "unknown commitment",
            signed(author, &|p| p.commitment_id = "c9".into()),
            "commitment-mismatch",
        ),
        (
            "other party DID",
            signed(author, &|p| p.counterparty_did.clone_from(&stranger)),
            "party-mismatch",
        ),
        ("signer not the giver", signed(&fix.cp_key, &|_| {}), "party-mismatch"),
        (
            "role the step does not allow",
            signed(&fix.cp_key, &|p| p.role = SettlementRole::Receiver),
            "commitment-mismatch",
        ),
        (
            "other extension",
            signed(author, &|p| {
                p.extension.id = "one-shot".into();
                p.step_type = "one-shot/started".into();
            }),
            "commitment-mismatch",
        ),
        (
            "unknown step type",
            signed(author, &|p| p.step_type = "scheduling/finished".into()),
            "commitment-mismatch",
        ),
    ];

    for (name, record, code) in cases {
        assert_eq!(code_of(&fix, vec![record]), code, "{name}");
    }
    let (once, _) = step(author, started(&fix), 1_100);
    assert_eq!(code_of(&fix, vec![once.clone(), once]), "duplicate-record");
}

#[test]
fn an_unknown_extension_is_verified_but_not_checked() {
    let fix = setup_test_deal(with_extension("mystery", "mystery/thing@1", json!({})));
    let lost = failure(&fix.author_key, &failure_payload(&fix, "c1"), 1_300);
    let mut plain = started(&fix);
    plain.extension.id = "mystery".to_string();
    plain.step_type = "mystery/done".to_string();
    let (done, _) = step(&fix.author_key, plain, 1_100);

    let view = verify_presentation(&presented(&fix, vec![lost, done]), 2_000).expect("verifies");

    let step_line = format!("step[{}].extension_not_known", view.steps[0].record_id);
    assert!(view.not_checked.contains(&step_line), "{:?}", view.not_checked);
    assert!(
        view.not_checked.contains(&"commitment_failure[c1].extension_not_known".to_string()),
        "{:?}",
        view.not_checked
    );
}

#[test]
fn a_disclosure_of_step_data_is_refused() {
    let fix = setup_test_deal(slot_terms());
    let (done, disclosures) = step(&fix.author_key, started(&fix), 1_100);
    let mut presentation = presented(&fix, vec![done]);
    presentation.disclosures = disclosures;

    verify_presentation(&presentation, 2_000).expect_err("step data stays hidden");
}

#[test]
fn a_snapshot_that_lists_a_commitment_twice_is_refused() {
    let fix = setup_test_deal(slot_terms());

    assert_eq!(code_of(&fix, vec![snapshot(&fix, &["c1", "c1"])]), "commitment-mismatch");
}
