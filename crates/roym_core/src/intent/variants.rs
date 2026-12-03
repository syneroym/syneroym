//! The buyable versions of an offering: their shape, and the lowest-amount
//! rule that lets a reader with no variant support show a "from" price.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::{
    deal::{LocalText, MAX_DECLARED_VALUE_MINOR},
    intent::{
        IntentError, IntentPayload, MAX_SKU_LEN, PaymentModel,
        attributes::{self, AttributeValue, MAX_VARIANT_ATTRIBUTES},
        valid_token,
    },
    lang::LangTag,
};

/// One buyable version of an offering.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Variant {
    /// Stable across versions of the offering; unique in it.
    pub variant_id: String,
    /// Signed text in the offering's languages; part of a deal's scope.
    pub label: LocalText,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attributes: Vec<AttributeValue>,
    /// In the offering's `price.currency`.
    pub amount_minor: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sku: Option<String>,
}

pub const MAX_VARIANTS: usize = 32;
pub const MAX_VARIANT_ID_LEN: usize = 32;
pub const MAX_VARIANT_LABEL_LEN: usize = 128;

/// Runs every shape check a variant list has, in the order a person meets
/// them.
pub(crate) fn validate(payload: &IntentPayload) -> Result<(), IntentError> {
    let variants = &payload.variants;
    if variants.len() > MAX_VARIANTS {
        return Err(IntentError::VariantsTooMany);
    }
    let mut ids = HashSet::with_capacity(variants.len());
    for variant in variants {
        if !valid_token(&variant.variant_id, MAX_VARIANT_ID_LEN)
            || !ids.insert(variant.variant_id.as_str())
        {
            return Err(IntentError::VariantIdShape(variant.variant_id.clone()));
        }
        if variant.label.validate("variant label", MAX_VARIANT_LABEL_LEN).is_err() {
            return Err(IntentError::VariantLabelShape(variant.variant_id.clone()));
        }
        if !label_languages_match(payload, &variant.label) {
            return Err(IntentError::VariantLabelLanguages(variant.variant_id.clone()));
        }
        attributes::check_shape(&variant.attributes, MAX_VARIANT_ATTRIBUTES)?;
        for attribute in &variant.attributes {
            if payload.attributes.iter().any(|own| own.code == attribute.code) {
                return Err(IntentError::AttributeDuplicate(attribute.code.clone()));
            }
        }
        if !(0..=MAX_DECLARED_VALUE_MINOR).contains(&variant.amount_minor) {
            return Err(IntentError::VariantAmount(variant.variant_id.clone()));
        }
        if variant.sku.as_ref().is_some_and(|sku| sku.len() > MAX_SKU_LEN) {
            return Err(IntentError::SkuTooLong);
        }
    }
    if !variants.is_empty() {
        check_lowest(payload)?;
    }
    Ok(())
}

/// A variant's label is contract text, so it uses exactly the offering's
/// languages.
fn label_languages_match(payload: &IntentPayload, label: &LocalText) -> bool {
    if label.lang != payload.lang {
        return false;
    }
    let offering: HashSet<&LangTag> = payload.translations.iter().map(|t| &t.lang).collect();
    let labels: HashSet<&LangTag> = label.translations.iter().map(|t| &t.lang).collect();
    offering == labels
}

/// The offering keeps a price whose amount is the lowest variant amount, so a
/// reader that does not know variants shows a "from" price.
fn check_lowest(payload: &IntentPayload) -> Result<(), IntentError> {
    let Some(price) = &payload.price else {
        return Err(IntentError::VariantPrice);
    };
    if price.model == PaymentModel::QuoteOnly {
        return Err(IntentError::VariantPrice);
    }
    let lowest = payload.variants.iter().map(|v| v.amount_minor).min().unwrap_or(0);
    if price.amount_minor != Some(lowest) {
        return Err(IntentError::VariantPrice);
    }
    Ok(())
}
