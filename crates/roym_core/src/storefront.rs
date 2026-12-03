//! One person's shop as a whole: a name, an about text, images, collections
//! and featured offerings. A person has at most one current storefront.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::{
    deal::LocalText,
    image::ImageRef,
    intent::{self, MAX_SHOP_ADDRESS_LEN},
    lang::LangTag,
    record::{self, RECORD_STOREFRONT, VerifyOptions},
    verdict::RecordVerdict,
};

mod error;

pub use error::StorefrontError;

pub const STOREFRONT_VERSION: u32 = 1;
pub const MAX_SHOP_NAME_LEN: usize = 128;
pub const MAX_STOREFRONT_ABOUT_LEN: usize = 2_048;
pub const MAX_COLLECTIONS: usize = 16;
pub const MAX_COLLECTION_NAME_LEN: usize = 64;
pub const MAX_COLLECTION_INTENTS: usize = 32;
pub const MAX_FEATURED: usize = 8;

const INTENT_ID_PREFIX: &str = "int_";

/// One person's shop. Subject: the owner's DID.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorefrontPayload {
    /// Stored and signed as written, in any script. A name is never
    /// translated.
    pub name: String,
    pub lang: LangTag,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<LocalText>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<ImageRef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub collections: Vec<Collection>,
    /// The owner's offering ids, shown first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub featured: Vec<String>,
    /// The routing id of the owner's `catalog`.
    pub shop_address: String,
}

/// A named section of one shop: a name and an ordered list of the owner's
/// offering ids.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Collection {
    pub name: LocalText,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub intent_ids: Vec<String>,
}

impl StorefrontPayload {
    /// The shape rules every node checks when it verifies a storefront.
    pub fn validate(&self) -> Result<(), StorefrontError> {
        if self.name.trim().is_empty() || self.name.len() > MAX_SHOP_NAME_LEN {
            return Err(StorefrontError::Name);
        }
        if self.shop_address.trim().is_empty() || self.shop_address.len() > MAX_SHOP_ADDRESS_LEN {
            return Err(StorefrontError::ShopAddress);
        }
        self.validate_about()?;
        intent::images::validate(&self.images).map_err(StorefrontError::Images)?;
        if self.collections.len() > MAX_COLLECTIONS {
            return Err(StorefrontError::CollectionsTooMany);
        }
        for (index, collection) in self.collections.iter().enumerate() {
            self.validate_collection(index, collection)?;
        }
        self.validate_featured()
    }

    fn validate_about(&self) -> Result<(), StorefrontError> {
        let Some(about) = &self.about else { return Ok(()) };
        if about.lang != self.lang {
            return Err(StorefrontError::About(
                "the about text's language is not the storefront's".to_string(),
            ));
        }
        about
            .validate("about", MAX_STOREFRONT_ABOUT_LEN)
            .map_err(|error| StorefrontError::About(error.to_string()))
    }

    fn validate_collection(
        &self,
        index: usize,
        collection: &Collection,
    ) -> Result<(), StorefrontError> {
        let refused = |message: &str| StorefrontError::CollectionShape(index, message.to_string());
        if collection.name.lang != self.lang {
            return Err(refused("the name's language is not the storefront's"));
        }
        collection
            .name
            .validate("name", MAX_COLLECTION_NAME_LEN)
            .map_err(|error| StorefrontError::CollectionShape(index, error.to_string()))?;
        if collection.intent_ids.len() > MAX_COLLECTION_INTENTS {
            return Err(refused("more than the most offerings a collection may hold"));
        }
        check_ids(&collection.intent_ids)
            .map_err(|message| StorefrontError::CollectionShape(index, message))
    }

    fn validate_featured(&self) -> Result<(), StorefrontError> {
        if self.featured.len() > MAX_FEATURED {
            return Err(StorefrontError::FeaturedShape);
        }
        check_ids(&self.featured).map_err(|_| StorefrontError::FeaturedShape)
    }
}

/// No id twice, and each an `int_` id of the shape an offering id has.
fn check_ids(ids: &[String]) -> Result<(), String> {
    let mut seen = HashSet::with_capacity(ids.len());
    for id in ids {
        let key = id.strip_prefix(INTENT_ID_PREFIX).unwrap_or_default();
        if key.is_empty() || !key.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()) {
            return Err(format!("'{id}' is not an offering id"));
        }
        if !seen.insert(id) {
            return Err(format!("offering '{id}' appears twice"));
        }
    }
    Ok(())
}

/// The length of the canonical JSON the signer hashes and bounds.
#[must_use]
pub fn signed_payload_bytes(payload: &StorefrontPayload) -> usize {
    let value = serde_json::json!(payload);
    serde_json::to_vec(&syneroym_signed_record::canonicalize_json_value(&value))
        .map_or(0, |bytes| bytes.len())
}

/// Checks a signed `storefront` envelope: its signature, its record type and
/// version, that its subject is its issuer, and its payload.
#[must_use]
pub fn verify_envelope(envelope: &str, now_secs: u64) -> RecordVerdict<StorefrontPayload> {
    let verified = match record::verify_json(envelope, &VerifyOptions::new(now_secs)) {
        Ok(v) => v,
        Err(e) => return RecordVerdict::refused(format!("storefront did not verify: {e}")),
    };
    if verified.record_type != RECORD_STOREFRONT || verified.version != STOREFRONT_VERSION {
        return RecordVerdict::refused("not a storefront record this build understands");
    }
    if verified.subject != verified.issuer {
        return RecordVerdict::refused(format!(
            "storefront subject '{}' does not match its issuer '{}'",
            verified.subject, verified.issuer
        ));
    }
    let payload: StorefrontPayload = match serde_json::from_value(verified.payload.clone()) {
        Ok(p) => p,
        Err(e) => return RecordVerdict::refused(format!("storefront payload: {e}")),
    };
    if let Err(e) = payload.validate() {
        return RecordVerdict::refused(e.to_string());
    }
    RecordVerdict {
        verified: true,
        expired: false,
        reason: None,
        revocation_status: Some(intent::revocation_status_word(verified.revocation_status)),
        record_id: Some(verified.record_id),
        issuer: Some(verified.issuer),
        signer_did: Some(verified.signer_did),
        issued_at_secs: Some(verified.issued_at_secs),
        expires_at_secs: verified.expires_at_secs,
        supersedes: verified.supersedes,
        payload: Some(payload),
    }
}

#[cfg(test)]
mod tests;
