//! The part of an offering a browse evaluator reads. One function builds it
//! from the signed payload, so the shop and the directory cannot disagree
//! about which fields matter.

use serde::{Deserialize, Serialize};

use crate::intent::{AttributeValue, IntentKind, IntentPayload, IntentStatus, Variant};

/// The part of an offering that the evaluator reads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrowseItem {
    pub intent_id: String,
    pub issued_at_secs: u64,
    pub kind: IntentKind,
    pub status: IntentStatus,
    pub categories: Vec<String>,
    pub price: Option<ItemPrice>,
    pub attributes: Vec<AttributeValue>,
    pub variants: Vec<ItemVariant>,
    /// `images[0].thumb_hash`.
    pub thumb_hash: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemPrice {
    pub currency: String,
    pub amount_minor: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemVariant {
    pub variant_id: String,
    pub amount_minor: i64,
    pub attributes: Vec<AttributeValue>,
}

impl BrowseItem {
    pub fn from_payload(payload: &IntentPayload, issued_at_secs: u64) -> Self {
        Self {
            intent_id: payload.intent_id.clone(),
            issued_at_secs,
            kind: payload.kind,
            status: payload.status,
            categories: payload.categories.clone(),
            price: payload.price.as_ref().map(|price| ItemPrice {
                currency: price.currency.clone(),
                amount_minor: price.amount_minor,
            }),
            attributes: payload.attributes.clone(),
            variants: payload.variants.iter().map(ItemVariant::from).collect(),
            thumb_hash: payload.images.first().map(|image| image.thumb_hash.clone()),
        }
    }
}

impl From<&Variant> for ItemVariant {
    fn from(variant: &Variant) -> Self {
        Self {
            variant_id: variant.variant_id.clone(),
            amount_minor: variant.amount_minor,
            attributes: variant.attributes.clone(),
        }
    }
}

/// A lowercase substring test over the title, the summary and each
/// translation's title and summary. A shop has no text index, so this is the
/// whole text rule there.
pub fn text_contains(payload: &IntentPayload, query: &str) -> bool {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return true;
    }
    if payload.title.to_lowercase().contains(&needle)
        || payload.summary.to_lowercase().contains(&needle)
    {
        return true;
    }
    payload.translations.iter().any(|translation| {
        translation.title.to_lowercase().contains(&needle)
            || translation.summary.to_lowercase().contains(&needle)
    })
}
