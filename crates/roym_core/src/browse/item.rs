//! The part of an offering a browse evaluator reads. One function builds it
//! from the signed payload, so the shop and the exchange cannot disagree
//! about which fields matter.

use serde::{Deserialize, Serialize};

use crate::intent::{
    AttributeValue, GiveEntry, IntentKind, IntentPayload, IntentStatus, ServiceLocation, Variant,
    price::stated_returns,
};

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
    /// The close time of a want; `None` for an offering.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closes_at_secs: Option<u64>,
    /// An offering whose `location.where` is `remote`; false for a want.
    #[serde(default)]
    pub remote: bool,
    /// What the intent states it takes or gives in return.
    #[serde(default)]
    pub returns: Vec<GiveEntry>,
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
            price: match payload.kind {
                IntentKind::Want => {
                    payload.want.as_ref().and_then(|want| want.budget.as_ref()).map(|budget| {
                        ItemPrice {
                            currency: budget.currency.clone(),
                            amount_minor: Some(budget.max_minor),
                        }
                    })
                }
                IntentKind::Offer => payload.price.as_ref().map(|price| ItemPrice {
                    currency: price.currency.clone(),
                    amount_minor: price.amount_minor,
                }),
            },
            attributes: payload.attributes.clone(),
            variants: payload.variants.iter().map(ItemVariant::from).collect(),
            thumb_hash: payload.images.first().map(|image| image.thumb_hash.clone()),
            closes_at_secs: payload.closes_at_secs(),
            remote: payload.kind == IntentKind::Offer
                && payload
                    .location
                    .as_ref()
                    .is_some_and(|location| location.where_ == ServiceLocation::Remote),
            returns: stated_returns(payload),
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

/// The lowercase text a shop browse tests: the title, the summary and each
/// translation's title and summary. A stored browse row keeps these, so a
/// scan does not read the signed envelope.
pub fn text_fields(payload: &IntentPayload) -> Vec<String> {
    let mut fields = vec![payload.title.to_lowercase(), payload.summary.to_lowercase()];
    for translation in &payload.translations {
        fields.push(translation.title.to_lowercase());
        fields.push(translation.summary.to_lowercase());
    }
    fields
}

/// A lowercase substring test over the fields of [`text_fields`]. A shop has
/// no text index, so this is the whole text rule there.
pub fn text_matches(fields: &[String], query: &str) -> bool {
    let needle = query.trim().to_lowercase();
    needle.is_empty() || fields.iter().any(|field| field.contains(&needle))
}

pub fn text_contains(payload: &IntentPayload, query: &str) -> bool {
    text_matches(&text_fields(payload), query)
}
