//! `exchange.shop-browse`: calls one shop's `shop.browse` and checks every
//! result on this node.
//!
//! The Hub has no copy of the browse evaluator. It asks its own node, which
//! makes the outbound call through `exchange`, then verifies each signed
//! offering and runs the shared check. The method is owner-only: it is not
//! in the service's admit table.

use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    browse::{self, BrowseQuery, BrowseResult, ResultCheck},
    clock,
    envelope::Response,
    exchange::DEFAULT_SOURCE_TIMEOUT_MS,
    intent::{self, MAX_SHOP_ADDRESS_LEN},
    method::{
        Reply,
        exchange::{BrowseSourceOutput, ShopBrowseInput},
    },
    services,
    taxonomy::{self, Taxonomy},
};

use super::{checked_page, remote_call, shop_call};

pub(crate) async fn shop_browse<H: AppHost>(
    host: &H,
    input: ShopBrowseInput,
) -> Reply<BrowseSourceOutput> {
    let ShopBrowseInput { shop_address, query } = input;
    if shop_address.trim().is_empty() || shop_address.len() > MAX_SHOP_ADDRESS_LEN {
        return Err(Response::invalid_params("shop_address is empty or too long"));
    }
    query.check().map_err(|error| error.response())?;
    let Some(taxonomy) = taxonomy::base() else {
        return Err(Response::internal_error("the base taxonomy did not load"));
    };
    let frame = json!({ "method": "shop.browse", "params": query }).to_string();
    let raw = match remote_call::call_remote(
        host,
        &shop_address,
        services::CATALOG,
        &frame,
        true,
        DEFAULT_SOURCE_TIMEOUT_MS,
    )
    .await
    {
        Ok(raw) => raw,
        Err(e) => return Err(shop_call::unreachable(&e)),
    };
    let now = clock::now_secs();
    checked_page::checked_page(
        &raw,
        &query,
        taxonomy,
        "shop-answer-too-large",
        "the shop answered more than this method may",
        |query, taxonomy, _answer, result| check_shop_result(query, taxonomy, result, now),
    )
}

fn check_shop_result(
    query: &BrowseQuery,
    taxonomy: &Taxonomy,
    result: &BrowseResult,
    now: u64,
) -> ResultCheck {
    let verdict = intent::verify_envelope(&result.envelope, now);
    if !verdict.verified {
        return ResultCheck::unverified(result.intent_id.clone());
    }
    let (Some(payload), Some(issuer), Some(issued_at_secs)) =
        (verdict.payload, verdict.issuer, verdict.issued_at_secs)
    else {
        return ResultCheck::unverified(result.intent_id.clone());
    };
    browse::check_result(query, taxonomy, &payload, issued_at_secs, result, Some(&issuer), now)
}
