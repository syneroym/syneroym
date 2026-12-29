//! What an exchange takes, keeps and shows of the opinions of a deal.

mod closing;
mod crash;
mod reveal;
mod windows;
mod write;

use syneroym_roym_core::{
    deal::transition::CommitmentState,
    testing::deal::{DealFixture, OpinionOptions, record_id_of},
    transaction::DealRole,
};

pub(super) const DAY: u64 = 24 * 60 * 60;

/// An opinion that shows the two receipt halves only.
fn opinion(deal: &DealFixture, author: DealRole, rating: Option<u8>) -> String {
    deal.opinion(author, OpinionOptions { rating, ..OpinionOptions::default() })
}

/// An opinion that also shows the report that the work ended.
fn with_end(deal: &DealFixture, author: DealRole, rating: Option<u8>) -> String {
    let records = vec![deal.snapshot(2, &deal.all(CommitmentState::Fulfilled))];
    deal.opinion(author, OpinionOptions { rating, records, ..OpinionOptions::default() })
}

/// A new version of `old`.
fn replacing(deal: &DealFixture, author: DealRole, rating: Option<u8>, old: &str) -> String {
    let options = OpinionOptions {
        rating,
        text: "on second thought".to_string(),
        supersedes: Some(record_id_of(old)),
        ..OpinionOptions::default()
    };
    deal.opinion(author, options)
}
