//! The offering fields that make "agree as listed" possible: how the owner
//! answers, how many instant agreements the offering may hold, and the texts
//! a quote built from the offering carries.
//!
//! Each field is left out of the signed payload at its default, so an offering
//! that sets none of them signs the same bytes it did before.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::{
    as_listed::translation_langs,
    deal::{LocalText, MAX_TERMS_TEXT_LEN},
    extension,
    intent::{
        AcceptEntry, IntentError, IntentKind, IntentPayload, IntentStatus, OpenTo, PaymentModel,
        Price, ServiceLocation,
    },
    transaction::MIN_QUOTE_LIFETIME_SECS,
};

#[cfg(test)]
mod tests;

/// The most open instant agreements one offering may hold.
pub const MAX_INSTANT_CAP: u16 = 500;
/// The cap an offering gets when it names none.
pub const DEFAULT_INSTANT_CAP: u16 = 20;
/// The longest a quote built from an offering may stay valid.
pub const MAX_OFFERING_QUOTE_VALID_SECS: u64 = 7 * 86_400;

/// Whether the owner answers a tap at once or confirms each one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Acceptance {
    Instant,
    #[default]
    ConfirmFirst,
}

/// When the money moves, relative to the work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PaymentTiming {
    BeforeWork,
    AfterWork,
}

/// The texts and the validity a quote built from this offering carries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OfferingDealTerms {
    pub cancellation_terms: LocalText,
    pub refund_terms: LocalText,
    pub dispute_path: LocalText,
    pub quote_valid_secs: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payment_timing: Option<PaymentTiming>,
}

pub(crate) fn is_false(value: &bool) -> bool {
    !*value
}

pub(crate) fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

pub(crate) const fn default_instant_cap() -> u16 {
    DEFAULT_INSTANT_CAP
}

pub(crate) fn is_default_cap(value: &u16) -> bool {
    *value == DEFAULT_INSTANT_CAP
}

/// Why an offering cannot become the terms of a quote without a person filling
/// the gaps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotComplete {
    PriceNotFixed,
    TaxNotIncluded,
    AtReceiver,
    SlotRequired,
    SlotNotOffered,
    /// The offering has variants, so a tap must name one.
    VariantRequired,
    /// The tap names a variant the offering version does not hold.
    VariantUnknown,
    /// The tap names a variant, but the offering offers none.
    VariantNotOffered,
    NoDealTerms,
    /// The offering names an extension this build does not know, so it cannot
    /// say what the owner's commitment would carry.
    ExtensionUnknown,
    OfferingNotActive,
    /// The offering takes no currency, or its currency entry names no payee,
    /// so a quote built from it cannot say who is paid.
    NoCurrencyAccepted,
    /// The record is a want, which a person never agrees as listed.
    NotAnOffering,
    QuoteTooLarge,
    /// The build mapped a field wrongly. It carries the `DealError` code, so a
    /// person sees a normal refusal instead of a quote that `quote.set` would
    /// refuse.
    Invalid(&'static str),
}

impl NotComplete {
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::PriceNotFixed => "price-not-fixed",
            Self::TaxNotIncluded => "tax-not-included",
            Self::AtReceiver => "at-receiver",
            Self::SlotRequired => "slot-required",
            Self::SlotNotOffered => "slot-not-offered",
            Self::VariantRequired => "variant-required",
            Self::VariantUnknown => "variant-unknown",
            Self::VariantNotOffered => "variant-not-offered",
            Self::NoDealTerms => "no-deal-terms",
            Self::ExtensionUnknown => "extension-unknown",
            Self::OfferingNotActive => "offering-not-active",
            Self::NoCurrencyAccepted => "no-currency-accepted",
            Self::NotAnOffering => "not-an-offering",
            Self::QuoteTooLarge => "quote-too-large",
            Self::Invalid(code) => code,
        }
    }
}

/// The offering-only part: what a directory can decide without a slot or a
/// clock. It runs the same first refusals as [`terms_from_offering`].
pub fn as_listed_ready(offering: &IntentPayload) -> Result<(), NotComplete> {
    ready(offering).map(|_| ())
}

/// The refusals that do not depend on the tap's slot.
pub(crate) fn ready(
    offering: &IntentPayload,
) -> Result<(&Price, &str, &[String], &OfferingDealTerms), NotComplete> {
    if offering.kind != IntentKind::Offer {
        return Err(NotComplete::NotAnOffering);
    }
    if offering.status != IntentStatus::Active {
        return Err(NotComplete::OfferingNotActive);
    }
    let price = fixed_price(offering)?;
    if !price.tax_included {
        return Err(NotComplete::TaxNotIncluded);
    }
    let (payee, methods) = currency_accepted(offering)?;
    if offering.location.as_ref().is_some_and(|l| l.where_ == ServiceLocation::AtReceiver) {
        return Err(NotComplete::AtReceiver);
    }
    let deal_terms = offering.deal_terms.as_ref().ok_or(NotComplete::NoDealTerms)?;
    if let Some(ext) = &offering.extension
        && !extension::is_known_workflow(ext)
    {
        return Err(NotComplete::ExtensionUnknown);
    }
    Ok((price, payee, methods, deal_terms))
}

fn fixed_price(offering: &IntentPayload) -> Result<&Price, NotComplete> {
    let price = offering.price.as_ref().ok_or(NotComplete::PriceNotFixed)?;
    if price.model != PaymentModel::Fixed || price.amount_minor.is_none() {
        return Err(NotComplete::PriceNotFixed);
    }
    Ok(price)
}

/// The `currency` entry, whose payee and methods the built terms use. An empty
/// payee is valid in the record but cannot be agreed as listed.
fn currency_accepted(offering: &IntentPayload) -> Result<(&str, &[String]), NotComplete> {
    let entry = offering.accepts.iter().find_map(|entry| match entry {
        AcceptEntry::Currency { methods, payee } => Some((payee.as_str(), methods.as_slice())),
        AcceptEntry::Eep | AcceptEntry::GoodsOrService { .. } => None,
    });
    match entry {
        Some((payee, methods)) if !payee.trim().is_empty() => Ok((payee, methods)),
        _ => Err(NotComplete::NoCurrencyAccepted),
    }
}

impl IntentPayload {
    /// The rules of the "agree as listed" section. Runs inside
    /// [`IntentPayload::validate`], so `intent.set` and every verifier
    /// apply them.
    pub(crate) fn validate_as_listed(&self) -> Result<(), IntentError> {
        if self.kind == IntentKind::Want {
            return Ok(());
        }
        if self.acceptance == Acceptance::Instant {
            if self.relationship.as_ref().map(|r| r.open_to) != Some(OpenTo::Anyone) {
                return Err(IntentError::InstantNotAllowed { reason: "not-open-to-anyone" });
            }
            let slot_offering =
                self.extension.as_ref().is_some_and(extension::is_known_workflow_with_reserve_hook);
            if !slot_offering && !self.not_limited {
                return Err(IntentError::InstantNotAllowed { reason: "not-limited-or-slot" });
            }
        }
        if !(1..=MAX_INSTANT_CAP).contains(&self.instant_cap) {
            return Err(IntentError::InstantCapRange(self.instant_cap));
        }
        let Some(terms) = &self.deal_terms else {
            return Ok(());
        };
        let offering_langs: HashSet<String> =
            self.translations.iter().map(|t| t.lang.to_string()).collect();
        for text in [&terms.cancellation_terms, &terms.refund_terms, &terms.dispute_path] {
            text.validate("deal_terms", MAX_TERMS_TEXT_LEN)?;
            if text.lang != self.lang || translation_langs(text) != offering_langs {
                return Err(IntentError::DealTermsLanguages);
            }
        }
        if !(MIN_QUOTE_LIFETIME_SECS..=MAX_OFFERING_QUOTE_VALID_SECS)
            .contains(&terms.quote_valid_secs)
        {
            return Err(IntentError::QuoteValidRange(terms.quote_valid_secs));
        }
        Ok(())
    }
}
