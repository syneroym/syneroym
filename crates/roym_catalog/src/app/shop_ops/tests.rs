//! The pure decision that makes a stale owner entry harmless: an image is
//! served only when an owner's current `intents` row is an active offering
//! that names the hash.

use serde_json::json;

use super::*;

fn view(kind: IntentKind, status: IntentStatus, hashes: &[&str]) -> ServeView {
    ServeView { kind, status, image_hashes: hashes.iter().map(|h| (*h).to_string()).collect() }
}

const HASH: &str = "aa";

#[test]
fn an_active_offering_that_names_the_hash_is_served() {
    assert!(owner_serves(&view(IntentKind::Offer, IntentStatus::Active, &[HASH]), HASH));
}

#[test]
fn a_draft_or_withdrawn_offering_is_not_served() {
    assert!(!owner_serves(&view(IntentKind::Offer, IntentStatus::Draft, &[HASH]), HASH));
    assert!(!owner_serves(&view(IntentKind::Offer, IntentStatus::Withdrawn, &[HASH]), HASH));
}

#[test]
fn a_want_never_serves() {
    assert!(!owner_serves(&view(IntentKind::Want, IntentStatus::Active, &[HASH]), HASH));
}

#[test]
fn an_offering_that_does_not_name_the_hash_is_not_served() {
    assert!(!owner_serves(&view(IntentKind::Offer, IntentStatus::Active, &["bb"]), HASH));
}

#[test]
fn a_stale_owner_entry_is_never_served() {
    // The entry says the record shows the image, but the record's own
    // current version does not name it.
    assert!(!owner_serves(&view(IntentKind::Offer, IntentStatus::Active, &[]), HASH));
}

#[test]
fn a_row_written_before_images_parses_with_no_hashes() {
    let row = json!({
        "envelope": "{}",
        "record_id": "rec_1",
        "intent_id": "int_1",
        "kind": "offer",
        "slug": "cotton-kurta",
        "status": "active",
        "updated_at_secs": 10,
        "version_count": 1,
    });
    let view: ServeView = serde_json::from_value(row).expect("an older row parses");
    assert!(!owner_serves(&view, HASH));
}

#[test]
fn serve_view_ignores_the_other_row_fields() {
    let row = json!({
        "envelope": "{}",
        "record_id": "rec_1",
        "intent_id": "int_1",
        "kind": "offer",
        "slug": "cotton-kurta",
        "status": "active",
        "updated_at_secs": 10,
        "version_count": 3,
        "thumb_hash": "cc",
        "image_hashes": [HASH],
        "something_new": { "a": 1 },
    });
    let view: ServeView = serde_json::from_value(row).expect("unknown fields are ignored");
    assert!(owner_serves(&view, HASH));
}

#[test]
fn a_storefront_row_serves_only_a_hash_it_names() {
    let row = storefront_ops::StorefrontRow {
        envelope: "{}".to_string(),
        record_id: "rec_1".to_string(),
        updated_at_secs: 10,
        version_count: 1,
        image_hashes: vec![HASH.to_string()],
    };
    assert!(storefront_serves(&row, HASH));
    assert!(!storefront_serves(&row, "bb"));
}
