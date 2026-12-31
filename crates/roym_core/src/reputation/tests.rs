//! A verified view built by hand, so that each rule sees exactly the facts a
//! case names. The verifier itself is tested with signed records elsewhere.

use serde_json::Value;

use crate::{
    deal::{CommitmentKind, ResourceKind, SettlementRole, transition::CommitmentState},
    presentation::{
        CommitmentOutcome, DealHeader, PresentationView, RecordCheck, SettlementView, SnapshotView,
        WriterCheck,
    },
    progress::AgreementState,
    record::{RECORD_AGREEMENT_RECEIPT, RECORD_FULFILMENT_RECEIPT},
    transaction::DealRole,
};

mod closing;
mod contact;
mod eep_records;
mod evidence;
mod not_received;
mod opinion;
mod proof;
mod responses;
mod show;
mod size;
mod support;
mod windows;

const AUTHOR: &str = "did:key:zAuthor";
const COUNTERPARTY: &str = "did:key:zCounterparty";
const AGREEMENT: &str = "rec_agreement";
/// The later receipt half was signed at this time.
const FORMED_AT: u64 = 2_000;

fn record(record_type: &str, record_id: &str, issuer: &str, issued_at_secs: u64) -> RecordCheck {
    RecordCheck {
        record_type: record_type.to_string(),
        record_id: record_id.to_string(),
        issuer: issuer.to_string(),
        issued_at_secs,
        verified: true,
        revocation_status: None,
    }
}

fn commitment(id: &str, giver: DealRole, state: Option<CommitmentState>) -> CommitmentOutcome {
    CommitmentOutcome {
        id: id.to_string(),
        giver,
        resource_kind: ResourceKind::GoodsOrService,
        kind: CommitmentKind::Fulfilment,
        extension: None,
        state,
        reason: None,
        claimed: None,
    }
}

/// Both receipt halves, no snapshot, and two commitments: `c1` from the quote
/// author and `c2` from the counterparty.
fn formed_view() -> PresentationView {
    PresentationView {
        deal: DealHeader {
            quote_id: None,
            agreement: AGREEMENT.to_string(),
            quote_author_did: AUTHOR.to_string(),
            counterparty_did: COUNTERPARTY.to_string(),
            currency: "INR".to_string(),
            quote_expires_at_secs: 10_000,
            quote_checked: false,
            quote_expired: false,
            formed_as: None,
        },
        records: vec![
            record(RECORD_AGREEMENT_RECEIPT, "rec_half_author", AUTHOR, FORMED_AT - 10),
            record(RECORD_AGREEMENT_RECEIPT, "rec_half_cp", COUNTERPARTY, FORMED_AT),
        ],
        terms: Value::Null,
        hidden: Vec::new(),
        commitments: vec![
            commitment("c1", DealRole::QuoteAuthor, None),
            commitment("c2", DealRole::Counterparty, None),
        ],
        settlement: Vec::new(),
        snapshot: None,
        failures: Vec::new(),
        steps: Vec::new(),
        writer: WriterCheck::NoSnapshot,
        not_checked: Vec::new(),
    }
}

/// [`formed_view`] with a snapshot of the writer that gives both commitments
/// `state`.
fn view_with_snapshot(state: CommitmentState) -> PresentationView {
    let mut view = formed_view();
    view.snapshot = Some(SnapshotView {
        record_id: "rec_snapshot".to_string(),
        seq: 2,
        state: AgreementState::Agreed,
        issued_at_secs: 3_000,
    });
    view.writer = WriterCheck::Checked;
    for c in &mut view.commitments {
        c.state = Some(state);
    }
    view
}

/// Adds a signed settlement record of `commitment_id`.
fn add_half(
    view: &mut PresentationView,
    record_type: &str,
    commitment_id: &str,
    issuer: &str,
    role: SettlementRole,
) {
    let record_id = format!("rec_{commitment_id}_{}", view.settlement.len());
    view.records.push(record(record_type, &record_id, issuer, 2_500));
    view.settlement.push(SettlementView {
        record_id,
        issuer: issuer.to_string(),
        commitment_id: commitment_id.to_string(),
        role,
        supersedes: None,
        observed_at_secs: None,
        shown: Value::Null,
        hidden: Vec::new(),
    });
}

fn add_fulfilment(view: &mut PresentationView, issuer: &str, role: SettlementRole) {
    add_half(view, RECORD_FULFILMENT_RECEIPT, "c1", issuer, role);
}
