//! The refusals an intent record's shape can give.

use crate::{
    area::AreaError,
    deal::MAX_DECLARED_VALUE_MINOR,
    intent::{
        MAX_AREAS, MAX_CATEGORIES, MAX_CATEGORY_LEN, MAX_CONVERSATION_ADDRESS_LEN, MAX_IMAGES,
        MAX_PAYEE_LEN, MAX_PAYMENT_METHOD_LEN, MAX_PAYMENT_METHODS, MAX_SERVICE_LIST_ITEM_LEN,
        MAX_SERVICE_LIST_ITEMS, MAX_SHOP_ADDRESS_LEN, MAX_SKU_LEN, MAX_SLUG_LEN, MAX_SUMMARY_LEN,
        MAX_TITLE_LEN, MAX_UNIT_LEN,
        as_listed::{MAX_INSTANT_CAP, MAX_OFFERING_QUOTE_VALID_SECS},
        links::MAX_LINKS,
        variants::{MAX_VARIANT_ID_LEN, MAX_VARIANTS},
    },
    lang::TranslationError,
    transaction::MIN_QUOTE_LIFETIME_SECS,
};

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
    #[error("inbox_address is longer than {MAX_SHOP_ADDRESS_LEN} bytes")]
    InboxAddressTooLong,
    #[error("inbox_address '{0}' is not a did:key")]
    InboxAddressNotDid(String),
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
    #[error("more than {max} attribute values")]
    TooManyAttributes { max: usize },
    #[error("attribute code '{0}' is not 1 to 64 characters of [a-z0-9-]")]
    AttributeCodeShape(String),
    #[error("attribute code '{0}' appears twice")]
    AttributeDuplicate(String),
    #[error("attribute '{0}' has an empty or too long text, or a number outside its range")]
    AttributeValueShape(String),
    #[error("the value of attribute '{code}' does not have the type the taxonomy gives it")]
    AttributeValue { code: String },
    #[error("more than {MAX_VARIANTS} variants")]
    VariantsTooMany,
    #[error(
        "variant id '{0}' is not 1 to {MAX_VARIANT_ID_LEN} characters of [a-z0-9-], or appears \
         twice"
    )]
    VariantIdShape(String),
    #[error("variant '{0}' has a label that is empty, too long or badly translated")]
    VariantLabelShape(String),
    #[error("variant '{0}' has a label whose languages are not the offering's")]
    VariantLabelLanguages(String),
    #[error("variant '{0}' needs an amount of 0 to {MAX_DECLARED_VALUE_MINOR}")]
    VariantAmount(String),
    #[error("an offering with variants needs a fixed price whose amount is the lowest variant")]
    VariantPrice,
    #[error("more than {MAX_LINKS} links")]
    LinksTooMany,
    #[error("link '{0}' is not a valid link this kind of record may carry")]
    LinkShape(String),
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
            Self::AttributeDuplicate(_) => Some("attribute-duplicate"),
            Self::AttributeValue { .. } => Some("attribute-value"),
            Self::VariantsTooMany => Some("variants-too-many"),
            Self::VariantIdShape(_) => Some("variant-id"),
            Self::VariantLabelShape(_) => Some("variant-label"),
            Self::VariantLabelLanguages(_) => Some("variant-label-languages"),
            Self::VariantAmount(_) | Self::VariantPrice => Some("variant-price"),
            Self::LinksTooMany => Some("links-too-many"),
            Self::LinkShape(_) => Some("link-shape"),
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

    /// The attribute a value refusal names in `error.data.attribute`.
    pub fn data_attribute(&self) -> Option<&str> {
        match self {
            Self::AttributeDuplicate(code) | Self::AttributeValue { code } => Some(code),
            _ => None,
        }
    }

    /// The variant a refusal names in `error.data.variant`.
    pub fn data_variant(&self) -> Option<&str> {
        match self {
            Self::VariantIdShape(id)
            | Self::VariantLabelShape(id)
            | Self::VariantLabelLanguages(id)
            | Self::VariantAmount(id) => Some(id),
            _ => None,
        }
    }

    /// The link a `link-shape` refusal names in `error.data.link`.
    pub fn data_link(&self) -> Option<&str> {
        match self {
            Self::LinkShape(link) => Some(link),
            _ => None,
        }
    }
}
