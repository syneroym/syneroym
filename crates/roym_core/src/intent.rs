//! The offering owner's offer: one signed record type, a small required core
//! plus seven optional named blocks. An edit is a new envelope carrying
//! `supersedes`; nothing is rewritten.
//!
//! Every number here is an integer. A signed payload may hold no number
//! that is not an integer -- the canonical encoding is only reproducible
//! for integers -- so money is minor units with an explicit currency and
//! geography is micro-degrees.

use serde::{Deserialize, Serialize};
use serde_json::json;
use syneroym_signed_record::{EnvelopeError, content_digest};

use crate::{
    area::{self, Area},
    deal::{ExtensionRef, MAX_EXTENSION_ID_LEN},
    extension::SCHEDULING_EXTENSION,
    image::{ImageRef, MAX_IMAGES},
    lang::LangTag,
    link,
};

pub mod as_listed;
pub mod attributes;
mod error;
pub mod images;
pub mod kind;
pub mod links;
pub mod price;
pub mod size;
pub mod translation;
pub mod variants;
pub mod want;

pub use as_listed::{
    Acceptance, DEFAULT_INSTANT_CAP, MAX_INSTANT_CAP, OfferingDealTerms, PaymentTiming,
};
pub use attributes::{AttributeScalar, AttributeValue};
pub use error::IntentError;
pub use kind::IntentKind;
pub use price::{AcceptEntry, Price};
pub use size::signed_payload_bytes;
pub use translation::IntentTranslation;
pub use variants::Variant;
pub use want::{Budget, GiveEntry, WantTerms};

pub const INTENT_VERSION: u32 = 1;
pub const MAX_TITLE_LEN: usize = 160;
pub const MAX_SUMMARY_LEN: usize = 2048;
pub const MAX_CATEGORIES: usize = 8;
pub const MAX_SLUG_LEN: usize = 64;
pub const MAX_CATEGORY_LEN: usize = 64;
pub use crate::area::MAX_AREAS;

/// A stranger's offering is stored on an exchange owner's disk, so every field
/// has a bound.
pub const MAX_PAYEE_LEN: usize = 256;
/// The routing id of the owner's `catalog`, signed with the offering.
pub const MAX_SHOP_ADDRESS_LEN: usize = 256;
/// The routing id of the owner's `conversation`, signed with the offering.
pub const MAX_CONVERSATION_ADDRESS_LEN: usize = crate::person::MAX_ADDRESS_LEN;
pub const MAX_PAYMENT_METHODS: usize = 16;
pub const MAX_PAYMENT_METHOD_LEN: usize = 32;
pub const MAX_UNIT_LEN: usize = 32;
pub const MAX_SKU_LEN: usize = 64;
pub const MAX_SERVICE_LIST_ITEMS: usize = 32;
pub const MAX_SERVICE_LIST_ITEM_LEN: usize = 128;

/// The id prefix, so an offering id can never be mistaken for a record id or
/// a report id.
const INTENT_ID_PREFIX: &str = "int_";
pub const SLOT_ID_PREFIX: &str = "slot_";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum IntentStatus {
    Draft,
    Active,
    Withdrawn,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BookingTerms {
    pub lead_time_secs: u64,
    pub cancellation_window_secs: u64,
    pub max_per_booking: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PaymentModel {
    Fixed,
    PerHour,
    PerUnit,
    QuoteOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProductCondition {
    New,
    Used,
    Refurbished,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductDetail {
    /// Unit of measure code, lowercase `[a-z0-9-]`.
    pub unit: String,
    pub pack_size: u32,
    pub condition: ProductCondition,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sku: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceDetail {
    pub duration_secs: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub includes: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub excludes: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prerequisites: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ServiceLocation {
    AtGiver,
    AtReceiver,
    Remote,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AddressDisclosure {
    /// Carries the disclosure rule as data rather than as UI convention:
    /// the exact address is revealed only once an agreement needs it.
    OnAgreement,
    Public,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocationTerms {
    #[serde(rename = "where")]
    pub where_: ServiceLocation,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub service_area: Vec<Area>,
    pub address_disclosure: AddressDisclosure,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OpenTo {
    Anyone,
    Members,
    Referral,
    PastCounterparties,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelationshipTerms {
    pub open_to: OpenTo,
    /// The group's DID, required when `open_to == members`. Stating the
    /// rule, not enforcing it -- enforcement needs the membership
    /// credential.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub member_of: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceRecordTerms {
    pub issues_fulfilment_receipt: bool,
    /// Seconds; `0` means no stated warranty.
    pub warranty_secs: u64,
    /// Seconds the offering owner states it retains the record for.
    pub retention_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntentPayload {
    /// Stable across every version of this intent, content-derived from
    /// `(issuer, kind, slug)`. A new version supersedes the previous envelope
    /// and keeps this value.
    pub intent_id: String,
    /// `offer` (an offering) or `want`. Part of the id digest, so no version
    /// can change it.
    pub kind: IntentKind,
    pub slug: String,
    pub title: String,
    pub summary: String,
    pub lang: LangTag,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub translations: Vec<IntentTranslation>,
    /// Category codes, lowercase `[a-z0-9-]`. Usually from the base taxonomy
    /// (`crate::taxonomy`); a group may use its own code, so `validate` checks
    /// only the shape.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub categories: Vec<String>,
    /// Under the offering owner's own signature, so a stranger who verifies
    /// this offering can start a conversation with no exchange and no
    /// prior contact entry.
    pub conversation_address: String,
    /// The routing id of the owner's `catalog`. Offerings only. Optional until
    /// the profile fills it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shop_address: Option<String>,
    /// The routing id of the owner's `inbox`. Its presence is the owner's
    /// consent to be notified about matching intents.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inbox_address: Option<String>,
    pub status: IntentStatus,

    /// The Roym extension that books this offering. Absent for the plain
    /// enquiry flow.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extension: Option<ExtensionRef>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub booking: Option<BookingTerms>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price: Option<Price>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub accepts: Vec<AcceptEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub product: Option<ProductDetail>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub service: Option<ServiceDetail>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<LocationTerms>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relationship: Option<RelationshipTerms>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub service_record: Option<ServiceRecordTerms>,

    /// `confirm-first` (the default) or `instant`.
    #[serde(default, skip_serializing_if = "as_listed::is_default")]
    pub acceptance: Acceptance,
    /// The owner says the offering never runs out, so `instant` is allowed
    /// even when the offering books no slots.
    #[serde(default, skip_serializing_if = "as_listed::is_false")]
    pub not_limited: bool,
    /// Open instant agreements this offering may hold at one time.
    #[serde(
        default = "as_listed::default_instant_cap",
        skip_serializing_if = "as_listed::is_default_cap"
    )]
    pub instant_cap: u16,
    /// The texts and validity a quote built from this offering carries.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deal_terms: Option<OfferingDealTerms>,

    /// The offering's images, first one first. Offerings only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<ImageRef>,

    /// Values of the offering's attributes. Offerings only; a want states
    /// its required values in `want`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attributes: Vec<AttributeValue>,
    /// The buyable versions of the offering. Offerings only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variants: Vec<Variant>,

    /// Links to other records. Offerings only; left out when empty, so an
    /// offering without links signs the same bytes as before.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<links::IntentLink>,

    /// What a want needs, where and when, and what its author gives back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub want: Option<WantTerms>,
}

fn is_slug_char(c: char) -> bool {
    c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'
}

pub(crate) fn valid_token(s: &str, max: usize) -> bool {
    !s.is_empty() && s.len() <= max && s.chars().all(is_slug_char)
}

/// Whether `id` has the shape of an intent id: the `int_` prefix and the
/// record-id character and length rules.
pub(crate) fn is_intent_id(id: &str) -> bool {
    id.starts_with(INTENT_ID_PREFIX) && link::is_record_id(id)
}

impl IntentPayload {
    /// The areas an intent is matched and listed by: a want's one area, or
    /// an offering's service areas.
    #[must_use]
    pub fn areas(&self) -> Vec<Area> {
        match self.kind {
            IntentKind::Want => {
                self.want.as_ref().map(|want| vec![want.area.clone()]).unwrap_or_default()
            }
            IntentKind::Offer => {
                self.location.as_ref().map(|loc| loc.service_area.clone()).unwrap_or_default()
            }
        }
    }

    /// The time after which a want takes no bid; `None` for an offering.
    #[must_use]
    pub fn closes_at_secs(&self) -> Option<u64> {
        match self.kind {
            IntentKind::Want => self.want.as_ref().map(|want| want.closes_at_secs),
            IntentKind::Offer => None,
        }
    }

    pub fn validate(&self) -> Result<(), IntentError> {
        self.validate_common()?;
        self.validate_kind()?;
        match self.kind {
            IntentKind::Offer => {
                self.validate_extension()?;
                self.validate_price()?;
                self.validate_accepts()?;
                self.validate_offering_fields()?;
                // After the offering's own fields, so every refusal that
                // existed before this field keeps its place.
                images::validate(&self.images)?;
            }
            IntentKind::Want => self.validate_want()?,
        }
        self.validate_translations()?;
        self.validate_as_listed()?;
        if self.kind == IntentKind::Offer {
            attributes::check_shape(&self.attributes, attributes::MAX_ATTRIBUTES)?;
            variants::validate(self)?;
        }
        links::validate(&self.links)?;
        Ok(())
    }

    /// The fields both kinds hold, as today.
    fn validate_common(&self) -> Result<(), IntentError> {
        if self.intent_id.is_empty() {
            return Err(IntentError::OfferingIdEmpty);
        }
        if self.title.trim().is_empty() {
            return Err(IntentError::TitleEmpty);
        }
        if self.title.len() > MAX_TITLE_LEN {
            return Err(IntentError::TitleTooLong);
        }
        if self.summary.len() > MAX_SUMMARY_LEN {
            return Err(IntentError::SummaryTooLong);
        }
        if !valid_token(&self.slug, MAX_SLUG_LEN) {
            return Err(IntentError::SlugShape(self.slug.clone()));
        }
        if self.conversation_address.trim().is_empty() {
            return Err(IntentError::ConversationAddressEmpty);
        }
        if self.conversation_address.len() > MAX_CONVERSATION_ADDRESS_LEN {
            return Err(IntentError::ConversationAddressTooLong);
        }
        if let Some(address) = &self.shop_address
            && address.len() > MAX_SHOP_ADDRESS_LEN
        {
            return Err(IntentError::ShopAddressTooLong);
        }
        if let Some(address) = &self.inbox_address {
            if address.len() > MAX_SHOP_ADDRESS_LEN {
                return Err(IntentError::InboxAddressTooLong);
            }
            if !crate::person::is_did_key(address) {
                return Err(IntentError::InboxAddressNotDid(address.clone()));
            }
        }
        // A want states its own category count rule, so it keeps its code.
        if self.kind != IntentKind::Want && self.categories.len() > MAX_CATEGORIES {
            return Err(IntentError::TooManyCategories);
        }
        for category in &self.categories {
            if !valid_token(category, MAX_CATEGORY_LEN) {
                return Err(IntentError::CategoryShape(category.clone()));
            }
        }
        Ok(())
    }

    /// The blocks an offering holds and a want does not.
    fn validate_offering_fields(&self) -> Result<(), IntentError> {
        if let Some(prod) = &self.product {
            if !valid_token(&prod.unit, MAX_UNIT_LEN) {
                return Err(IntentError::UnitShape(prod.unit.clone()));
            }
            if prod.sku.as_ref().is_some_and(|s| s.len() > MAX_SKU_LEN) {
                return Err(IntentError::SkuTooLong);
            }
        }

        if let Some(svc) = &self.service {
            for (name, list) in [
                ("includes", &svc.includes),
                ("excludes", &svc.excludes),
                ("prerequisites", &svc.prerequisites),
            ] {
                if list.len() > MAX_SERVICE_LIST_ITEMS {
                    return Err(IntentError::ServiceListTooLong(name));
                }
                for item in list.iter() {
                    if item.len() > MAX_SERVICE_LIST_ITEM_LEN {
                        return Err(IntentError::ServiceListItemTooLong(name));
                    }
                }
            }
        }

        self.validate_location()?;
        self.validate_relationship()?;
        Ok(())
    }

    /// The shape of the extension an offering names. A stranger's exchange
    /// runs this too, so it needs no registry: the one rule on an id is a
    /// constant.
    fn validate_extension(&self) -> Result<(), IntentError> {
        let Some(ext) = &self.extension else {
            return Ok(());
        };
        if !valid_token(&ext.id, MAX_EXTENSION_ID_LEN) || ext.version == 0 {
            return Err(IntentError::ExtensionShape(ext.id.clone()));
        }
        if ext.id == SCHEDULING_EXTENSION && self.booking.is_none() {
            return Err(IntentError::BookingRequired);
        }
        Ok(())
    }

    fn validate_location(&self) -> Result<(), IntentError> {
        if let Some(loc) = &self.location {
            if loc.service_area.len() > MAX_AREAS {
                return Err(IntentError::TooManyAreas);
            }
            for a in &loc.service_area {
                a.validate()?;
            }
        }
        Ok(())
    }

    fn validate_relationship(&self) -> Result<(), IntentError> {
        if let Some(rel) = &self.relationship {
            match (&rel.open_to, &rel.member_of) {
                (OpenTo::Members, None) => return Err(IntentError::MemberOfRequired),
                (_, Some(did)) if !crate::person::is_did_key(did) => {
                    return Err(IntentError::MemberOfNotDid(did.clone()));
                }
                _ => {}
            }
        }
        Ok(())
    }
}

/// `content_digest("int_", {"issuer": issuer, "kind": kind, "slug": slug})`.
/// A clock-free identifier: the same content produces the same id on every
/// call and on both builds, and a second `intent.set` for the same slug of the
/// same kind is the edit path, not a duplicate. The kind is part of the digest,
/// so an offering and a want with one slug have two ids.
pub fn derive_intent_id(
    issuer: &str,
    kind: IntentKind,
    slug: &str,
) -> Result<String, EnvelopeError> {
    content_digest(INTENT_ID_PREFIX, &json!({ "issuer": issuer, "kind": kind, "slug": slug }))
}

/// One definition for the slot id, shared by the catalog that stores the
/// slot and the quote that names it, so a searcher can re-derive it from
/// signed fields.
pub fn derive_slot_id(
    intent_id: &str,
    start_secs: u64,
    end_secs: u64,
) -> Result<String, EnvelopeError> {
    content_digest(
        SLOT_ID_PREFIX,
        &json!({ "intent_id": intent_id, "start_secs": start_secs, "end_secs": end_secs }),
    )
}

/// Lowercases, keeps `[a-z0-9]`, collapses runs of anything else to `-`,
/// trims leading/trailing `-`, and truncates to [`MAX_SLUG_LEN`]. `None`
/// when nothing usable is left -- the caller answers `-32602` rather than
/// minting an identifier nobody can type.
#[must_use]
pub fn slug_from_title(title: &str) -> Option<String> {
    let mut out = String::new();
    let mut pending_dash = false;
    for ch in title.chars() {
        if out.len() >= MAX_SLUG_LEN {
            break;
        }
        let lc = ch.to_ascii_lowercase();
        if lc.is_ascii_lowercase() || lc.is_ascii_digit() {
            if pending_dash && !out.is_empty() && out.len() < MAX_SLUG_LEN {
                out.push('-');
            }
            pending_dash = false;
            if out.len() < MAX_SLUG_LEN {
                out.push(lc);
            }
        } else {
            pending_dash = true;
        }
    }
    let trimmed = out.trim_matches('-');
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

/// Re-export so a caller writing the box does not have to reach into
/// `area` for it.
pub use area::bounding_box;

/// One verification body, shared by `catalog.intent.verify` and the
/// exchange client -- so a stranger's offering is never verified twice by
/// two copies of the same logic that could quietly disagree. Pure: no
/// host, no storage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntentVerdict {
    pub verified: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// The stable refusal code, when the failure has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// `"good"` or `"unknown"` -- `crate::record::RevocationStatus` carries
    /// no serde impl of its own, and the wire shape is the word, not the
    /// enum. `Some` only when `verified`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revocation_status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub intent_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub record_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub issuer: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conversation_address: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<IntentStatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub issued_at_secs: Option<u64>,
    /// The envelope's own `supersedes` -- the prior version's `record_id`,
    /// when this one is an edit. `None` for an offering's first version, or
    /// when `verified` is `false`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub supersedes: Option<String>,
    /// Whether the offering can be agreed as listed, computed with the same
    /// rule the check of a listed offering uses. `Some` only when `verified`;
    /// a want is never agree-as-listed, so it answers `false`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub can_agree_as_listed: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payload: Option<IntentPayload>,
}

impl IntentVerdict {
    fn refused(reason: impl Into<String>) -> Self {
        Self::refused_with_code(reason, None)
    }

    fn refused_with_code(reason: impl Into<String>, code: Option<String>) -> Self {
        Self {
            verified: false,
            reason: Some(reason.into()),
            code,
            revocation_status: None,
            intent_id: None,
            record_id: None,
            issuer: None,
            conversation_address: None,
            status: None,
            issued_at_secs: None,
            supersedes: None,
            can_agree_as_listed: None,
            payload: None,
        }
    }
}

/// The word a stranger's evidence renders as. `crate::record::
/// RevocationStatus` carries no `Display`; this is the one place that
/// spells it out, so every caller renders the same word.
#[must_use]
pub fn revocation_status_word(status: crate::record::RevocationStatus) -> String {
    match status {
        crate::record::RevocationStatus::Good => "good",
        crate::record::RevocationStatus::Unknown => "unknown",
    }
    .to_string()
}

/// Checks a signed `offering` envelope on the caller's own node: signature,
/// record shape, `intent_id` derivability, and payload validity. Never
/// consults an exchange's own claim about any of this -- the searcher's
/// own node is the only party whose verdict counts.
#[must_use]
pub fn verify_envelope(envelope: &str, now_secs: u64) -> IntentVerdict {
    let verified =
        match crate::record::verify_json(envelope, &crate::record::VerifyOptions::new(now_secs)) {
            Ok(v) => v,
            Err(e) => return IntentVerdict::refused(e.to_string()),
        };
    if verified.record_type != crate::record::RECORD_INTENT || verified.version != INTENT_VERSION {
        return IntentVerdict::refused("not an intent record this build understands");
    }
    let payload: IntentPayload = match serde_json::from_value(verified.payload.clone()) {
        Ok(p) => p,
        Err(e) => return IntentVerdict::refused(format!("payload: {e}")),
    };
    if let Err(e) = payload.validate() {
        let code = e.code().map(str::to_string);
        return IntentVerdict::refused_with_code(e.to_string(), code);
    }
    if let Err(e) = payload.validate_times(verified.issued_at_secs) {
        let code = e.code().map(str::to_string);
        return IntentVerdict::refused_with_code(e.to_string(), code);
    }
    let expected_id = match derive_intent_id(&verified.issuer, payload.kind, &payload.slug) {
        Ok(id) => id,
        Err(e) => return IntentVerdict::refused(e.to_string()),
    };
    if payload.intent_id != expected_id {
        return IntentVerdict::refused(
            "intent_id is not derivable from the signature's own issuer",
        );
    }
    IntentVerdict {
        verified: true,
        reason: None,
        code: None,
        revocation_status: Some(revocation_status_word(verified.revocation_status)),
        intent_id: Some(payload.intent_id.clone()),
        record_id: Some(verified.record_id.clone()),
        issuer: Some(verified.issuer.clone()),
        conversation_address: Some(payload.conversation_address.clone()),
        status: Some(payload.status),
        issued_at_secs: Some(verified.issued_at_secs),
        supersedes: verified.supersedes.clone(),
        can_agree_as_listed: Some(as_listed::as_listed_ready(&payload).is_ok()),
        payload: Some(payload),
    }
}

#[cfg(test)]
mod tests;
