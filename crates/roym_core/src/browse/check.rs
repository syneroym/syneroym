//! The check a client runs on one browse result. It trusts only the signed
//! envelope, never the fields the source added.

use sha2::{Digest, Sha256};
use syneroym_signed_record::decode_base64url;

use crate::{
    browse::{
        BrowseItem, BrowseQuery, BrowseResult, ItemPrice, ResultCheck, Skip, Verdict, evaluate,
    },
    intent::IntentPayload,
    taxonomy::Taxonomy,
};

/// Checks one result against the payload this node verified. A variant id
/// the source named but the payload does not match is dropped.
pub fn check_result(
    query: &BrowseQuery,
    taxonomy: &Taxonomy,
    payload: &IntentPayload,
    issued_at_secs: u64,
    result: &BrowseResult,
) -> ResultCheck {
    let areas =
        payload.location.as_ref().map(|location| location.service_area.clone()).unwrap_or_default();
    let item = BrowseItem::from_payload(payload, issued_at_secs);
    let verdict = evaluate(query, taxonomy, &item, &areas, Skip::Nothing);
    let matches_query = verdict.is_match();
    let variant_ids = match &verdict {
        Verdict::Match { variant_ids: matched, .. } => result
            .variant_ids
            .iter()
            .filter(|id| matched.iter().any(|value| value == *id))
            .cloned()
            .collect(),
        _ => Vec::new(),
    };
    ResultCheck {
        verified: true,
        intent_id: payload.intent_id.clone(),
        title: payload.title.clone(),
        price: payload.price.as_ref().map(|price| ItemPrice {
            currency: price.currency.clone(),
            amount_minor: price.amount_minor,
        }),
        matches_query,
        variant_ids,
        thumb_ok: thumb_ok(payload, result),
    }
}

/// The bytes must hash to the signed thumbnail hash. A result with no
/// picture bytes has nothing to show, so it passes this check.
fn thumb_ok(payload: &IntentPayload, result: &BrowseResult) -> bool {
    let Some(thumb) = &result.thumb else { return true };
    let Some(image) = payload.images.first() else { return false };
    if thumb.hash != image.thumb_hash {
        return false;
    }
    let Some(data) = &thumb.data else { return true };
    let Ok(bytes) = decode_base64url(data) else { return false };
    hex(&Sha256::digest(&bytes)) == thumb.hash
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}
