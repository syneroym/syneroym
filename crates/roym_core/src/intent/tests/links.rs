//! The shape rules of an offering's links.

use super::*;
use crate::intent::links::IntentLink;

fn link(relation: &str, target: &str, hint: Option<&str>) -> IntentLink {
    IntentLink {
        relation: relation.to_string(),
        link: target.to_string(),
        shop_address: hint.map(str::to_string),
    }
}

const OTHER: &str = "roym:did:key:zOther/intent/int_other";

#[test]
fn sixteen_links_pass_and_seventeen_do_not() {
    let mut links: Vec<IntentLink> = (0..16)
        .map(|i| link("related", &format!("roym:did:key:zOther/intent/int_{i}"), None))
        .collect();
    let mut payload = core();
    payload.links = links.clone();
    assert!(payload.validate().is_ok());
    links.push(link("related", OTHER, None));
    payload.links = links;
    assert_eq!(payload.validate().unwrap_err().code(), Some("links-too-many"));
}

#[test]
fn each_link_shape_is_refused() {
    let cases = [
        link("Related", OTHER, None),
        link("related", "not-a-link", None),
        link("related", OTHER, Some(" ")),
        link("related", OTHER, Some(&"x".repeat(257))),
    ];
    for bad in cases {
        let mut payload = core();
        payload.links = vec![bad];
        let error = payload.validate().unwrap_err();
        assert_eq!(error.code(), Some("link-shape"), "{error}");
    }
    let mut payload = core();
    payload.links = vec![link("related", OTHER, None), link("related", OTHER, None)];
    assert_eq!(payload.validate().unwrap_err().code(), Some("link-shape"));
}

#[test]
fn a_link_shape_refusal_names_the_link() {
    let mut payload = core();
    payload.links = vec![link("related", "not-a-link", None)];
    let error = payload.validate().unwrap_err();
    assert_eq!(error.data_link(), Some("not-a-link"));
}

#[test]
fn a_want_with_links_is_refused() {
    let mut payload = want_payload();
    payload.links = vec![link("related", OTHER, None)];
    let error = payload.validate().unwrap_err();
    assert_eq!(error.code(), Some("field-not-for-kind"));
    assert_eq!(error.field(), Some("links"));
}

#[test]
fn an_offering_without_links_signs_the_same_bytes() {
    let payload = core();
    let json = serde_json::to_value(&payload).expect("the payload is a value");
    assert!(json.get("links").is_none(), "an empty links list is left out");
}

#[test]
fn the_existing_refusals_come_first() {
    let mut payload = core();
    payload.title = String::new();
    payload.links = vec![link("related", "not-a-link", None)];
    assert_eq!(payload.validate().unwrap_err(), IntentError::TitleEmpty);
}
