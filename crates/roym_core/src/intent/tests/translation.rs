//! A service list translation keeps the original's number of items.

use super::*;
use crate::intent::{IntentError, IntentPayload, IntentTranslation, ServiceDetail};

fn with_lists(includes: Vec<String>, translated: Option<Vec<String>>) -> IntentPayload {
    let mut offering = core();
    offering.service = Some(ServiceDetail {
        duration_secs: 60,
        includes,
        excludes: Vec::new(),
        prerequisites: Vec::new(),
    });
    offering.translations = vec![IntentTranslation {
        lang: LangTag::parse("hi").expect("hi"),
        title: "झाड़ी काटना".to_string(),
        summary: String::new(),
        includes: translated,
        excludes: None,
        prerequisites: None,
    }];
    offering
}

#[test]
fn a_translated_list_must_have_the_same_number_of_items() {
    let offering = with_lists(
        vec!["clippings removed".to_string(), "ladders".to_string()],
        Some(vec!["कतरन हटाई".to_string()]),
    );
    assert_eq!(offering.validate(), Err(IntentError::ServiceListTranslation));
}

#[test]
fn a_left_out_list_passes() {
    let offering = with_lists(vec!["clippings removed".to_string()], None);
    assert!(offering.validate().is_ok());
}

#[test]
fn an_empty_list_passes_when_the_original_is_absent() {
    let offering = with_lists(Vec::new(), Some(Vec::new()));
    assert!(offering.validate().is_ok());
}

#[test]
fn a_list_is_refused_when_the_original_is_absent() {
    let offering = with_lists(Vec::new(), Some(vec!["कतरन हटाई".to_string()]));
    assert_eq!(offering.validate(), Err(IntentError::ServiceListTranslation));
}

#[test]
fn a_translated_item_has_the_same_byte_limit() {
    let offering = with_lists(
        vec!["clippings removed".to_string()],
        Some(vec!["x".repeat(MAX_SERVICE_LIST_ITEM_LEN + 1)]),
    );
    let refused = offering.validate().expect_err("refused");
    assert_eq!(refused, IntentError::ServiceListItemTooLong("includes"));
    assert_eq!(refused.code(), None);
}
