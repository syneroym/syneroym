use super::*;
use crate::{
    commitment_failure::FailureReason,
    deal::{
        Commitment, DealTerms, LocalText,
        transition::{CommitmentState as State, TRACK_WINDOW_SECS},
    },
    eep::{
        Cause, EepPayload, EepStatus,
        resolve::{self, Resolution},
    },
    lang::LangTag,
    presentation::FailureView,
    progress::CommitmentProgress,
    record::{RECORD_PAYMENT_ACKNOWLEDGEMENT, RECORD_PAYMENT_REQUEST},
    reputation::{
        not_received::{NotReceivedInput, check_not_received},
        proof::ProofError,
    },
};

const ALL_STATES: [State; 13] = [
    State::Promised,
    State::PaymentRequested,
    State::Claimed,
    State::Endorsed,
    State::EndedUnconfirmed,
    State::Fulfilled,
    State::Acknowledged,
    State::Issued,
    State::Reissued,
    State::Refused,
    State::Cancelled,
    State::Failed,
    State::Closed,
];

const IN_TIME: u64 = FORMED_AT + TRACK_WINDOW_SECS;
const OVERDUE: u64 = IN_TIME + 1;

fn check(
    view: &PresentationView,
    versions: &[EepPayload],
    publisher: &str,
    received_at_secs: u64,
    commitment_id: &str,
) -> Result<(), ProofError> {
    let input = NotReceivedInput {
        view,
        eep_versions: versions,
        publisher_did: publisher,
        received_at_secs,
    };
    check_not_received(&input, commitment_id)
}

/// The rule of one state, for a publisher that did not confirm.
fn expected(state: Option<State>, publisher_is_writer: bool, giver_half: bool, late: bool) -> bool {
    match state {
        Some(State::Claimed | State::EndedUnconfirmed) => true,
        Some(
            State::Fulfilled
            | State::Acknowledged
            | State::Issued
            | State::Reissued
            | State::Cancelled
            | State::Failed
            | State::Refused,
        ) => !publisher_is_writer,
        Some(State::Promised | State::PaymentRequested | State::Endorsed) | None => {
            giver_half || late
        }
        Some(State::Closed | State::Reinstated) => false,
    }
}

#[test]
fn each_state_has_its_rule_for_both_publishers() {
    let states = ALL_STATES.iter().copied().chain([State::Reinstated]).map(Some).chain([None]);
    for state in states {
        for publisher_is_writer in [true, false] {
            for giver_half in [true, false] {
                for late in [true, false] {
                    let mut view = state.map_or_else(formed_view, view_with_snapshot);
                    // `c2` is what the writer receives, `c1` what the other
                    // party receives.
                    let (publisher, subject, id) = if publisher_is_writer {
                        (AUTHOR, COUNTERPARTY, "c2")
                    } else {
                        (COUNTERPARTY, AUTHOR, "c1")
                    };
                    if giver_half {
                        let kind = RECORD_FULFILMENT_RECEIPT;
                        add_half(&mut view, kind, id, subject, SettlementRole::Giver);
                    }
                    let at = if late { OVERDUE } else { IN_TIME };
                    let accepted = check(&view, &[], publisher, at, id).is_ok();
                    assert_eq!(
                        accepted,
                        expected(state, publisher_is_writer, giver_half, late),
                        "{state:?} writer={publisher_is_writer} half={giver_half} late={late}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_party_cannot_list_what_it_gives_and_a_stranger_cannot_list_anything() {
    let view = view_with_snapshot(State::Claimed);
    let refused = Err(ProofError::NotReceivedInvalid);

    assert_eq!(check(&view, &[], AUTHOR, OVERDUE, "c1"), refused);
    assert_eq!(check(&view, &[], COUNTERPARTY, OVERDUE, "c2"), refused);
    assert_eq!(check(&view, &[], "did:key:zStranger", OVERDUE, "c1"), refused);
    assert_eq!(check(&view, &[], COUNTERPARTY, OVERDUE, "c9"), refused);
}

fn version(issuer_did: &str, cause: Cause) -> EepPayload {
    EepPayload {
        eep_id: "eep_1".to_string(),
        version: 1,
        prior: None,
        status: EepStatus::Live,
        issuer_did: issuer_did.to_string(),
        holder_did: COUNTERPARTY.to_string(),
        issuer_address: "did:key:zAddress".to_string(),
        currency: "INR".to_string(),
        face_value_minor: 100,
        expires_at_secs: 100_000_000,
        transferable: false,
        home_exchange: None,
        cause,
    }
}

fn issued(issuer_did: &str, agreement: &str, commitment_id: &str) -> EepPayload {
    let cause = Cause::Issued {
        agreement: agreement.to_string(),
        commitment_id: commitment_id.to_string(),
    };
    version(issuer_did, cause)
}

#[test]
fn the_publishers_own_confirmation_refuses_every_state() {
    for state in ALL_STATES.iter().copied().chain([State::Reinstated]) {
        let mut view = view_with_snapshot(state);
        add_fulfilment(&mut view, COUNTERPARTY, SettlementRole::Receiver);
        assert!(check(&view, &[], COUNTERPARTY, OVERDUE, "c1").is_err(), "{state:?}");

        let own = issued(COUNTERPARTY, AGREEMENT, "c1");
        let view = view_with_snapshot(state);
        assert!(check(&view, &[own], COUNTERPARTY, OVERDUE, "c1").is_err(), "{state:?}");
    }
}

fn failed_by(state: State, signer: &str) -> PresentationView {
    let mut view = view_with_snapshot(state);
    view.failures.push(FailureView {
        record_id: "rec_failure".to_string(),
        issuer: signer.to_string(),
        commitment_id: "c1".to_string(),
        reason: FailureReason::EepClaimed,
        issued_at_secs: 2_900,
    });
    view
}

/// The receiver signs the failure of a return. A snapshot of another state
/// does not remove that signature.
#[test]
fn the_publishers_own_failure_refuses_every_state() {
    for state in ALL_STATES.iter().copied().chain([State::Reinstated]) {
        let own = failed_by(state, COUNTERPARTY);
        assert!(check(&own, &[], COUNTERPARTY, OVERDUE, "c1").is_err(), "{state:?}");
    }
    let theirs = failed_by(State::Failed, AUTHOR);
    assert_eq!(check(&theirs, &[], COUNTERPARTY, OVERDUE, "c1"), Ok(()));
}

#[test]
fn a_version_of_the_other_party_blocks_only_a_settled_state() {
    let theirs = [issued(AUTHOR, AGREEMENT, "c1")];
    for state in ALL_STATES.iter().copied() {
        let view = view_with_snapshot(state);
        let settled = matches!(
            state,
            State::Fulfilled | State::Acknowledged | State::Issued | State::Reissued
        );
        let without = check(&view, &[], COUNTERPARTY, OVERDUE, "c1");
        let with = check(&view, &theirs, COUNTERPARTY, OVERDUE, "c1");
        if settled {
            assert!(without.is_ok() && with.is_err(), "{state:?}");
        } else {
            assert_eq!(with, without, "{state:?}");
        }
    }
}

#[test]
fn a_version_that_names_another_commitment_does_not_count() {
    let view = view_with_snapshot(State::Issued);
    let others = [
        issued(AUTHOR, "rec_other", "c1"),
        issued(AUTHOR, AGREEMENT, "c2"),
        version(
            AUTHOR,
            Cause::Split {
                request: "rec_request".to_string(),
                parts: Vec::new(),
                endorsement: None,
            },
        ),
    ];

    assert_eq!(check(&view, &others, COUNTERPARTY, OVERDUE, "c1"), Ok(()));
}

#[test]
fn a_payment_request_is_not_a_confirmation() {
    let mut view = view_with_snapshot(State::PaymentRequested);
    add_half(&mut view, RECORD_PAYMENT_REQUEST, "c1", COUNTERPARTY, SettlementRole::Receiver);
    assert_eq!(check(&view, &[], COUNTERPARTY, OVERDUE, "c1"), Ok(()));

    add_half(
        &mut view,
        RECORD_PAYMENT_ACKNOWLEDGEMENT,
        "c1",
        COUNTERPARTY,
        SettlementRole::Receiver,
    );
    assert!(check(&view, &[], COUNTERPARTY, OVERDUE, "c1").is_err());
}

fn owed(id: &str, giver: DealRole, kind: CommitmentKind) -> Commitment {
    Commitment {
        commitment_id: id.to_string(),
        giver,
        resource_kind: ResourceKind::GoodsOrService,
        kind,
        extension: None,
        after: vec![],
        description: LocalText::plain(LangTag::parse("en").unwrap(), "work"),
        declared_value_minor: 100,
        details: None,
        window: None,
        location: None,
        payee: None,
        payment_methods: None,
        tax_minor: None,
        fees_minor: None,
        eep: None,
    }
}

/// Listing a delivery as not received is a statement. It does not change what
/// the issuer does with the returned EEP.
#[test]
fn a_claimed_unconfirmed_delivery_can_be_listed_and_still_closes_the_eep() {
    let mut view = view_with_snapshot(State::EndedUnconfirmed);
    view.commitments[0].claimed = Some(true);
    assert_eq!(check(&view, &[], COUNTERPARTY, OVERDUE, "c1"), Ok(()));

    let text = LocalText::plain(LangTag::parse("en").unwrap(), "terms");
    let terms = DealTerms {
        currency: "INR".to_string(),
        quote_expires_at_secs: 10_000,
        home_exchange: None,
        category: None,
        commitments: vec![
            owed("c1", DealRole::QuoteAuthor, CommitmentKind::Fulfilment),
            owed("r1", DealRole::Counterparty, CommitmentKind::EepReturn),
        ],
        intent_id: None,
        scope: text.clone(),
        cancellation_terms: text.clone(),
        refund_terms: text.clone(),
        dispute_path: text,
    };
    let progress = [CommitmentProgress {
        commitment_id: "c1".to_string(),
        state: State::EndedUnconfirmed,
        reason: None,
        claimed: Some(true),
        halves: Vec::new(),
    }];

    let result = resolve::resolve(&terms, DealRole::QuoteAuthor, &progress, false, |_| true);

    assert_eq!(result, Resolution::Close);
}
