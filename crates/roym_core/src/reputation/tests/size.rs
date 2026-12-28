//! The largest evidence record fits in one signed record. A record over the
//! payload limit cannot be signed, so these cases sign real records.

use syneroym_signed_record::{Envelope, MAX_PAYLOAD_BYTES};

use crate::{
    commitment_failure::FailureReason,
    deal::{CommitmentKind, MAX_COMMITMENTS, transition::CommitmentState},
    eep::{Cause, Origin, eep_id},
    presentation::{PRESENTATION_VERSION, Presentation, verify_presentation},
    reputation::proof,
    testing::deal::{DealFixture, EvidenceOptions},
    transaction::DealRole,
};

const EXCHANGE: &str = "did:key:zExchange";

/// Sixteen commitments of `kind`, given by each party in turn.
fn deal(kind: CommitmentKind) -> DealFixture {
    let owed: Vec<_> = (0..MAX_COMMITMENTS)
        .map(|n| {
            let giver = if n % 2 == 0 { DealRole::QuoteAuthor } else { DealRole::Counterparty };
            (giver, kind)
        })
        .collect();
    DealFixture::new(EXCHANGE, &owed)
}

fn confirmations(deal: &DealFixture) -> Vec<String> {
    (0..MAX_COMMITMENTS).map(|n| deal.confirm(n)).collect()
}

/// A version issued by the first eight commitments, whatever their kind.
fn versions(deal: &DealFixture) -> Vec<String> {
    (0..8)
        .map(|n| {
            let commitment_id = deal.commitment_id(n);
            let origin =
                Origin::Issued { agreement: &deal.agreement, commitment_id: &commitment_id };
            let id = eep_id(&deal.author.did, &origin).unwrap();
            let cause = Cause::Issued { agreement: deal.agreement.clone(), commitment_id };
            deal.eep_version_by(&deal.author, &deal.counterparty.did, cause, 1, &id)
        })
        .collect()
}

/// The payload size of the evidence record that the writer signs.
fn signed_size(deal: &DealFixture, records: Vec<String>, eep_records: Vec<String>) -> usize {
    let listed = (0..MAX_COMMITMENTS).map(|n| deal.commitment_id(n)).collect();
    let options = EvidenceOptions {
        records,
        eep_records,
        not_received: listed,
        supersedes: Some(deal.agreement.clone()),
    };
    let envelope = deal.evidence(DealRole::QuoteAuthor, options);
    serde_json::to_vec(&Envelope::from_json(&envelope).unwrap().payload).unwrap().len()
}

#[test]
fn a_full_evidence_record_fits_in_one_signed_record() {
    let deal = deal(CommitmentKind::Currency);
    let confirmed = confirmations(&deal);
    let mut records = vec![deal.snapshot(40, &deal.all(CommitmentState::Acknowledged))];
    records.extend(confirmed);

    let presentation = Presentation {
        presentation_version: PRESENTATION_VERSION,
        records: deal.halves().into_iter().chain(records.clone()).collect(),
        disclosures: Vec::new(),
    };
    let view = verify_presentation(&presentation, DealFixture::now()).expect("the records verify");
    assert_eq!(proof::check_proof(&view), Ok(()));

    let alone = signed_size(&deal, records.clone(), Vec::new());
    let with_versions = signed_size(&deal, records, versions(&deal));

    println!("evidence payload: {alone} bytes, with 8 EEP versions: {with_versions} bytes");
    assert!(with_versions < MAX_PAYLOAD_BYTES);
}

#[test]
fn a_full_evidence_record_with_failures_fits_without_eep_records() {
    let deal = deal(CommitmentKind::EepReturn);
    let mut records = vec![deal.snapshot(40, &deal.all(CommitmentState::Failed))];
    records.extend(confirmations(&deal));

    for failures in [1, 4, 16] {
        let mut with_failures = records.clone();
        with_failures.extend(
            (0..failures)
                .map(|n| deal.failure(n, deal.giver(n).other(), FailureReason::EepClaimed)),
        );
        let size = signed_size(&deal, with_failures, Vec::new());
        println!("evidence payload with {failures} failures: {size} bytes");
        assert!(size < MAX_PAYLOAD_BYTES, "{failures} failures");
    }
}
