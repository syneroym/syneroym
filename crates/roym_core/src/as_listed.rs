//! "Agree as listed": the enquiry's consent to one offering version, and the
//! one pure function that turns an offering into the terms of a quote.
//!
//! Both nodes call [`terms_from_offering`] on their own verified payload, so
//! the owner's quote and the counterparty's check cannot drift apart. A
//! refusal names the first thing the offering lacks, so the code a person
//! sees is stable.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

pub use crate::intent::as_listed::{NotComplete, as_listed_ready};
use crate::{
    category,
    deal::{
        Commitment, CommitmentKind, DealTerms, Details, ExtensionRef, LocalText, ResourceKind,
        TextTranslation, commitment_id,
    },
    disclosure::{MAX_DETAILS_DISCLOSURE_BYTES, MAX_RECORD_DISCLOSURE_BYTES},
    extension::{self, Manifest, SCHEDULING_EXTENSION, SCHEDULING_SLOT_SCHEMA},
    intent::{
        self, IntentPayload, PaymentTiming, Price, Variant, as_listed::ready,
        variants::MAX_VARIANT_ID_LEN,
    },
    lang::LangTag,
    money,
    transaction::{DealRole, QuoteLocation, TimeWindow, TransactionError},
};

#[cfg(test)]
mod tests;

/// How long a tap may hold. Seven days: a consent older than a week cannot
/// rest on terms the person still remembers reading.
pub const MAX_CONSENT_SECS: u64 = 7 * 86_400;

/// The counterparty's consent to one offering version, carried in the
/// enquiry under their own signature.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AsListed {
    /// The offering version the person agreed to.
    pub record_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<SlotChoice>,
    /// The variant the person chose, by `variant_id`. Required when the
    /// offering has variants.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant: Option<String>,
    /// The consent holds until then.
    pub valid_until_secs: u64,
}

/// The slot the person picked, with its window. The window travels with the
/// id because a slot id is a digest, so the time cannot be read back from it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SlotChoice {
    pub slot_id: String,
    pub window: TimeWindow,
}

impl AsListed {
    /// The checks that need no clock. `intent_id` is the enquiry's, which
    /// must be set for an as-listed enquiry.
    pub fn validate(&self, intent_id: Option<&str>) -> Result<(), TransactionError> {
        let Some(intent_id) = intent_id else {
            return Err(TransactionError::AsListedNeedsOffering);
        };
        if let Some(variant) = &self.variant
            && !intent::valid_token(variant, MAX_VARIANT_ID_LEN)
        {
            return Err(TransactionError::VariantUnknown);
        }
        if let Some(slot) = &self.slot {
            slot.window.validate()?;
            let expected = intent::derive_slot_id(
                intent_id,
                slot.window.earliest_secs,
                slot.window.latest_secs,
            )
            .map_err(|_| TransactionError::SlotDiffers)?;
            if slot.slot_id != expected {
                return Err(TransactionError::SlotDiffers);
            }
        }
        Ok(())
    }

    /// The consent must last at least one second past the signature and no
    /// more than [`MAX_CONSENT_SECS`].
    pub fn validate_consent(&self, issued_at_secs: u64) -> Result<(), TransactionError> {
        if self.valid_until_secs <= issued_at_secs
            || self.valid_until_secs > issued_at_secs.saturating_add(MAX_CONSENT_SECS)
        {
            return Err(TransactionError::ConsentWindowInvalid {
                issued_at_secs,
                valid_until_secs: self.valid_until_secs,
            });
        }
        Ok(())
    }
}

fn has_reserve_hook(ext: &ExtensionRef) -> bool {
    extension::registry().workflow(ext).is_some_and(Manifest::has_reserve_hook)
}

/// Builds the terms both nodes compare. `owner_did` is checked against the
/// payload's own `intent_id`, never copied.
pub fn terms_from_offering(
    offering: &IntentPayload,
    owner_did: &str,
    as_listed: &AsListed,
    now_secs: u64,
) -> Result<DealTerms, NotComplete> {
    let (price, payee, methods, deal_terms) = ready(offering)?;
    let reservation = offering.extension.as_ref().is_some_and(has_reserve_hook);
    let slot = match (as_listed.slot.as_ref(), reservation) {
        (None, true) => return Err(NotComplete::SlotRequired),
        (Some(_), false) => return Err(NotComplete::SlotNotOffered),
        (slot, _) => slot,
    };
    let derived = intent::derive_intent_id(owner_did, offering.kind, &offering.slug)
        .map_err(|_| NotComplete::Invalid("intent-id-mismatch"))?;
    if derived != offering.intent_id {
        return Err(NotComplete::Invalid("intent-id-mismatch"));
    }

    let variant = chosen_variant(offering, as_listed.variant.as_deref())?;
    let amount_minor = match variant {
        Some(v) => v.amount_minor,
        None => price.amount_minor.ok_or(NotComplete::Invalid("amount-minor-missing"))?,
    };
    let plain = money::plain_amount(amount_minor, &price.currency)
        .ok_or(NotComplete::Invalid("currency-unknown"))?;
    let amount_text = format!("{} {plain}", price.currency);

    let timing = deal_terms.payment_timing;
    let commitments = vec![
        owner_commitment(offering, slot, timing, amount_minor),
        counterparty_commitment(
            offering,
            price,
            payee,
            methods,
            timing,
            amount_minor,
            &amount_text,
        ),
    ];

    let terms = DealTerms {
        currency: price.currency.clone(),
        quote_expires_at_secs: now_secs.saturating_add(deal_terms.quote_valid_secs),
        home_exchange: None,
        category: category::deal_category(&offering.categories),
        commitments,
        intent_id: Some(offering.intent_id.clone()),
        scope: scope_of(offering, variant),
        cancellation_terms: deal_terms.cancellation_terms.clone(),
        refund_terms: deal_terms.refund_terms.clone(),
        dispute_path: deal_terms.dispute_path.clone(),
    };
    if let Err(e) = terms.validate() {
        return Err(NotComplete::Invalid(e.code()));
    }
    match terms.disclosure_size() {
        Ok(size)
            if size.total_bytes <= MAX_RECORD_DISCLOSURE_BYTES
                && size.details.iter().all(|(_, bytes)| *bytes <= MAX_DETAILS_DISCLOSURE_BYTES) =>
        {
            Ok(terms)
        }
        _ => Err(NotComplete::QuoteTooLarge),
    }
}

/// The join between an offering's title and a variant's label in the scope.
const VARIANT_JOIN: &str = " — ";

/// The variant a tap names. An offering with variants needs one of its own;
/// an offering without variants takes none.
fn chosen_variant<'a>(
    offering: &'a IntentPayload,
    named: Option<&str>,
) -> Result<Option<&'a Variant>, NotComplete> {
    match (offering.variants.is_empty(), named) {
        (true, None) => Ok(None),
        (true, Some(_)) => Err(NotComplete::VariantNotOffered),
        (false, None) => Err(NotComplete::VariantRequired),
        (false, Some(id)) => offering
            .variants
            .iter()
            .find(|v| v.variant_id == id)
            .map(Some)
            .ok_or(NotComplete::VariantUnknown),
    }
}

/// The offering title, joined with the variant's label in each language. The
/// join text is part of the contract: both nodes build the same value.
fn scope_of(offering: &IntentPayload, variant: Option<&Variant>) -> LocalText {
    let join = |title: &str, label: Option<&str>| match label {
        Some(label) => format!("{title}{VARIANT_JOIN}{label}"),
        None => title.to_string(),
    };
    LocalText {
        lang: offering.lang.clone(),
        text: join(&offering.title, variant.map(|v| v.label.text.as_str())),
        translations: offering
            .translations
            .iter()
            .map(|t| TextTranslation {
                lang: t.lang.clone(),
                text: join(&t.title, variant.map(|v| label_in(&v.label, &t.lang))),
            })
            .collect(),
    }
}

/// The label's text in one language. The variant check makes the translation
/// present on a verified offering; the original text is the fallback, so a
/// malformed payload never panics here.
fn label_in<'a>(label: &'a LocalText, lang: &LangTag) -> &'a str {
    if &label.lang == lang {
        return &label.text;
    }
    label
        .translations
        .iter()
        .find(|t| &t.lang == lang)
        .map_or(label.text.as_str(), |t| t.text.as_str())
}

/// The owner's side: the offering itself, the slot when there is one, and the
/// time the owner hands it over.
fn owner_commitment(
    offering: &IntentPayload,
    slot: Option<&SlotChoice>,
    timing: Option<PaymentTiming>,
    amount_minor: i64,
) -> Commitment {
    Commitment {
        commitment_id: commitment_id(0),
        giver: DealRole::QuoteAuthor,
        resource_kind: if slot.is_some() {
            ResourceKind::ServiceInSlot
        } else {
            ResourceKind::GoodsOrService
        },
        kind: CommitmentKind::Fulfilment,
        extension: offering.extension.clone(),
        after: if timing == Some(PaymentTiming::BeforeWork) {
            vec![commitment_id(1)]
        } else {
            Vec::new()
        },
        description: description_from_offering(offering),
        declared_value_minor: amount_minor,
        details: extension_details(offering, slot),
        window: slot.map(|s| s.window),
        location: offering.location.as_ref().map(|l| QuoteLocation {
            where_: l.where_,
            area: None,
            address: None,
        }),
        payee: None,
        payment_methods: None,
        tax_minor: None,
        fees_minor: None,
        eep: None,
    }
}

/// The counterparty's side: the money, the payee and the methods the offering
/// states.
fn counterparty_commitment(
    offering: &IntentPayload,
    price: &Price,
    payee: &str,
    methods: &[String],
    timing: Option<PaymentTiming>,
    amount_minor: i64,
    amount_text: &str,
) -> Commitment {
    Commitment {
        commitment_id: commitment_id(1),
        giver: DealRole::Counterparty,
        resource_kind: ResourceKind::Currency,
        kind: CommitmentKind::Currency,
        extension: None,
        after: if timing == Some(PaymentTiming::AfterWork) {
            vec![commitment_id(0)]
        } else {
            Vec::new()
        },
        description: LocalText {
            lang: offering.lang.clone(),
            text: amount_text.to_string(),
            translations: offering
                .translations
                .iter()
                .map(|t| TextTranslation { lang: t.lang.clone(), text: amount_text.to_string() })
                .collect(),
        },
        declared_value_minor: amount_minor,
        details: None,
        window: None,
        location: None,
        payee: Some(payee.to_string()),
        payment_methods: (!methods.is_empty()).then(|| methods.to_vec()),
        tax_minor: None,
        fees_minor: price.fees_minor,
        eep: None,
    }
}

/// The owner's `details` block. The scheduling extension carries the slot the
/// person picked. Any other workflow extension carries its first schema with
/// empty data: `DealTerms::validate` refuses a known extension with no block,
/// and an offering that names one must build a quote that `quote.set` accepts.
fn extension_details(offering: &IntentPayload, slot: Option<&SlotChoice>) -> Option<Details> {
    let ext = offering.extension.as_ref()?;
    if ext.id == SCHEDULING_EXTENSION {
        let slot = slot?;
        return Some(Details {
            extension: ext.id.clone(),
            schema: SCHEDULING_SLOT_SCHEMA.to_string(),
            data: serde_json::json!({
                "intent_id": offering.intent_id,
                "slot_id": slot.slot_id,
            }),
            extra: Vec::new(),
        });
    }
    let schema = extension::registry().workflow(ext)?.details.first()?;
    Some(Details {
        extension: ext.id.clone(),
        schema: schema.schema.clone(),
        data: serde_json::json!({}),
        extra: Vec::new(),
    })
}

/// The offering's own words as the quote's scope: the text and each
/// translation, with the title standing in for an empty summary.
fn description_from_offering(offering: &IntentPayload) -> LocalText {
    LocalText {
        lang: offering.lang.clone(),
        text: non_empty_or(&offering.summary, &offering.title).to_string(),
        translations: offering
            .translations
            .iter()
            .map(|t| TextTranslation {
                lang: t.lang.clone(),
                text: non_empty_or(&t.summary, &t.title).to_string(),
            })
            .collect(),
    }
}

fn non_empty_or<'a>(text: &'a str, fallback: &'a str) -> &'a str {
    if text.trim().is_empty() { fallback } else { text }
}

/// The set of a `LocalText`'s translation languages, for comparison with the
/// offering's own set.
#[must_use]
pub fn translation_langs(text: &LocalText) -> HashSet<String> {
    text.translations.iter().map(|t| t.lang.to_string()).collect()
}
