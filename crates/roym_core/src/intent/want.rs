//! What a want needs, where and when, and what its author gives back.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::{
    area::Area,
    deal::LocalText,
    intent::{
        IntentError, IntentKind, IntentPayload, IntentStatus, MAX_CATEGORIES,
        price::{MAX_ACCEPT_ENTRIES, check_categories, check_methods},
        valid_token,
    },
    money,
    transaction::TimeWindow,
};

/// A want's description may be longer than an offering's summary.
pub const MAX_WANT_DESCRIPTION_LEN: usize = 4096;
/// A want states at most this many required attribute values.
pub const MAX_REQUIRED_ATTRIBUTES: usize = 16;
pub const MAX_ATTRIBUTE_CODE_LEN: usize = 64;
pub const MAX_ATTRIBUTE_VALUE_LEN: usize = 128;
/// A want's close time is at most this far after signing, and its window ends
/// at most this far after the close time.
pub const WANT_CLOSE_MAX_SECS: u64 = 90 * 86_400;
/// A want's area must never pin a home, so a circle is at least this wide.
pub const WANT_MIN_CIRCLE_RADIUS_M: u64 = 1_000;
/// A want's circle centre is rounded to 0.01 degree.
pub const WANT_AREA_ROUNDING_E6: i64 = 10_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WantTerms {
    pub description: LocalText,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub required_attributes: Vec<AttributeValue>,
    pub area: Area,
    pub window: TimeWindow,
    /// After this, no bid is taken. Measured from the envelope's
    /// `issued_at_secs`.
    pub closes_at_secs: u64,
    pub gives: Vec<GiveEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget: Option<Budget>,
}

/// One resource kind a want's author gives in return. Like an accepted entry,
/// without a payee: the wanter pays.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum GiveEntry {
    Currency {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        methods: Vec<String>,
    },
    Eep,
    GoodsOrService {
        categories: Vec<String>,
    },
}

fn give_kind_word(entry: &GiveEntry) -> &'static str {
    match entry {
        GiveEntry::Currency { .. } => "currency",
        GiveEntry::Eep => "eep",
        GiveEntry::GoodsOrService { .. } => "goods-or-service",
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Budget {
    pub currency: String,
    /// Minor units, above zero.
    pub max_minor: i64,
}

/// One attribute value as the want states it. A later slice replaces this
/// with the shop's typed value; until then it holds a code and a text,
/// checked by shape only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttributeValue {
    pub code: String,
    pub value: String,
}

impl IntentPayload {
    pub(crate) fn validate_want(&self) -> Result<(), IntentError> {
        let Some(want) = &self.want else {
            return Ok(());
        };
        if self.categories.is_empty() || self.categories.len() > MAX_CATEGORIES {
            return Err(IntentError::WantCategories);
        }
        validate_description(&want.description)?;
        validate_gives(&want.gives)?;
        validate_area(&want.area)?;
        validate_budget(want.budget.as_ref())?;
        validate_attributes(&want.required_attributes)?;
        Ok(())
    }

    /// The time rules apply to an `active` want only, so an expired want can
    /// still be withdrawn (a withdrawn version is signed later than its close
    /// time). Both sums saturate, so a hostile issue time cannot overflow.
    pub fn validate_times(&self, issued_at_secs: u64) -> Result<(), IntentError> {
        if self.kind != IntentKind::Want || self.status != IntentStatus::Active {
            return Ok(());
        }
        let Some(want) = &self.want else {
            return Ok(());
        };
        if want.closes_at_secs < issued_at_secs
            || want.closes_at_secs > issued_at_secs.saturating_add(WANT_CLOSE_MAX_SECS)
        {
            return Err(IntentError::WantCloseTime);
        }
        if want.window.latest_secs < want.window.earliest_secs
            || want.window.latest_secs > want.closes_at_secs.saturating_add(WANT_CLOSE_MAX_SECS)
        {
            return Err(IntentError::WantWindow);
        }
        Ok(())
    }
}

fn validate_description(description: &LocalText) -> Result<(), IntentError> {
    if description.text.trim().is_empty() || description.text.len() > MAX_WANT_DESCRIPTION_LEN {
        return Err(IntentError::WantDescription);
    }
    description.validate("want", MAX_WANT_DESCRIPTION_LEN)?;
    Ok(())
}

fn validate_gives(gives: &[GiveEntry]) -> Result<(), IntentError> {
    if gives.is_empty() || gives.len() > MAX_ACCEPT_ENTRIES {
        return Err(IntentError::WantGives);
    }
    let mut kinds = HashSet::new();
    for entry in gives {
        if !kinds.insert(give_kind_word(entry)) {
            return Err(IntentError::WantGives);
        }
    }
    for entry in gives {
        match entry {
            GiveEntry::Currency { methods } => check_methods(methods)?,
            GiveEntry::Eep => {}
            GiveEntry::GoodsOrService { categories } => check_categories(categories)?,
        }
    }
    Ok(())
}

fn validate_area(area: &Area) -> Result<(), IntentError> {
    match area {
        Area::Bbox { .. } => return Err(IntentError::WantArea),
        Area::Circle { lat_e6, lon_e6, radius_m } => {
            if *radius_m < WANT_MIN_CIRCLE_RADIUS_M
                || lat_e6 % WANT_AREA_ROUNDING_E6 != 0
                || lon_e6 % WANT_AREA_ROUNDING_E6 != 0
            {
                return Err(IntentError::WantArea);
            }
        }
        Area::Named { .. } => {}
    }
    area.validate()?;
    Ok(())
}

fn validate_budget(budget: Option<&Budget>) -> Result<(), IntentError> {
    if let Some(budget) = budget
        && (budget.max_minor <= 0 || money::currency_minor_exponent(&budget.currency).is_none())
    {
        return Err(IntentError::WantBudget);
    }
    Ok(())
}

fn validate_attributes(attributes: &[AttributeValue]) -> Result<(), IntentError> {
    if attributes.len() > MAX_REQUIRED_ATTRIBUTES {
        return Err(IntentError::TooManyAttributes);
    }
    for attribute in attributes {
        if !valid_token(&attribute.code, MAX_ATTRIBUTE_CODE_LEN) {
            return Err(IntentError::AttributeCodeShape(attribute.code.clone()));
        }
        if attribute.value.is_empty() || attribute.value.len() > MAX_ATTRIBUTE_VALUE_LEN {
            return Err(IntentError::AttributeValueLength);
        }
    }
    Ok(())
}
