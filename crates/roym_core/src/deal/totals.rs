//! Pure deal totals, shared with the Hub's `dealTotals` rule.

use serde::{Deserialize, Serialize};

use crate::{deal::Commitment, transaction::DealRole};

/// One side's totals and the difference. A field is `None` when the sum
/// overflowed the signed 64-bit range.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SideTotals {
    pub gives_minor: Option<i64>,
    pub receives_minor: Option<i64>,
    pub difference_minor: Option<i64>,
}

/// Sums the commitments from `me`'s side: what `me` gives, what `me`
/// receives, and receive minus give. Overflow leaves the affected field
/// absent.
#[must_use]
pub fn side_totals(commitments: &[Commitment], me: DealRole) -> SideTotals {
    let mut gives = Some(0i64);
    let mut receives = Some(0i64);
    for commitment in commitments {
        let value = commitment.declared_value_minor;
        if commitment.giver == me {
            gives = gives.and_then(|sum| sum.checked_add(value));
        } else {
            receives = receives.and_then(|sum| sum.checked_add(value));
        }
    }
    let difference_minor = match (receives, gives) {
        (Some(receives), Some(gives)) => receives.checked_sub(gives),
        _ => None,
    };
    SideTotals { gives_minor: gives, receives_minor: receives, difference_minor }
}
