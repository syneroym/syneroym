//! Want bids: the wanter's checks, bid list, closing, and queued declines.

pub mod bids;
pub mod close;
pub mod waiting;

pub(crate) const MAX_OPEN_BIDS_PER_BIDDER: usize = 3;
pub(crate) const MAX_OPEN_BIDS_PER_WANT: usize = 100;
pub(crate) const MAX_AUTO_DECLINES_PER_DAY: u64 = 5;
pub(crate) const MAX_INLINE_CLOSE_DECLINES: usize = 10;
pub(crate) const MAX_WANT_DECLINES_PER_RUN: usize = 10;
pub(crate) const MAX_WANT_DECLINE_TRIES: u32 = 5;
pub(crate) const MAX_BID_ROWS: usize = 200;
pub(crate) const MAX_COUNTER_PRUNE: usize = 100;

pub(crate) const DAY_SECS: u64 = 86_400;
pub(crate) const COUNTER_RETENTION_SECS: u64 = 2 * DAY_SECS;

pub(crate) const WANT_DECLINE_KIND: &str = "want-decline";
pub(crate) const WANT_DECLINE_COUNT_KIND: &str = "want-decline-count";

pub(crate) use waiting::decline_waiting;
