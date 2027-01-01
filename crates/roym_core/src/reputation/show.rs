//! The two cards by which a person shows their own record in a chat: one of
//! their deals, or a card of numbers about themself.

use serde::{Deserialize, Serialize};

use crate::{money, presentation::Presentation, statement::MAX_SAFE_INTEGER};

pub const SHOWN_DEAL_VERSION: u32 = 1;
pub const STANDING_CARD_VERSION: u32 = 1;
/// The most currencies that one standing card may state a total for.
pub const MAX_STANDING_CURRENCIES: usize = 16;

/// One deal that its signer chose to show.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShownDealPayload {
    /// The chat that the card is sent in.
    pub conversation: String,
    /// The two receipt halves of the deal and its newest progress report.
    pub presentation: Presentation,
}

/// What the signer states about themself. The other party to a deal did not
/// sign these numbers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StandingCardPayload {
    /// The chat that the card is sent in.
    pub conversation: String,
    pub first_agreement_at_secs: u64,
    pub agreements: u32,
    pub distinct_counterparties: u32,
    /// What the signer owes in EEPs that it issued, one row for each currency.
    pub outstanding: Vec<StandingTotal>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StandingTotal {
    pub currency: String,
    pub total_minor: i64,
}

impl StandingCardPayload {
    /// Whether the totals have the form that a node makes: each currency once,
    /// in order, and no total that another reader could not hold exactly.
    #[must_use]
    pub fn totals_are_well_formed(&self) -> bool {
        self.outstanding.len() <= MAX_STANDING_CURRENCIES
            && self.outstanding.iter().all(|t| {
                money::is_currency_shape(&t.currency)
                    && (0..=MAX_SAFE_INTEGER).contains(&t.total_minor)
            })
            && self.outstanding.windows(2).all(|pair| pair[0].currency < pair[1].currency)
    }
}
