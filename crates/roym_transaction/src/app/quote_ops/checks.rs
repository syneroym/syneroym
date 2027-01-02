//! What this node found when it compared a received quote with records it
//! holds.

use serde::{Deserialize, Serialize};
use syneroym_roym_core::category as deal_categories;

use super::issuing_home::IssuingHome;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct QuoteChecks {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) home_exchange: Option<HomeExchangeCheck>,
    /// Present only when the category differs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) category: Option<CategoryDiffers>,
    /// The receiver-side check of each `eep-transfer` line.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) transfers: Vec<TransferCheck>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct TransferCheck {
    pub(crate) commitment_id: String,
    /// `good`, a refusal code, or `not-checked`.
    pub(crate) result: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub(crate) enum HomeExchangeCheck {
    Same {
        address: String,
    },
    Differs {
        /// The exchange of the issuing deal, absent when that deal named none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        issuing: Option<String>,
    },
    None,
    NotChecked,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct CategoryDiffers {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) expected: Option<String>,
}

pub(crate) fn home_exchange(issuing: &IssuingHome, quoted: Option<&str>) -> HomeExchangeCheck {
    let IssuingHome::Held(issuing) = issuing else { return HomeExchangeCheck::NotChecked };
    match (issuing.as_deref(), quoted) {
        (None, None) => HomeExchangeCheck::None,
        (Some(issuing), Some(quoted)) if issuing == quoted => {
            HomeExchangeCheck::Same { address: issuing.to_string() }
        }
        (issuing, _) => HomeExchangeCheck::Differs { issuing: issuing.map(str::to_string) },
    }
}

/// The category check of a bid. A bid is compared only with the want version
/// it answers, because the category of a want may change honestly between
/// versions.
pub(crate) fn bid_category(
    want_record_id: &str,
    answers_record_id: &str,
    want_categories: &[String],
    quoted: Option<&str>,
) -> Option<CategoryDiffers> {
    if want_record_id != answers_record_id {
        return None;
    }
    category(deal_categories::deal_category(want_categories), quoted)
}

/// `None` when the quote names the expected category.
pub(crate) fn category(expected: Option<String>, quoted: Option<&str>) -> Option<CategoryDiffers> {
    (expected.as_deref() != quoted).then_some(CategoryDiffers { expected })
}
