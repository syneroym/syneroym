//! The few fields a browse read can filter on in SQL. Both places store
//! them next to each offering, and one function builds them from the signed
//! payload.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::{
    browse::in_return::return_tokens,
    exchange::category_tokens,
    intent::{
        IntentKind, IntentPayload, ServiceLocation,
        attributes::{AttributeScalar, AttributeValue, MAX_ATTRIBUTE_VALUE_LEN},
        price::stated_returns,
        valid_token,
    },
};

/// Stored next to each offering at both places; the data layer filters on
/// them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrowseColumns {
    #[serde(default)]
    pub kind: IntentKind,
    /// `|kurta|scarf|`.
    #[serde(default)]
    pub categories: String,
    /// `|fabric=cotton|size=l|size=m|`.
    #[serde(default)]
    pub attr_tokens: String,
    #[serde(default)]
    pub price_currency: Option<String>,
    /// The lowest amount over the offering and its variants.
    #[serde(default)]
    pub price_min_minor: Option<i64>,
    /// The highest amount over the offering and its variants.
    #[serde(default)]
    pub price_max_minor: Option<i64>,
    /// An offering whose `location.where` is `remote`; false for a want.
    #[serde(default)]
    pub remote: bool,
    /// Tokens of the intent's stated returns, e.g.
    /// `|currency|eep|goods-or-service|g:grain|`.
    #[serde(default)]
    pub return_tokens: String,
}

impl BrowseColumns {
    pub fn from_payload(payload: &IntentPayload) -> Self {
        let mut tokens = BTreeSet::new();
        for value in &payload.attributes {
            push_token(&mut tokens, value);
        }
        for variant in &payload.variants {
            for value in &variant.attributes {
                push_token(&mut tokens, value);
            }
        }
        let attr_tokens = if tokens.is_empty() {
            String::new()
        } else {
            let joined = tokens.into_iter().collect::<Vec<_>>().join("|");
            format!("|{joined}|")
        };

        let mut amounts = Vec::new();
        if let Some(amount) = payload.price.as_ref().and_then(|price| price.amount_minor) {
            amounts.push(amount);
        }
        amounts.extend(payload.variants.iter().map(|variant| variant.amount_minor));

        let (price_currency, price_min_minor, price_max_minor) = match payload.kind {
            IntentKind::Want => match payload.want.as_ref().and_then(|want| want.budget.as_ref()) {
                Some(budget) => {
                    (Some(budget.currency.clone()), Some(budget.max_minor), Some(budget.max_minor))
                }
                None => (None, None, None),
            },
            IntentKind::Offer => (
                payload.price.as_ref().map(|price| price.currency.clone()),
                amounts.iter().min().copied(),
                amounts.iter().max().copied(),
            ),
        };

        Self {
            kind: payload.kind,
            categories: category_tokens(&payload.categories),
            attr_tokens,
            price_currency,
            price_min_minor,
            price_max_minor,
            remote: payload.kind == IntentKind::Offer
                && payload
                    .location
                    .as_ref()
                    .is_some_and(|location| location.where_ == ServiceLocation::Remote),
            return_tokens: return_tokens(&stated_returns(payload)),
        }
    }
}

fn push_token(tokens: &mut BTreeSet<String>, value: &AttributeValue) {
    if let Some(token) = scalar_token(&value.value) {
        tokens.insert(format!("{}={token}", value.code));
    }
}

/// The text form of a value that fits the token alphabet. A free-text value
/// has none, so it is tested in the guest only.
pub(crate) fn scalar_token(value: &AttributeScalar) -> Option<String> {
    match value {
        AttributeScalar::YesNo(yes) => {
            Some(if *yes { "true".to_string() } else { "false".to_string() })
        }
        AttributeScalar::Number(number) => Some(number.to_string()),
        AttributeScalar::Text(text) if valid_token(text, MAX_ATTRIBUTE_VALUE_LEN) => {
            Some(text.clone())
        }
        AttributeScalar::Text(_) => None,
    }
}
