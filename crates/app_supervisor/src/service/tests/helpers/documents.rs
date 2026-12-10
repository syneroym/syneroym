use super::super::super::*;

pub(crate) fn decode_signed_document(payload: Value) -> SignedTopologyDocument {
    serde_json::from_value(payload).unwrap()
}
