//! Signed deals and the checks of an evidence record, for the record tests.

use serde_json::Value;
use syneroym_signed_record::{Envelope, RecordDraft};

use crate::{
    deal::CommitmentKind,
    presentation::PresentationView,
    reputation::{check, error::CheckError},
    testing::deal::{DealFixture, EvidenceOptions, Party},
    transaction::DealRole,
};

pub(super) const EXCHANGE: &str = "did:key:zExchange";

/// `c1` issues an EEP from the writer, `c2` gives it back, `c3` is work of the
/// counterparty.
pub(super) fn eep_deal() -> DealFixture {
    DealFixture::new(
        EXCHANGE,
        &[
            (DealRole::QuoteAuthor, CommitmentKind::EepIssue),
            (DealRole::Counterparty, CommitmentKind::EepReturn),
            (DealRole::Counterparty, CommitmentKind::Fulfilment),
        ],
    )
}

/// One piece of work from each party.
pub(super) fn work_deal() -> DealFixture {
    DealFixture::new(
        EXCHANGE,
        &[
            (DealRole::QuoteAuthor, CommitmentKind::Fulfilment),
            (DealRole::Counterparty, CommitmentKind::Fulfilment),
        ],
    )
}

/// Signs the record again as `signer`, after `change` edits its payload.
pub(super) fn resign(signer: &Party, envelope: &str, change: impl FnOnce(&mut Value)) -> String {
    let parsed = Envelope::from_json(envelope).unwrap();
    let mut payload = parsed.payload.clone();
    change(&mut payload);
    signer.sign_draft(RecordDraft {
        version: parsed.version,
        record_type: parsed.record_type,
        subject: parsed.subject,
        payload,
        expires_at_secs: parsed.expires_at_secs,
        supersedes: parsed.supersedes,
    })
}

/// Every check of an evidence record that needs no store, in the order a home
/// exchange runs them.
pub(super) fn check_all(envelope: &str, now: u64) -> Result<PresentationView, CheckError> {
    let opened = check::open_evidence(envelope, now)?;
    let view = check::check_deal(&opened, EXCHANGE, now)?;
    check::check_contents(&opened, &view, now, now)?;
    Ok(view)
}

/// The code of the refusal of a record that the writer publishes.
pub(super) fn code_of(deal: &DealFixture, options: EvidenceOptions) -> &'static str {
    let envelope = deal.evidence(DealRole::QuoteAuthor, options);
    check_all(&envelope, DealFixture::now()).expect_err("refused").code()
}
