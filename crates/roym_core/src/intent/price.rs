//! The value of what an offering gives, and what it takes in return.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::{
    intent::{
        IntentError, IntentKind, IntentPayload, MAX_CATEGORY_LEN, MAX_PAYEE_LEN,
        MAX_PAYMENT_METHOD_LEN, MAX_PAYMENT_METHODS, PaymentModel, valid_token, want::GiveEntry,
    },
    money,
};

/// The most entries an `accepts` or `gives` list may hold.
pub const MAX_ACCEPT_ENTRIES: usize = 3;
/// The most category codes one entry may name.
pub const MAX_ACCEPT_CATEGORIES: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Price {
    /// ISO-4217, three uppercase letters.
    pub currency: String,
    pub model: PaymentModel,
    /// Absent for `quote-only`. Minor units, never a decimal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount_minor: Option<i64>,
    pub tax_included: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fees_minor: Option<i64>,
}

/// One resource kind an offering takes in return, or a want gives.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum AcceptEntry {
    Currency {
        /// Payment method codes, lowercase `[a-z0-9-]`.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        methods: Vec<String>,
        /// A free string here; it becomes binding only inside an
        /// `agreement-receipt`.
        payee: String,
    },
    Eep,
    GoodsOrService {
        categories: Vec<String>,
    },
}

fn kind_word(entry: &AcceptEntry) -> &'static str {
    match entry {
        AcceptEntry::Currency { .. } => "currency",
        AcceptEntry::Eep => "eep",
        AcceptEntry::GoodsOrService { .. } => "goods-or-service",
    }
}

/// Category codes are checked by shape only; matching uses the taxonomy.
pub(crate) fn check_categories(categories: &[String]) -> Result<(), IntentError> {
    if categories.is_empty() || categories.len() > MAX_ACCEPT_CATEGORIES {
        return Err(IntentError::AcceptsCategories);
    }
    for category in categories {
        if !valid_token(category, MAX_CATEGORY_LEN) {
            return Err(IntentError::AcceptsCategories);
        }
    }
    Ok(())
}

/// Payment method codes keep today's limits and errors.
pub(crate) fn check_methods(methods: &[String]) -> Result<(), IntentError> {
    if methods.len() > MAX_PAYMENT_METHODS {
        return Err(IntentError::TooManyPaymentMethods);
    }
    for method in methods {
        if !valid_token(method, MAX_PAYMENT_METHOD_LEN) {
            return Err(IntentError::PaymentMethodShape(method.clone()));
        }
    }
    Ok(())
}

impl From<&AcceptEntry> for GiveEntry {
    fn from(entry: &AcceptEntry) -> Self {
        match entry {
            AcceptEntry::Currency { methods, .. } => {
                GiveEntry::Currency { methods: methods.clone() }
            }
            AcceptEntry::Eep => GiveEntry::Eep,
            AcceptEntry::GoodsOrService { categories } => {
                GiveEntry::GoodsOrService { categories: categories.clone() }
            }
        }
    }
}

/// What an intent states it takes or gives in return. An offering lists its
/// `accepts`; a priced offering with no `accepts` counts as taking currency
/// (the price names it); an offering with neither states nothing. A want
/// returns its `gives`.
#[must_use]
pub fn stated_returns(payload: &IntentPayload) -> Vec<GiveEntry> {
    match payload.kind {
        IntentKind::Offer => {
            if !payload.accepts.is_empty() {
                payload.accepts.iter().map(GiveEntry::from).collect()
            } else if payload.price.is_some() {
                vec![GiveEntry::Currency { methods: Vec::new() }]
            } else {
                Vec::new()
            }
        }
        IntentKind::Want => {
            payload.want.as_ref().map(|want| want.gives.clone()).unwrap_or_default()
        }
    }
}

impl IntentPayload {
    /// A currency entry and an extension both need a price to state what the
    /// offering is worth.
    pub(crate) fn validate_price(&self) -> Result<(), IntentError> {
        let Some(price) = &self.price else {
            let takes_currency =
                self.accepts.iter().any(|e| matches!(e, AcceptEntry::Currency { .. }));
            if takes_currency || self.extension.is_some() {
                return Err(IntentError::PriceRequired);
            }
            return Ok(());
        };
        if money::currency_minor_exponent(&price.currency).is_none() {
            return Err(IntentError::CurrencyUnknown(price.currency.clone()));
        }
        match price.model {
            PaymentModel::QuoteOnly if price.amount_minor.is_some() => {
                return Err(IntentError::AmountMinorForbidden);
            }
            PaymentModel::QuoteOnly => {}
            _ if price.amount_minor.is_none() => {
                return Err(IntentError::AmountMinorRequired);
            }
            _ => {}
        }
        Ok(())
    }

    pub(crate) fn validate_accepts(&self) -> Result<(), IntentError> {
        if self.accepts.len() > MAX_ACCEPT_ENTRIES {
            return Err(IntentError::AcceptsTooMany);
        }
        let mut kinds = HashSet::new();
        for entry in &self.accepts {
            if !kinds.insert(kind_word(entry)) {
                return Err(IntentError::AcceptsDuplicateKind);
            }
        }
        for entry in &self.accepts {
            match entry {
                AcceptEntry::Currency { methods, payee } => {
                    if payee.len() > MAX_PAYEE_LEN {
                        return Err(IntentError::PayeeTooLong);
                    }
                    check_methods(methods)?;
                }
                AcceptEntry::Eep => {}
                AcceptEntry::GoodsOrService { categories } => check_categories(categories)?,
            }
        }
        Ok(())
    }
}
