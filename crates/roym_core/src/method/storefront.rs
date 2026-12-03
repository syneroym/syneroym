//! The inputs and answers of the three local `storefront.*` methods.
//!
//! The local inputs refuse a field they do not know. `storefront.get` answers
//! `None` when the node has no storefront, so a caller can send none onward.

use serde::{Deserialize, Serialize};

use crate::{
    deal::LocalText,
    image::ImageRef,
    lang::LangTag,
    storefront::{Collection, StorefrontPayload},
    verdict::RecordVerdict,
};

/// The fields one `storefront.set` call carries.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StorefrontSetInput {
    pub name: String,
    pub lang: LangTag,
    #[serde(default)]
    pub about: Option<LocalText>,
    #[serde(default)]
    pub images: Vec<ImageRef>,
    #[serde(default)]
    pub collections: Vec<Collection>,
    #[serde(default)]
    pub featured: Vec<String>,
    #[serde(default)]
    pub shop_address: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorefrontWriteOutput {
    pub record_id: String,
    pub version_count: u64,
}

/// The current storefront, as stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorefrontGetOutput {
    pub envelope: String,
    pub record_id: String,
    pub updated_at_secs: u64,
    pub version_count: u64,
}

/// The answer of `storefront.verify`.
pub type StorefrontVerdict = RecordVerdict<StorefrontPayload>;
