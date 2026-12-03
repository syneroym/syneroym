//! The record link grammar, checked against one file of vectors that any
//! other parser of the same grammar reads.

use serde::Deserialize;

use super::*;

#[derive(Debug, Deserialize)]
struct Vectors {
    valid: Vec<ValidRow>,
    invalid: Vec<InvalidRow>,
}

#[derive(Debug, Deserialize)]
struct ValidRow {
    text: String,
    owner_did: String,
    record_type: String,
    id: String,
}

#[derive(Debug, Deserialize)]
struct InvalidRow {
    text: String,
    error: String,
}

fn vectors() -> Vectors {
    serde_json::from_str(include_str!("vectors.json")).expect("the vectors parse")
}

#[test]
fn every_valid_vector_parses_and_formats_back() {
    for row in vectors().valid {
        let link = RecordLink::parse(&row.text).unwrap_or_else(|e| panic!("{}: {e}", row.text));
        assert_eq!(link.owner_did, row.owner_did);
        assert_eq!(link.record_type, row.record_type);
        assert_eq!(link.id, row.id);
        assert_eq!(link.to_string(), row.text);
    }
}

#[test]
fn every_invalid_vector_answers_its_error() {
    for row in vectors().invalid {
        let error = RecordLink::parse(&row.text).expect_err(&format!("{} parsed", row.text));
        assert_eq!(error.code(), row.error, "for '{}'", row.text);
    }
}

#[test]
fn a_did_keeps_its_case() {
    let text = "roym:did:key:AbCdEf/intent/main";
    let link = RecordLink::parse(text).expect("an upper-case key parses");
    assert_eq!(link.owner_did, "did:key:AbCdEf");
    assert_eq!(link.to_string(), text);
}

#[test]
fn intent_and_storefront_build_their_links() {
    let did = "did:key:z6MkExample";
    assert_eq!(
        RecordLink::intent(did, "int_abc").to_string(),
        "roym:did:key:z6MkExample/intent/int_abc"
    );
    let storefront = RecordLink::storefront(did);
    assert_eq!(storefront.id, STOREFRONT_ID);
    assert_eq!(storefront.to_string(), "roym:did:key:z6MkExample/storefront/main");
}
