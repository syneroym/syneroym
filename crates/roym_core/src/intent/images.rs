//! The shape rules of an offering's images. The record signs only what the
//! stored image holds, so a reference that disagrees with it is refused by
//! `intent.set` instead.

use std::collections::HashSet;

use crate::{
    image::{self, ImageRef, MAX_ALT_LEN, MAX_IMAGE_BYTES, MAX_IMAGE_SIDE, MAX_IMAGES},
    intent::IntentError,
};

/// Checks each reference's shape, and that no hash appears twice.
pub(crate) fn validate(images: &[ImageRef]) -> Result<(), IntentError> {
    if images.len() > MAX_IMAGES {
        return Err(IntentError::ImagesTooMany);
    }
    let mut seen = HashSet::with_capacity(images.len());
    for image_ref in images {
        check_one(image_ref, &mut seen).map_err(IntentError::ImageRefShape)?;
    }
    Ok(())
}

/// The first thing wrong with one reference. A message only: the record's
/// own rule, because none of these tells a client what to do next.
fn check_one(image_ref: &ImageRef, seen: &mut HashSet<String>) -> Result<(), String> {
    if !image::is_hash(&image_ref.hash) {
        return Err(format!("hash '{}' is not 64 lowercase hex characters", image_ref.hash));
    }
    if !image::is_hash(&image_ref.thumb_hash) {
        return Err(format!(
            "thumbnail hash '{}' is not 64 lowercase hex characters",
            image_ref.thumb_hash
        ));
    }
    if !(1..=MAX_IMAGE_SIDE).contains(&image_ref.width)
        || !(1..=MAX_IMAGE_SIDE).contains(&image_ref.height)
    {
        return Err(format!(
            "image '{}' has a width or height of 0 or over {MAX_IMAGE_SIDE}",
            image_ref.hash
        ));
    }
    if !(1..=MAX_IMAGE_BYTES).contains(&image_ref.bytes) {
        return Err(format!(
            "image '{}' has no bytes or more than {MAX_IMAGE_BYTES}",
            image_ref.hash
        ));
    }
    if image_ref.alt.len() > MAX_ALT_LEN {
        return Err(format!("image '{}' has alt text over {MAX_ALT_LEN} bytes", image_ref.hash));
    }
    if !image_ref.alt.is_empty() && image_ref.lang.is_none() {
        return Err(format!("image '{}' has alt text but no language", image_ref.hash));
    }
    if !seen.insert(image_ref.hash.clone()) {
        return Err(format!("image '{}' appears twice", image_ref.hash));
    }
    Ok(())
}
