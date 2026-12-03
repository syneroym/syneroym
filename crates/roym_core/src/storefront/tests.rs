//! The shape rules of a storefront and its verification.

use syneroym_identity::{Identity, substrate};
use syneroym_signed_record::{Envelope, RecordDraft};

use super::*;
use crate::{deal::LocalText, record};

fn lang(code: &str) -> LangTag {
    LangTag::parse(code).expect("a language tag")
}

fn payload() -> StorefrontPayload {
    StorefrontPayload {
        name: "राम किराना".to_string(),
        lang: lang("hi"),
        about: Some(LocalText::plain(lang("hi"), "ताज़ी सब्ज़ियाँ")),
        images: Vec::new(),
        collections: Vec::new(),
        featured: Vec::new(),
        shop_address: "node-abc".to_string(),
    }
}

fn collection(name: &str, ids: Vec<String>) -> Collection {
    Collection { name: LocalText::plain(lang("hi"), name), intent_ids: ids }
}

fn intent_id(n: usize) -> String {
    format!("int_abc{n}")
}

#[test]
fn name_rows() {
    let mut valid = payload();
    valid.name = "a".repeat(MAX_SHOP_NAME_LEN);
    assert!(valid.validate().is_ok());
    for name in ["", "   ", &"a".repeat(MAX_SHOP_NAME_LEN + 1)] {
        let mut bad = payload();
        bad.name = name.to_string();
        assert_eq!(bad.validate().unwrap_err().code(), Some("storefront-name"));
    }
}

#[test]
fn about_rows() {
    let mut valid = payload();
    valid.about = Some(LocalText::plain(lang("hi"), "a".repeat(MAX_STOREFRONT_ABOUT_LEN)));
    assert!(valid.validate().is_ok());

    let mut wrong_lang = payload();
    wrong_lang.about = Some(LocalText::plain(lang("en"), "English"));
    assert_eq!(wrong_lang.validate().unwrap_err().code(), Some("storefront-about"));

    let mut too_long = payload();
    too_long.about = Some(LocalText::plain(lang("hi"), "a".repeat(MAX_STOREFRONT_ABOUT_LEN + 1)));
    assert_eq!(too_long.validate().unwrap_err().code(), Some("storefront-about"));
}

#[test]
fn sixteen_collections_pass_and_seventeen_do_not() {
    let mut valid = payload();
    valid.collections = (0..MAX_COLLECTIONS).map(|_| collection("Summer", Vec::new())).collect();
    assert!(valid.validate().is_ok());
    valid.collections.push(collection("Winter", Vec::new()));
    assert_eq!(valid.validate().unwrap_err().code(), Some("collections-too-many"));
}

#[test]
fn collection_rows() {
    let mut with_32 = payload();
    with_32.collections =
        vec![collection("Summer", (0..MAX_COLLECTION_INTENTS).map(intent_id).collect())];
    assert!(with_32.validate().is_ok());
    with_32.collections[0].intent_ids.push(intent_id(32));
    assert_eq!(with_32.validate().unwrap_err().code(), Some("collection-shape"));

    let mut twice = payload();
    twice.collections = vec![collection("Summer", vec![intent_id(1), intent_id(1)])];
    assert_eq!(twice.validate().unwrap_err().code(), Some("collection-shape"));

    let mut bad_id = payload();
    bad_id.collections = vec![collection("Summer", vec!["not-an-id".to_string()])];
    assert_eq!(bad_id.validate().unwrap_err().code(), Some("collection-shape"));

    let mut wrong_lang = payload();
    wrong_lang.collections =
        vec![Collection { name: LocalText::plain(lang("en"), "Summer"), intent_ids: Vec::new() }];
    assert_eq!(wrong_lang.validate().unwrap_err().code(), Some("collection-shape"));
    assert_eq!(wrong_lang.validate().unwrap_err().data_collection(), Some(0));
}

#[test]
fn featured_rows() {
    let mut valid = payload();
    valid.featured = (0..MAX_FEATURED).map(intent_id).collect();
    assert!(valid.validate().is_ok());

    let mut too_many = payload();
    too_many.featured = (0..=MAX_FEATURED).map(intent_id).collect();
    assert_eq!(too_many.validate().unwrap_err().code(), Some("featured-shape"));

    let mut twice = payload();
    twice.featured = vec![intent_id(1), intent_id(1)];
    assert_eq!(twice.validate().unwrap_err().code(), Some("featured-shape"));

    let mut bad_id = payload();
    bad_id.featured = vec!["x".to_string()];
    assert_eq!(bad_id.validate().unwrap_err().code(), Some("featured-shape"));
}

#[test]
fn a_storefront_round_trips() {
    let mut full = payload();
    full.collections = vec![collection("Summer", vec![intent_id(1), intent_id(2)])];
    full.featured = vec![intent_id(1)];
    let json = serde_json::to_string(&full).expect("the payload serializes");
    let back: StorefrontPayload = serde_json::from_str(&json).expect("the payload parses");
    assert_eq!(back, full);
}

fn sign(record_type: &str, subject: Option<&str>) -> (String, String) {
    let key = Identity::generate().expect("a key");
    let issuer = substrate::derive_did_key(&key.public_key());
    let subject = subject.unwrap_or(&issuer).to_string();
    let draft = RecordDraft {
        version: STOREFRONT_VERSION,
        record_type: record_type.to_string(),
        subject,
        payload: serde_json::to_value(payload()).expect("the payload is a value"),
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut envelope, bytes) =
        Envelope::unsigned(draft, issuer.clone(), None, 1_000).expect("an unsigned envelope");
    let signature = z32::encode(&key.sign(&bytes).to_bytes());
    envelope.attach_signature(signature).expect("a signature");
    (envelope.to_json().expect("json"), issuer)
}

#[test]
fn a_signed_storefront_verifies() {
    let (envelope, issuer) = sign(record::RECORD_STOREFRONT, None);
    let verdict = verify_envelope(&envelope, 1_000);
    assert!(verdict.verified, "{:?}", verdict.reason);
    assert_eq!(verdict.issuer.as_deref(), Some(issuer.as_str()));
    assert_eq!(verdict.payload.expect("a payload").name, payload().name);
}

#[test]
fn verify_refuses_a_subject_that_is_not_the_issuer() {
    let (envelope, _) = sign(record::RECORD_STOREFRONT, Some("did:key:zSomeoneElse"));
    let verdict = verify_envelope(&envelope, 1_000);
    assert!(!verdict.verified);
    assert!(verdict.reason.unwrap_or_default().contains("does not match its issuer"));
}

#[test]
fn verify_refuses_another_record_type() {
    let (envelope, _) = sign(record::RECORD_INTENT, None);
    let verdict = verify_envelope(&envelope, 1_000);
    assert!(!verdict.verified);
    assert!(verdict.reason.unwrap_or_default().contains("not a storefront record"));
}

#[test]
fn translations_may_differ_between_texts() {
    let mut payload = payload();
    let mut about = LocalText::plain(lang("hi"), "ताज़ी सब्ज़ियाँ");
    about.translations = vec![crate::deal::TextTranslation {
        lang: lang("en"),
        text: "Fresh vegetables".to_string(),
    }];
    payload.about = Some(about);
    payload.collections = vec![collection("Summer", Vec::new())];
    assert!(payload.validate().is_ok());
}
