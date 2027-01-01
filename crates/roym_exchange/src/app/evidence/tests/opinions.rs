//! What an exchange takes, keeps and shows of the opinions of a deal.

mod closing;
mod crash;
mod read;
mod remove;
mod reveal;
mod sealed;
mod windows;
mod write;

use syneroym_roym_core::{
    deal::transition::CommitmentState,
    method::exchange::reputation::{EvidenceInput, EvidenceOutput},
    testing::deal::{DealFixture, OpinionOptions, record_id_of},
    transaction::DealRole,
};

use super::support::Exchange;
use crate::app::evidence::read as public;

pub(super) const DAY: u64 = 24 * 60 * 60;

/// The public page as the exchange gives it at `now`.
async fn read_at(exchange: &Exchange, input: EvidenceInput, now: u64) -> EvidenceOutput {
    public::evidence_at(&exchange.host, input, now).await.expect("a page")
}

/// An opinion that shows the two receipt halves only.
fn opinion(deal: &DealFixture, author: DealRole, rating: Option<u8>) -> String {
    deal.opinion(author, OpinionOptions { rating, ..OpinionOptions::default() })
}

/// An opinion that also shows the report that the work ended.
pub(super) fn with_end(deal: &DealFixture, author: DealRole, rating: Option<u8>) -> String {
    let records = vec![deal.snapshot(2, &deal.all(CommitmentState::Fulfilled))];
    deal.opinion(author, OpinionOptions { rating, records, ..OpinionOptions::default() })
}

/// A new version of `old`.
pub(super) fn replacing(
    deal: &DealFixture,
    author: DealRole,
    rating: Option<u8>,
    old: &str,
) -> String {
    let options = OpinionOptions {
        rating,
        text: "on second thought".to_string(),
        supersedes: Some(record_id_of(old)),
        ..OpinionOptions::default()
    };
    deal.opinion(author, options)
}
