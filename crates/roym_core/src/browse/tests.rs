mod check;
mod check_result;
mod columns;
mod eval;
mod facets;
mod in_return;
mod intent_ids;
mod merge_parts;
mod page;
mod reads;
mod relevance;

use crate::{
    browse::BrowseItem,
    deal::{LocalText, MAX_DECLARED_VALUE_MINOR},
    intent::{
        Acceptance, AttributeValue, DEFAULT_INSTANT_CAP, IntentKind, IntentPayload, IntentStatus,
        PaymentModel, Price, Variant, attributes::AttributeScalar,
    },
    lang::LangTag,
    taxonomy::{self, Taxonomy},
};

pub(crate) fn base_taxonomy() -> &'static Taxonomy {
    taxonomy::base().expect("the base taxonomy parses")
}

pub(crate) fn payload(categories: &[&str]) -> IntentPayload {
    let lang = LangTag::parse("en").expect("en is a language tag");
    IntentPayload {
        intent_id: "int_sample".to_string(),
        kind: IntentKind::Offer,
        slug: "cotton-kurta".to_string(),
        title: "Cotton kurta".to_string(),
        summary: "Handloom cotton.".to_string(),
        lang: lang.clone(),
        translations: Vec::new(),
        categories: categories.iter().map(|code| code.to_string()).collect(),
        conversation_address: "did:key:zConversation".to_string(),
        shop_address: Some("did:key:zShop".to_string()),
        inbox_address: None,
        status: IntentStatus::Active,
        extension: None,
        booking: None,
        price: Some(Price {
            currency: "INR".to_string(),
            model: PaymentModel::Fixed,
            amount_minor: Some(1_000),
            tax_included: true,
            fees_minor: None,
        }),
        accepts: Vec::new(),
        product: None,
        service: None,
        location: None,
        relationship: None,
        service_record: None,
        acceptance: Acceptance::default(),
        not_limited: false,
        instant_cap: DEFAULT_INSTANT_CAP,
        deal_terms: None,
        images: Vec::new(),
        attributes: Vec::new(),
        variants: Vec::new(),
        links: Vec::new(),
        want: None,
    }
}

pub(crate) fn attribute(code: &str, value: AttributeScalar) -> AttributeValue {
    AttributeValue { code: code.to_string(), value }
}

pub(crate) fn variant(id: &str, amount_minor: i64) -> Variant {
    Variant {
        variant_id: id.to_string(),
        label: LocalText::plain(LangTag::parse("en").expect("en"), format!("Size {id}")),
        attributes: Vec::new(),
        amount_minor,
        sku: None,
    }
}

pub(crate) fn item(payload: &IntentPayload) -> BrowseItem {
    BrowseItem::from_payload(payload, 1_000)
}

pub(crate) fn max_amount() -> i64 {
    MAX_DECLARED_VALUE_MINOR
}
