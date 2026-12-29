//! When an opinion about a deal may be written, and when it is shown.
//!
//! Every time is the home exchange's own receive time, except the deal's
//! formation time and the signing time of a final snapshot. Each window is
//! half open: a write is inside it when `start <= now < end`.

use serde::{Deserialize, Serialize};

use crate::transaction::DealRole;

/// How long a party has to write after its own final proof.
pub const OPINION_WRITE_SECS: u64 = 14 * 24 * 60 * 60;
/// How long both parties have to talk after both opinions are shown to them.
pub const OPINION_RESOLUTION_SECS: u64 = 7 * 24 * 60 * 60;
/// The longest any window of a deal stays open.
pub const OPINION_CAP_SECS: u64 = 365 * 24 * 60 * 60;

const DAY_SECS: u64 = 24 * 60 * 60;

/// Where the opinions of one deal stand. A home exchange computes it from the
/// stored times at each read, so no timer is needed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OpinionState {
    /// The exchange holds nothing about the deal for the person who asks.
    Unknown,
    /// Nobody can read the other's opinion yet.
    Sealed,
    /// The two parties can read each other's opinion, and nobody else can.
    Revealed,
    /// Anyone can read the opinions.
    Published,
}

/// What a reader is told about when an opinion was written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum WritingLabel {
    BeforeWorkEnded,
    AfterWorkEnded { days: u64 },
}

/// The label of an opinion that first arrived at `first_received_at`.
/// `final_at` is when the exchange first received a complete final report from
/// either party, and `final_signed_at` the earliest time such a report was
/// signed. An opinion that arrived after the work was known to have ended has
/// no label.
#[must_use]
pub fn writing_label(
    first_received_at: u64,
    final_at: Option<u64>,
    final_signed_at: Option<u64>,
) -> Option<WritingLabel> {
    if final_at.is_some_and(|at| at <= first_received_at) {
        return None;
    }
    match final_signed_at {
        Some(signed) if signed <= first_received_at => {
            Some(WritingLabel::AfterWorkEnded { days: (first_received_at - signed) / DAY_SECS })
        }
        _ => Some(WritingLabel::BeforeWorkEnded),
    }
}

/// What the home exchange stored about one party of a deal.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PartyTimes {
    /// When the party's first opinion arrived.
    pub first_opinion_at: Option<u64>,
    /// When a complete final snapshot first arrived from this party. For the
    /// quote author it is also the first arrival from anyone, because the
    /// author signed it: the caller stores that time here.
    pub final_at: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DealTimes {
    /// When the exchange first received a proof that the deal formed.
    pub seen_at: u64,
    /// The later of the two receipt halves' signing times.
    pub formed_at: u64,
    pub quote_author: PartyTimes,
    pub counterparty: PartyTimes,
}

impl DealTimes {
    #[must_use]
    pub fn cap(&self) -> u64 {
        self.seen_at.min(self.formed_at).saturating_add(OPINION_CAP_SECS)
    }

    #[must_use]
    pub fn write_end(&self, role: DealRole) -> u64 {
        let cap = self.cap();
        self.party(role).final_at.map_or(cap, |at| at.saturating_add(OPINION_WRITE_SECS).min(cap))
    }

    #[must_use]
    pub fn may_write(&self, role: DealRole, now: u64) -> bool {
        self.seen_at <= now && now < self.write_end(role)
    }

    /// When each party can read the other's opinion. `None` while nobody
    /// wrote one.
    #[must_use]
    pub fn reveal_at(&self) -> Option<u64> {
        match (self.quote_author.first_opinion_at, self.counterparty.first_opinion_at) {
            (None, None) => None,
            (Some(author), Some(counterparty)) => Some(author.max(counterparty)),
            (Some(author), None) => Some(author.max(self.write_end(DealRole::Counterparty))),
            (None, Some(counterparty)) => {
                Some(counterparty.max(self.write_end(DealRole::QuoteAuthor)))
            }
        }
    }

    /// When the opinions become public. A final proof that arrives late never
    /// moves this into the past.
    #[must_use]
    pub fn resolution_end(&self) -> Option<u64> {
        let reveal = self.reveal_at()?;
        let latest = self.cap().saturating_add(OPINION_RESOLUTION_SECS);
        let first_final =
            [self.quote_author.final_at, self.counterparty.final_at].into_iter().flatten().min();
        Some(first_final.map_or(latest, |at| {
            reveal.max(at).saturating_add(OPINION_RESOLUTION_SECS).min(latest)
        }))
    }

    /// The state at `now`, never [`OpinionState::Unknown`].
    #[must_use]
    pub fn state_at(&self, now: u64) -> OpinionState {
        match (self.reveal_at(), self.resolution_end()) {
            (Some(reveal), Some(end)) if now >= reveal => {
                if now >= end {
                    OpinionState::Published
                } else {
                    OpinionState::Revealed
                }
            }
            _ => OpinionState::Sealed,
        }
    }

    fn party(&self, role: DealRole) -> &PartyTimes {
        match role {
            DealRole::QuoteAuthor => &self.quote_author,
            DealRole::Counterparty => &self.counterparty,
        }
    }
}

/// The extra rule for a party's first opinion: when the other party wrote
/// nothing and the opinion carries a final snapshot, it must arrive within
/// the writing time of that snapshot's signing.
#[must_use]
pub fn first_opinion_in_time(
    other_party_wrote: bool,
    carried_final_signed_at: Option<u64>,
    now: u64,
) -> bool {
    other_party_wrote
        || carried_final_signed_at.is_none_or(|at| now <= at.saturating_add(OPINION_WRITE_SECS))
}
