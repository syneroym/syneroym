//! The check a client runs on one browse result. It trusts only the signed
//! envelope, never the fields the source added.

use syneroym_signed_record::decode_base64url;

use crate::{
    as_listed::as_listed_ready,
    browse::{
        AreaMatch, BrowseItem, BrowseQuery, BrowseResult, ItemPrice, ResultCheck, Skip, Verdict,
        evaluate, item_area_match,
    },
    image,
    intent::{IntentKind, IntentPayload},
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
    issuer: Option<&str>,
    now_secs: u64,
) -> ResultCheck {
    let areas = payload.areas();
    let item = BrowseItem::from_payload(payload, issued_at_secs);
    let verdict = evaluate(query, taxonomy, &item, &areas, Skip::Nothing, now_secs);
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
    let is_want = payload.kind == IntentKind::Want;
    ResultCheck {
        verified: true,
        intent_id: payload.intent_id.clone(),
        issuer: issuer.map(str::to_string),
        title: payload.title.clone(),
        price: if is_want {
            None
        } else {
            payload.price.as_ref().map(|price| ItemPrice {
                currency: price.currency.clone(),
                amount_minor: price.amount_minor,
            })
        },
        area_match: item_area_match(query, &item, &areas).unwrap_or(AreaMatch::NoAreaStated),
        shop_address: if is_want { None } else { payload.shop_address.clone() },
        can_agree_as_listed: !is_want && as_listed_ready(payload).is_ok(),
        matches_query,
        variant_ids,
        thumb_ok: thumb_ok(payload, result),
        membership: None,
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
    image::sha256_hex(&bytes) == thumb.hash
}
