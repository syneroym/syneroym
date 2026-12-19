use thiserror::Error;

use super::{
    MAX_ADDRESS_LEN, MAX_CATEGORIES, MAX_CATEGORY_LEN, MAX_DESCRIPTION_LEN, MAX_NOTICE_LEN,
    MAX_PAYEE_LEN, MAX_PAYMENT_METHOD_LEN, MAX_PAYMENT_METHODS, MAX_SCOPE_LEN, MAX_TERMS_TEXT_LEN,
};
use crate::{area::AreaError, as_listed::MAX_CONSENT_SECS, lang::TranslationError};

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TransactionError {
    #[error("latest_secs ({latest_secs}) is before earliest_secs ({earliest_secs})")]
    InvalidTimeWindow { earliest_secs: u64, latest_secs: u64 },

    #[error("address is only applicable when location is at-receiver")]
    AddressNotApplicable,

    #[error("address is over {MAX_ADDRESS_LEN} characters")]
    AddressTooLong,

    #[error("area: {0}")]
    Area(#[from] AreaError),

    #[error("scope is empty")]
    ScopeEmpty,

    #[error("scope is over {MAX_SCOPE_LEN} characters")]
    ScopeTooLong,

    #[error("currency '{0}' is not a currency code this build knows")]
    CurrencyUnknown(String),

    #[error("amount_minor ({0}) cannot be negative")]
    NegativeAmount(i64),

    #[error("tax_minor ({0}) cannot be negative")]
    NegativeTax(i64),

    #[error("fees_minor ({0}) cannot be negative")]
    NegativeFees(i64),

    #[error(
        "tax_minor ({tax_minor}) + fees_minor ({fees_minor}) exceeds amount_minor ({amount_minor})"
    )]
    BreakdownExceedsTotal { tax_minor: i64, fees_minor: i64, amount_minor: i64 },

    #[error("payee is empty")]
    PayeeEmpty,

    #[error("payee is over {MAX_PAYEE_LEN} characters")]
    PayeeTooLong,

    #[error("more than {MAX_PAYMENT_METHODS} payment methods")]
    TooManyPaymentMethods,

    #[error("payment method '{0}' is not 1..={MAX_PAYMENT_METHOD_LEN} chars of [a-z0-9-]")]
    PaymentMethodShape(String),

    #[error("cancellation_terms is empty")]
    CancellationTermsEmpty,

    #[error("cancellation_terms is over {MAX_TERMS_TEXT_LEN} characters")]
    CancellationTermsTooLong,

    #[error("refund_terms is empty")]
    RefundTermsEmpty,

    #[error("refund_terms is over {MAX_TERMS_TEXT_LEN} characters")]
    RefundTermsTooLong,

    #[error("dispute_path is empty")]
    DisputePathEmpty,

    #[error("dispute_path is over {MAX_TERMS_TEXT_LEN} characters")]
    DisputePathTooLong,

    #[error("quote_expires_at_secs must be non-zero")]
    QuoteExpiryZero,

    #[error("quote_id is empty")]
    QuoteIdEmpty,

    #[error("conversation is empty")]
    ConversationEmpty,

    #[error("sequence must be >= 1, got {0}")]
    InvalidSequence(u32),

    #[error("record_id '{0}' must start with 'rec_'")]
    InvalidRecordId(String),

    #[error("intent_id '{0}' must start with 'int_'")]
    InvalidIntentId(String),

    #[error("found_at '{0}' is not a valid did:key")]
    FoundAtInvalid(String),

    #[error("did '{0}' is not a valid did:key")]
    InvalidDid(String),

    #[error("counterparty and quote author cannot be the same DID")]
    SamePartyDid,

    #[error("enquiry_id is empty")]
    EnquiryIdEmpty,

    #[error("description is empty")]
    DescriptionEmpty,

    #[error("description is over {MAX_DESCRIPTION_LEN} characters")]
    DescriptionTooLong,

    #[error("description is required when as_listed is absent")]
    DescriptionRequired,

    #[error("an as-listed enquiry needs a intent_id")]
    AsListedNeedsOffering,

    #[error("as_listed.variant is not 1 to 32 characters of [a-z0-9-]")]
    VariantUnknown,

    #[error("as_listed.slot.slot_id does not match the id derived from intent_id and the window")]
    SlotDiffers,

    #[error(
        "as_listed.valid_until_secs ({valid_until_secs}) must be after issued_at_secs \
         ({issued_at_secs}) and at most {MAX_CONSENT_SECS} seconds later"
    )]
    ConsentWindowInvalid { issued_at_secs: u64, valid_until_secs: u64 },

    #[error("more than {MAX_CATEGORIES} categories")]
    TooManyCategories,

    #[error("category '{0}' is not 1..={MAX_CATEGORY_LEN} chars of [a-z0-9-]")]
    InvalidCategory(String),

    #[error("data_use_notice is empty")]
    DataUseNoticeEmpty,

    #[error("data_use_notice is over {MAX_NOTICE_LEN} characters")]
    DataUseNoticeTooLong,

    #[error("slot_id requires both intent_id and terms.schedule")]
    SlotNeedsOfferingAndSchedule,

    #[error("slot_id does not match the id derived from intent_id and terms.schedule")]
    SlotIdMismatch,

    #[error("viewed_via_mt is true, but viewed_lang is the language of the original terms")]
    ViewedMtOfOriginal,

    #[error("deal terms: {0}")]
    Deal(#[from] crate::deal::DealError),

    #[error(transparent)]
    Translation(#[from] TranslationError),
}

impl TransactionError {
    /// The stable code a client reads in `error.data.code`. Only the
    /// agree-as-listed refusals of an enquiry have one; the others are a
    /// message only.
    #[must_use]
    pub fn code(&self) -> Option<&'static str> {
        match self {
            Self::DescriptionRequired => Some("description-required"),
            Self::AsListedNeedsOffering => Some("as-listed-needs-offering"),
            Self::VariantUnknown => Some("variant-unknown"),
            Self::SlotDiffers => Some("slot-differs"),
            Self::FoundAtInvalid(_) => Some("found-at-invalid"),
            _ => None,
        }
    }
}
