//! Attribute values on an offering, a variant or a want: the shape every node
//! checks, and the type check only the owner's node runs when it saves.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::{
    intent::{IntentError, IntentPayload, valid_token},
    taxonomy::{AttributeType, Taxonomy},
};

/// One attribute value. The JSON type follows the attribute's type: a choice
/// code or a text is a string, a number is an integer, a yes-or-no is a
/// boolean. An unknown attribute may hold any of the three.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttributeValue {
    pub code: String,
    pub value: AttributeScalar,
}

/// The three JSON types an attribute value may hold.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum AttributeScalar {
    YesNo(bool),
    Number(i64),
    Text(String),
}

/// Values on one offering, and a want's required values.
pub const MAX_ATTRIBUTES: usize = 16;
/// Values on one variant.
pub const MAX_VARIANT_ATTRIBUTES: usize = 8;
pub const MAX_ATTRIBUTE_CODE_LEN: usize = 64;
pub const MAX_ATTRIBUTE_VALUE_LEN: usize = 128;
/// The Hub reads a JSON number as a double, so a larger integer would lose
/// digits.
pub const MAX_ATTRIBUTE_NUMBER: i64 = 9_007_199_254_740_991;

/// Checks each value's shape, and that no code appears twice.
pub(crate) fn check_shape(values: &[AttributeValue], max: usize) -> Result<(), IntentError> {
    if values.len() > max {
        return Err(IntentError::TooManyAttributes { max });
    }
    let mut seen = HashSet::with_capacity(values.len());
    for value in values {
        if !valid_token(&value.code, MAX_ATTRIBUTE_CODE_LEN) {
            return Err(IntentError::AttributeCodeShape(value.code.clone()));
        }
        if !seen.insert(value.code.as_str()) {
            return Err(IntentError::AttributeDuplicate(value.code.clone()));
        }
        if !in_shape(&value.value) {
            return Err(IntentError::AttributeValueShape(value.code.clone()));
        }
    }
    Ok(())
}

/// Whether one value fits the limits that do not depend on the attribute's
/// type.
fn in_shape(value: &AttributeScalar) -> bool {
    match value {
        AttributeScalar::YesNo(_) => true,
        AttributeScalar::Number(number) => number.unsigned_abs() <= MAX_ATTRIBUTE_NUMBER as u64,
        AttributeScalar::Text(text) => !text.is_empty() && text.len() <= MAX_ATTRIBUTE_VALUE_LEN,
    }
}

/// Checks each value of a known attribute against the attribute's type. Runs
/// on the owner's node only, before it signs, so a newer taxonomy never makes
/// an older node refuse a record.
pub fn check_types(payload: &IntentPayload, taxonomy: &Taxonomy) -> Result<(), IntentError> {
    check_values(&payload.attributes, taxonomy)?;
    for variant in &payload.variants {
        check_values(&variant.attributes, taxonomy)?;
    }
    if let Some(want) = &payload.want {
        check_values(&want.required_attributes, taxonomy)?;
    }
    Ok(())
}

fn check_values(values: &[AttributeValue], taxonomy: &Taxonomy) -> Result<(), IntentError> {
    for value in values {
        let Some(attribute) = taxonomy.attribute(&value.code) else {
            continue;
        };
        if !accepts(&attribute.value, &value.value) {
            return Err(IntentError::AttributeValue { code: value.code.clone() });
        }
    }
    Ok(())
}

/// Whether a value has the JSON type the attribute's definition asks for.
fn accepts(attribute: &AttributeType, value: &AttributeScalar) -> bool {
    match (attribute, value) {
        (AttributeType::Choice { choices }, AttributeScalar::Text(text)) => {
            choices.iter().any(|choice| choice == text)
        }
        (AttributeType::Number { .. }, AttributeScalar::Number(_)) => true,
        (AttributeType::YesNo, AttributeScalar::YesNo(_)) => true,
        (AttributeType::Text, AttributeScalar::Text(_)) => true,
        _ => false,
    }
}
