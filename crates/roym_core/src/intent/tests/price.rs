//! The offering's price and the resources it accepts in return.

use super::*;
use crate::intent::{AcceptEntry, IntentError, Price};

fn with_accepts(entries: Vec<AcceptEntry>) -> IntentPayload {
    let mut offering = core();
    offering.accepts = entries;
    offering
}

fn currency() -> AcceptEntry {
    AcceptEntry::Currency { methods: vec!["cash".to_string()], payee: "A. Gardener".to_string() }
}

#[test]
fn four_accept_entries_are_too_many() {
    let offering = with_accepts(vec![currency(), AcceptEntry::Eep, currency(), AcceptEntry::Eep]);
    assert_eq!(offering.validate(), Err(IntentError::AcceptsTooMany));
}

#[test]
fn two_entries_of_one_kind_are_refused() {
    let offering = with_accepts(vec![AcceptEntry::Eep, AcceptEntry::Eep]);
    assert_eq!(offering.validate(), Err(IntentError::AcceptsDuplicateKind));
}

#[test]
fn a_currency_entry_needs_a_price() {
    let mut offering = core();
    offering.price = None;
    assert_eq!(offering.validate(), Err(IntentError::PriceRequired));
}

#[test]
fn an_extension_needs_a_price() {
    let mut offering = core();
    offering.price = None;
    offering.accepts.clear();
    offering.extension = Some(crate::deal::ExtensionRef { id: "one-shot".to_string(), version: 1 });
    assert_eq!(offering.validate(), Err(IntentError::PriceRequired));
}

#[test]
fn goods_entry_needs_one_to_eight_categories() {
    for categories in [Vec::new(), vec!["grain".to_string(); 9]] {
        let offering = with_accepts(vec![AcceptEntry::GoodsOrService { categories }]);
        assert_eq!(offering.validate(), Err(IntentError::AcceptsCategories));
    }
    let offering =
        with_accepts(vec![AcceptEntry::GoodsOrService { categories: vec!["bad cat".to_string()] }]);
    assert_eq!(offering.validate(), Err(IntentError::AcceptsCategories));
    let good = with_accepts(vec![AcceptEntry::GoodsOrService {
        categories: vec!["grain".to_string(), "rice".to_string()],
    }]);
    assert!(good.validate().is_ok());
}

#[test]
fn an_offering_with_a_price_and_no_accepts_is_valid() {
    let mut offering = core();
    offering.accepts.clear();
    assert!(offering.validate().is_ok());
}

#[test]
fn an_empty_payee_is_valid_in_the_record() {
    let mut offering = core();
    offering.accepts = vec![AcceptEntry::Currency { methods: Vec::new(), payee: String::new() }];
    assert!(offering.validate().is_ok());
}

#[test]
fn the_payee_and_methods_keep_their_limits() {
    let mut long_payee = core();
    long_payee.accepts =
        vec![AcceptEntry::Currency { methods: Vec::new(), payee: "p".repeat(MAX_PAYEE_LEN + 1) }];
    assert_eq!(long_payee.validate(), Err(IntentError::PayeeTooLong));

    let mut too_many = core();
    too_many.accepts = vec![AcceptEntry::Currency {
        methods: vec!["cash".to_string(); MAX_PAYMENT_METHODS + 1],
        payee: "A. Gardener".to_string(),
    }];
    assert_eq!(too_many.validate(), Err(IntentError::TooManyPaymentMethods));
}

#[test]
fn a_price_only_offering_may_name_no_currency() {
    let mut offering = core();
    offering.accepts.clear();
    offering.price = Some(Price {
        currency: "INR".to_string(),
        model: PaymentModel::QuoteOnly,
        amount_minor: None,
        tax_included: false,
        fees_minor: None,
    });
    assert!(offering.validate().is_ok());
}
