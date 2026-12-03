//! The pure parts of the storefront write path: the hash list its image
//! owners are updated from.

use syneroym_roym_core::{
    image::{ImageRef, MediaType},
    lang::LangTag,
};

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
        lang: LangTag::parse("en").expect("a language tag"),
        about: None,
        images: vec![image("aa", "bb"), image("aa", "cc")],
        collections: Vec::new(),
        featured: Vec::new(),
        shop_address: "node-abc".to_string(),
    };
    assert_eq!(image_ops::owners::storefront_hashes(&payload), vec!["aa", "bb", "cc"]);
}
