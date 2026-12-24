//! The inputs and answers of the `intent.*` write and list methods.

use serde::{Deserialize, Serialize};
use syneroym_roym_core::{
    deal::ExtensionRef,
    image::ImageRef,
    intent::{
        AcceptEntry, Acceptance, AttributeValue, BookingTerms, IntentKind, IntentStatus,
        IntentTranslation, LocationTerms, OfferingDealTerms, Price, ProductDetail,
        RelationshipTerms, ServiceDetail, ServiceRecordTerms, Variant, WantTerms,
        links::IntentLink,
    },
    lang::LangTag,
};

/// The fields one `intent.set` call carries. A want refuses any `Some` of the
/// three as-listed inputs before the defaults are filled.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetIntentInput {
    #[serde(default)]
    pub kind: IntentKind,
    pub slug: Option<String>,
    pub title: String,
    #[serde(default)]
    pub summary: String,
    pub lang: LangTag,
    #[serde(default)]
    pub translations: Vec<IntentTranslation>,
    #[serde(default)]
    pub categories: Vec<String>,
    pub conversation_address: Option<String>,
    #[serde(default)]
    pub shop_address: Option<String>,
    /// Whether the owner wants match notifications. Absent on a new intent
    /// follows the kind default; absent on an update keeps the prior state.
    #[serde(default)]
    pub notify: Option<bool>,
    pub status: Option<IntentStatus>,
    #[serde(default)]
    pub extension: Option<ExtensionRef>,
    #[serde(default)]
    pub booking: Option<BookingTerms>,
    #[serde(default)]
    pub price: Option<Price>,
    #[serde(default)]
    pub accepts: Vec<AcceptEntry>,
    #[serde(default)]
    pub product: Option<ProductDetail>,
    #[serde(default)]
    pub service: Option<ServiceDetail>,
    #[serde(default)]
    pub location: Option<LocationTerms>,
    #[serde(default)]
    pub relationship: Option<RelationshipTerms>,
    #[serde(default)]
    pub service_record: Option<ServiceRecordTerms>,
    #[serde(default)]
    pub acceptance: Option<Acceptance>,
    #[serde(default)]
    pub not_limited: Option<bool>,
    #[serde(default)]
    pub instant_cap: Option<u16>,
    #[serde(default)]
    pub deal_terms: Option<OfferingDealTerms>,
    #[serde(default)]
    pub images: Vec<ImageRef>,
    #[serde(default)]
    pub attributes: Vec<AttributeValue>,
    #[serde(default)]
    pub variants: Vec<Variant>,
    #[serde(default)]
    pub links: Vec<IntentLink>,
    #[serde(default)]
    pub want: Option<WantTerms>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntentWriteOutput {
    pub intent_id: String,
    pub record_id: String,
    pub version_count: u64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IntentListInput {
    #[serde(default)]
    pub kind: Option<IntentKind>,
    pub status: Option<IntentStatus>,
    #[serde(default)]
    pub offset: Option<u64>,
    #[serde(default)]
    pub limit: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntentListItem {
    pub intent_id: String,
    pub kind: IntentKind,
    pub slug: String,
    pub title: String,
    pub status: IntentStatus,
    pub record_id: String,
    pub updated_at_secs: u64,
    pub version_count: u64,
    /// The first image's thumbnail, so a list row can show the offering's
    /// picture without reading the envelope.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumb_hash: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntentListOutput {
    pub intents: Vec<IntentListItem>,
}
