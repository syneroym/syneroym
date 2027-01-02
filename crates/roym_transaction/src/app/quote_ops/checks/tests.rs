use serde_json::json;

use super::*;

const ISSUING: &str = "did:key:zIssuing";
const OTHER: &str = "did:key:zOther";

fn held(exchange: Option<&str>) -> IssuingHome {
    IssuingHome::Held(exchange.map(str::to_string))
}

#[test]
fn the_exchange_result_follows_the_issuing_deal() {
    let differs =
        |issuing: Option<&str>| HomeExchangeCheck::Differs { issuing: issuing.map(str::to_string) };
    let same = HomeExchangeCheck::Same { address: ISSUING.to_string() };
    let cases = [
        (IssuingHome::NotHeld, None, HomeExchangeCheck::NotChecked),
        (IssuingHome::NotHeld, Some(ISSUING), HomeExchangeCheck::NotChecked),
        (held(None), None, HomeExchangeCheck::None),
        (held(Some(ISSUING)), Some(ISSUING), same),
        (held(Some(ISSUING)), Some(OTHER), differs(Some(ISSUING))),
        (held(Some(ISSUING)), None, differs(Some(ISSUING))),
        (held(None), Some(OTHER), differs(None)),
    ];

    for (issuing, quoted, expected) in cases {
        assert_eq!(home_exchange(&issuing, quoted), expected, "{issuing:?} {quoted:?}");
    }
}

#[test]
fn a_category_shows_only_when_it_differs() {
    let agriculture = || Some("agriculture".to_string());

    assert_eq!(category(agriculture(), Some("agriculture")), None);
    assert_eq!(category(None, None), None);
    assert_eq!(
        category(agriculture(), Some("home-repair")),
        Some(CategoryDiffers { expected: agriculture() })
    );
    assert_eq!(category(agriculture(), None), Some(CategoryDiffers { expected: agriculture() }));
    assert_eq!(category(None, Some("agriculture")), Some(CategoryDiffers { expected: None }));
}

#[test]
fn the_stored_form_names_each_result() {
    let checks = QuoteChecks {
        home_exchange: Some(HomeExchangeCheck::NotChecked),
        category: Some(CategoryDiffers { expected: None }),
        ..QuoteChecks::default()
    };

    let written = serde_json::to_value(&checks).unwrap();

    assert_eq!(written, json!({ "home_exchange": { "kind": "not-checked" }, "category": {} }));
}
