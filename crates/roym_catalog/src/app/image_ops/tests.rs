//! The refusal mapping of a blob store error and of the header walk. Both
//! builds call these one mapping, so one unit test covers the pair.

use serde_json::Value;
use syneroym_app_host::types::blob_store::BlobError;

use super::*;

fn error_data(response: Response) -> Value {
    response.error.expect("a refusal carries an error").data.expect("a refusal carries data")
}

#[test]
fn quota_exceeded_answers_storage_full() {
    let response = blob_error_response(BlobError::QuotaExceeded);
    let error = response.error.expect("a refusal carries an error");
    assert_eq!(error.code, -32602);
    assert_eq!(error.data, Some(json!({ "code": "storage-full" })));
}

#[test]
fn a_missing_blob_answers_image_part_unknown() {
    let error = blob_error_response(BlobError::NotFound).error.expect("a refusal");
    assert_eq!(error.code, -32602);
    assert_eq!(error.data, Some(json!({ "code": "image-part-unknown" })));
}

#[test]
fn an_internal_blob_error_is_an_internal_error() {
    let error =
        blob_error_response(BlobError::Internal("disk gone".to_string())).error.expect("a refusal");
    assert_eq!(error.code, -32603);
    assert!(error.data.is_none());
}

#[test]
fn the_walk_refusals_carry_their_code_and_which_image() {
    assert_eq!(
        error_data(scan_error_response(ImageError::TooLarge, "thumb")),
        json!({ "code": "image-too-large", "image": "thumb" })
    );
    assert_eq!(
        error_data(scan_error_response(ImageError::Metadata("APP1".to_string()), "full")),
        json!({ "code": "image-metadata", "segment": "APP1", "image": "full" })
    );
    assert_eq!(
        error_data(scan_error_response(ImageError::NotAnImage, "full")),
        json!({ "code": "image-type", "image": "full" })
    );
}

#[test]
fn an_image_refusal_names_its_code() {
    assert_eq!(error_data(image_not_found()), json!({ "code": "image-not-found" }));
}
