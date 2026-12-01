//! The size measure is the one the signer bounds.

use syneroym_signed_record::canonicalize_json_value;

use super::*;

#[test]
fn the_measure_is_the_signers_measure() {
    let payload = core();
    let value = serde_json::to_value(&payload).expect("json");
    let expected = serde_json::to_vec(&canonicalize_json_value(&value)).expect("bytes").len();
    assert_eq!(signed_payload_bytes(&payload), expected);
}
