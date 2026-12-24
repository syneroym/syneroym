//! The want-reach policy: one pure function decides who hears of a match.
//! Only the default policy is implemented.

use syneroym_roym_core::method::exchange::ExchangeSettings;

/// Which side of a job a reach decision is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobKind {
    Offering,
    Want,
}

/// What a policy may read from the want's index row.
#[derive(Debug, Clone, Copy)]
pub struct ReachWant<'a> {
    pub issuer: &'a str,
    pub inbox_address: Option<&'a str>,
    pub closes_at_secs: u64,
    pub issued_at_secs: u64,
    pub now_secs: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reach {
    pub notify_wanter: bool,
    pub notify_offerer: bool,
    pub forward_to_friends: bool,
}

/// The default policy: an offering job notifies each matching wanter; a want
/// job notifies each matching offerer whose offering opted in, and the want
/// goes to the friend exchanges.
#[must_use]
pub fn default_reach(
    _want: &ReachWant<'_>,
    _matches_so_far: usize,
    _settings: &ExchangeSettings,
    job_kind: JobKind,
) -> Reach {
    match job_kind {
        JobKind::Offering => {
            Reach { notify_wanter: true, notify_offerer: false, forward_to_friends: false }
        }
        JobKind::Want => {
            Reach { notify_wanter: false, notify_offerer: true, forward_to_friends: true }
        }
    }
}

#[cfg(test)]
mod tests;
