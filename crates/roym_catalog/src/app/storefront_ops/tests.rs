//! The pure parts of the storefront write path: the hash list its image
//! owners are updated from.

use serde_json::json;
use syneroym_roym_core::image::{ImageRef, MediaType};

use super::*;

fn image(hash: &str, thumb: &str) -> ImageRef {
    ImageRef {
        hash: hash.to_string(),
        media_type: MediaType::Jpeg,
        width: 10,
        height: 10,
        bytes: 100,
        thumb_hash: thumb.to_string(),
        alt: String::new(),
        lang: None,
    }
}

#[test]
fn a_storefront_names_each_image_and_thumbnail_once() {
    let payload = StorefrontPayload {
        name: "Shop".to_string(),
        lang: syneroym_roym_core::lang::LangTag::parse("en").expect("a language tag"),
        about: None,
        images: vec![image("aa", "bb"), image("aa", "cc")],
        collections: Vec::new(),
        featured: Vec::new(),
        shop_address: "node-abc".to_string(),
    };
    assert_eq!(image_ops::owners::storefront_hashes(&payload), vec!["aa", "bb", "cc"]);
}

#[test]
fn a_row_written_before_images_parses_with_no_hashes() {
    let row = json!({
        "envelope": "{}",
        "record_id": "rec_1",
        "updated_at_secs": 10,
        "version_count": 1,
    });
    let parsed: StorefrontRow = serde_json::from_value(row).expect("an older row parses");
    assert!(parsed.image_hashes.is_empty());
}
