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
    area::{self, Area, AreaError},
    deal::{ExtensionRef, MAX_EXTENSION_ID_LEN},
    extension::SCHEDULING_EXTENSION,
    image::{ImageRef, MAX_IMAGES},
    intent::as_listed::MAX_OFFERING_QUOTE_VALID_SECS,
    lang::{LangTag, TranslationError},
    transaction::MIN_QUOTE_LIFETIME_SECS,
};

pub mod as_listed;
pub mod images;
pub mod kind;
pub mod price;
pub mod size;
pub mod translation;
pub mod want;

pub use as_listed::{
    Acceptance, DEFAULT_INSTANT_CAP, MAX_INSTANT_CAP, OfferingDealTerms, PaymentTiming,
};
pub use kind::IntentKind;
pub use price::{AcceptEntry, Price};
pub use size::signed_payload_bytes;
pub use translation::IntentTranslation;
pub use want::{AttributeValue, Budget, GiveEntry, WantTerms};

pub const INTENT_VERSION: u32 = 1;
pub const MAX_TITLE_LEN: usize = 160;
pub const MAX_SUMMARY_LEN: usize = 2048;
pub const MAX_CATEGORIES: usize = 8;
pub const MAX_SLUG_LEN: usize = 64;
pub const MAX_CATEGORY_LEN: usize = 64;
pub use crate::area::MAX_AREAS;

/// A stranger's offering is stored on a directory owner's disk, so every field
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
    /// this offering can start a conversation with no directory and no
    /// prior contact entry.
    pub conversation_address: String,
    /// The routing id of the owner's `catalog`. Offerings only. Optional until
    /// the profile fills it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shop_address: Option<String>,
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

    /// What a want needs, where and when, and what its author gives back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub want: Option<WantTerms>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum IntentError {
    #[error("title is empty")]
    TitleEmpty,
    #[error("title is longer than {MAX_TITLE_LEN} bytes")]
    TitleTooLong,
    #[error("summary is longer than {MAX_SUMMARY_LEN} bytes")]
    SummaryTooLong,
    #[error("slug '{0}' is not 1..={MAX_SLUG_LEN} chars of [a-z0-9-]")]
    SlugShape(String),
    #[error("more than {MAX_CATEGORIES} categories")]
    TooManyCategories,
    #[error("more than {MAX_IMAGES} images")]
    ImagesTooMany,
    #[error("image: {0}")]
    ImageRefShape(String),
    #[error("category '{0}' is not 1..={MAX_CATEGORY_LEN} chars of [a-z0-9-]")]
    CategoryShape(String),
    #[error("conversation_address is empty")]
    ConversationAddressEmpty,
    #[error("conversation_address is longer than {MAX_CONVERSATION_ADDRESS_LEN} bytes")]
    ConversationAddressTooLong,
    #[error("intent_id is empty")]
    OfferingIdEmpty,
    #[error("currency '{0}' is not a currency code this build knows")]
    CurrencyUnknown(String),
    #[error("a price is required when an offering takes currency or names an extension")]
    PriceRequired,
    #[error(
        "extension '{0}' is not an id of 1..=32 chars of [a-z0-9-] with a version of 1 or more"
    )]
    ExtensionShape(String),
    #[error("booking terms are required when the offering names the scheduling extension")]
    BookingRequired,
    #[error("amount_minor is required for a non-quote-only payment model")]
    AmountMinorRequired,
    #[error("amount_minor must be absent for a quote-only payment model")]
    AmountMinorForbidden,
    #[error("more than {MAX_AREAS} service areas")]
    TooManyAreas,
    #[error("service area: {0}")]
    Area(#[from] AreaError),
    #[error("member_of is required when open_to is members")]
    MemberOfRequired,
    #[error("member_of '{0}' is not a did:key")]
    MemberOfNotDid(String),
    #[error("shop_address is longer than {MAX_SHOP_ADDRESS_LEN} bytes")]
    ShopAddressTooLong,
    #[error("payee is longer than {MAX_PAYEE_LEN} bytes")]
    PayeeTooLong,
    #[error("more than {MAX_PAYMENT_METHODS} payment methods")]
    TooManyPaymentMethods,
    #[error("payment method '{0}' is not 1..={MAX_PAYMENT_METHOD_LEN} chars of [a-z0-9-]")]
    PaymentMethodShape(String),
    #[error("unit '{0}' is not 1..={MAX_UNIT_LEN} chars of [a-z0-9-]")]
    UnitShape(String),
    #[error("sku is longer than {MAX_SKU_LEN} bytes")]
    SkuTooLong,
    #[error("{0} has more than {MAX_SERVICE_LIST_ITEMS} entries")]
    ServiceListTooLong(&'static str),
    #[error("an entry in {0} is longer than {MAX_SERVICE_LIST_ITEM_LEN} bytes")]
    ServiceListItemTooLong(&'static str),
    #[error("acceptance instant is not allowed: {reason}")]
    InstantNotAllowed { reason: &'static str },
    #[error("instant_cap must be 1..={MAX_INSTANT_CAP}, got {0}")]
    InstantCapRange(u16),
    #[error("deal terms texts must use the offering's language and translation languages")]
    DealTermsLanguages,
    #[error(
        "quote_valid_secs must be {MIN_QUOTE_LIFETIME_SECS}..={MAX_OFFERING_QUOTE_VALID_SECS}, \
         got {0}"
    )]
    QuoteValidRange(u64),
    #[error("a want is required for an intent of kind want")]
    WantRequired,
    #[error("field '{0}' is not allowed for this kind of intent")]
    FieldNotForKind(&'static str),
    #[error("more than 3 entries in the accepted or given resources")]
    AcceptsTooMany,
    #[error("two entries name the same resource kind")]
    AcceptsDuplicateKind,
    #[error("a goods-or-service entry needs 1 to 8 category codes")]
    AcceptsCategories,
    #[error("a want needs a description")]
    WantDescription,
    #[error("a want needs 1 to 8 categories")]
    WantCategories,
    #[error("a want needs 1 to 3 given resource kinds, one of each")]
    WantGives,
    #[error("a want's area must be approximate and never a box")]
    WantArea,
    #[error("a want's close time is in the past or more than 90 days ahead")]
    WantCloseTime,
    #[error("a want's window is backwards or more than 90 days after its close time")]
    WantWindow,
    #[error("a want's budget needs a known currency and an amount above zero")]
    WantBudget,
    #[error("a translated service list must have the original's number of items")]
    ServiceListTranslation,
    #[error("more than 16 required attributes")]
    TooManyAttributes,
    #[error("attribute code '{0}' is not 1 to 64 characters of [a-z0-9-]")]
    AttributeCodeShape(String),
    #[error("an attribute value must be 1 to 128 bytes")]
    AttributeValueLength,
    #[error(transparent)]
    Translation(#[from] TranslationError),
}

impl IntentError {
    /// The stable code a client reads in `error.data.code`. Only the
    /// refusals about the kind, the in-return terms and the extension have
    /// one; the others are a message only.
    pub fn code(&self) -> Option<&'static str> {
        match self {
            Self::PriceRequired => Some("price-required"),
            Self::ExtensionShape(_) => Some("extension-shape"),
            Self::BookingRequired => Some("booking-required"),
            Self::InstantNotAllowed { .. } => Some("instant-not-allowed"),
            Self::InstantCapRange(_) => Some("instant-cap-range"),
            Self::DealTermsLanguages => Some("deal-terms-languages"),
            Self::QuoteValidRange(_) => Some("quote-valid-range"),
            Self::WantRequired => Some("want-required"),
            Self::ImagesTooMany => Some("images-too-many"),
            Self::FieldNotForKind(_) => Some("field-not-for-kind"),
            Self::AcceptsTooMany => Some("accepts-too-many"),
            Self::AcceptsDuplicateKind => Some("accepts-duplicate-kind"),
            Self::AcceptsCategories => Some("accepts-categories"),
            Self::WantDescription => Some("want-description"),
            Self::WantCategories => Some("want-categories"),
            Self::WantGives => Some("want-gives"),
            Self::WantArea => Some("want-area"),
            Self::WantCloseTime => Some("want-close-time"),
            Self::WantWindow => Some("want-window"),
            Self::WantBudget => Some("want-budget"),
            Self::ServiceListTranslation => Some("service-list-translation"),
            _ => None,
        }
    }

    /// The field a `field-not-for-kind` refusal names in `error.data.field`.
    pub fn field(&self) -> Option<&'static str> {
        match self {
            Self::FieldNotForKind(field) => Some(field),
            _ => None,
        }
    }

    /// The detail a code such as `instant-not-allowed` carries in
    /// `error.data.reason`.
    pub fn reason(&self) -> Option<&'static str> {
        match self {
            Self::InstantNotAllowed { reason } => Some(reason),
            _ => None,
        }
    }
}

fn is_slug_char(c: char) -> bool {
    c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'
}

pub(crate) fn valid_token(s: &str, max: usize) -> bool {
    !s.is_empty() && s.len() <= max && s.chars().all(is_slug_char)
}

impl IntentPayload {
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

    /// The shape of the extension an offering names. A stranger's directory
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
/// directory client -- so a stranger's offering is never verified twice by
/// two copies of the same logic that could quietly disagree. Pure: no
/// host, no storage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntentVerdict {
    pub verified: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payload: Option<IntentPayload>,
}

impl IntentVerdict {
    fn refused(reason: impl Into<String>) -> Self {
        Self {
            verified: false,
            reason: Some(reason.into()),
            revocation_status: None,
            intent_id: None,
            record_id: None,
            issuer: None,
            conversation_address: None,
            status: None,
            issued_at_secs: None,
            supersedes: None,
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
/// consults a directory's own claim about any of this -- the searcher's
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
        return IntentVerdict::refused(e.to_string());
    }
    if let Err(e) = payload.validate_times(verified.issued_at_secs) {
        return IntentVerdict::refused(e.to_string());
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
        revocation_status: Some(revocation_status_word(verified.revocation_status)),
        intent_id: Some(payload.intent_id.clone()),
        record_id: Some(verified.record_id.clone()),
        issuer: Some(verified.issuer.clone()),
        conversation_address: Some(payload.conversation_address.clone()),
        status: Some(payload.status),
        issued_at_secs: Some(verified.issued_at_secs),
        supersedes: verified.supersedes.clone(),
        payload: Some(payload),
    }
}

#[cfg(test)]
mod tests;
