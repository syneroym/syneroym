//! The image references an offering signs: their shape, and the limits at
//! their edge.

use super::{core, want_payload};
use crate::{
    image::{ImageRef, MAX_ALT_LEN, MAX_IMAGE_BYTES, MAX_IMAGE_SIDE, MAX_IMAGES, MediaType},
    intent::{IntentError, IntentKind},
    lang::LangTag,
};

fn hash(c: char) -> String {
    c.to_string().repeat(64)
}

fn image_ref() -> ImageRef {
    ImageRef {
        hash: hash('a'),
        media_type: MediaType::Jpeg,
        width: 1200,
        height: 900,
        bytes: 120_000,
        thumb_hash: hash('b'),
        alt: String::new(),
        lang: None,
    }
}

fn offering_with(images: Vec<ImageRef>) -> crate::intent::IntentPayload {
    let mut p = core();
    p.images = images;
    p
}

#[test]
fn nine_images_are_too_many() {
    let eight =
        (0..MAX_IMAGES).map(|i| ImageRef { hash: format!("{i:064x}"), ..image_ref() }).collect();
    assert!(offering_with(eight).validate().is_ok(), "eight images are allowed");

    let mut nine = (0..MAX_IMAGES)
        .map(|i| ImageRef { hash: format!("{i:064x}"), ..image_ref() })
        .collect::<Vec<_>>();
    nine.push(ImageRef { hash: hash('z'), ..image_ref() });
    assert_eq!(offering_with(nine).validate(), Err(IntentError::ImagesTooMany));
}

#[test]
fn a_want_cannot_hold_images() {
    let mut p = want_payload();
    p.images = vec![image_ref()];
    assert_eq!(p.validate(), Err(IntentError::FieldNotForKind("images")));
}

#[test]
fn an_image_ref_with_a_short_hash_is_refused() {
    let mut short = image_ref();
    short.hash = "abc".to_string();
    assert!(matches!(offering_with(vec![short]).validate(), Err(IntentError::ImageRefShape(_))));

    let mut upper = image_ref();
    upper.thumb_hash = hash('A');
    assert!(matches!(offering_with(vec![upper]).validate(), Err(IntentError::ImageRefShape(_))));
}

#[test]
fn an_image_ref_with_a_bad_size_is_refused() {
    for bytes in [0, MAX_IMAGE_BYTES + 1] {
        let bad = ImageRef { bytes, ..image_ref() };
        assert!(matches!(offering_with(vec![bad]).validate(), Err(IntentError::ImageRefShape(_))));
    }
    assert!(
        offering_with(vec![ImageRef { bytes: MAX_IMAGE_BYTES, ..image_ref() }]).validate().is_ok()
    );

    for side in [0, MAX_IMAGE_SIDE + 1] {
        let bad = ImageRef { width: side, ..image_ref() };
        assert!(matches!(offering_with(vec![bad]).validate(), Err(IntentError::ImageRefShape(_))));
    }
    assert!(
        offering_with(vec![ImageRef { height: MAX_IMAGE_SIDE, ..image_ref() }]).validate().is_ok()
    );
}

#[test]
fn a_duplicate_image_is_refused() {
    let one = image_ref();
    let mut second = image_ref();
    second.thumb_hash = hash('c');
    assert!(matches!(
        offering_with(vec![one.clone(), second]).validate(),
        Err(IntentError::ImageRefShape(_))
    ));
}

#[test]
fn a_long_alt_text_is_refused() {
    let lang = Some(LangTag::parse("en").unwrap());
    let longest = ImageRef { alt: "a".repeat(MAX_ALT_LEN), lang: lang.clone(), ..image_ref() };
    assert!(offering_with(vec![longest]).validate().is_ok(), "the limit itself is allowed");

    let long = ImageRef { alt: "a".repeat(MAX_ALT_LEN + 1), lang, ..image_ref() };
    assert!(matches!(offering_with(vec![long]).validate(), Err(IntentError::ImageRefShape(_))));
}

#[test]
fn alt_text_needs_a_language() {
    let no_lang = ImageRef { alt: "A cotton kurta".to_string(), lang: None, ..image_ref() };
    assert!(matches!(offering_with(vec![no_lang]).validate(), Err(IntentError::ImageRefShape(_))));
}

#[test]
fn an_image_with_no_alt_needs_no_language() {
    assert!(offering_with(vec![image_ref()]).validate().is_ok());
}

#[test]
fn an_offering_with_no_images_signs_the_same_bytes() {
    let p = core();
    assert_eq!(p.kind, IntentKind::Offer);
    let json = serde_json::to_value(&p).expect("the fixture serializes");
    assert!(json.get("images").is_none(), "an empty list is left out");

    let mut with_empty = json.clone();
    with_empty["images"] = serde_json::json!([]);
    let back: crate::intent::IntentPayload =
        serde_json::from_value(with_empty).expect("an empty list parses");
    assert_eq!(back, p);
    assert_eq!(serde_json::to_value(&back).expect("serializes"), json);
}
