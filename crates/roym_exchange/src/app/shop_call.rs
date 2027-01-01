//! `exchange.shop-call`: the one local method that calls another person's
//! shop.
//!
//! `exchange` is already the only Roym service that talks to a stranger's
//! node, so the outbound call lives here. The method is owner-only: it is not
//! in the service's admit table, so another node cannot use this one to make
//! this node call out.

use serde_json::json;
use syneroym_app_host::{AppHost, types::proxy::ProxyError};
use syneroym_roym_core::{
    envelope::Response,
    exchange::DEFAULT_SOURCE_TIMEOUT_MS,
    intent::MAX_SHOP_ADDRESS_LEN,
    method::{
        Reply,
        shop::{SHOP_CALL_METHODS, ShopAnswer, ShopCallInput},
    },
    services,
};

use super::{client_sources::remote_reply, remote_call};

/// One bounded call to a `shop.*` method on another node's `catalog`.
pub(crate) async fn shop_call<H: AppHost>(host: &H, input: ShopCallInput) -> Reply<ShopAnswer> {
    let ShopCallInput { shop_address, method, input: params } = input;
    let Some(&(_, cap)) = SHOP_CALL_METHODS.iter().find(|(name, _)| *name == method) else {
        return Err(Response::invalid_params("this shop method may not be called").with_data(
            json!({
                "code": "shop-method-not-allowed",
                "method": method,
            }),
        ));
    };
    if shop_address.trim().is_empty() || shop_address.len() > MAX_SHOP_ADDRESS_LEN {
        return Err(Response::invalid_params("shop_address is empty or too long"));
    }
    let frame = json!({ "method": method, "params": params }).to_string();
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
        Err(e) => return Err(unreachable(&e)),
    };
    remote_call::check_answer_cap(
        &raw,
        cap,
        "shop-answer-too-large",
        "the shop answered more than this method may",
    )?;
    remote_reply::<ShopAnswer>(&raw)
}

/// The call did not reach a shop. `reason` is the word an exchange source
/// already uses for the same failure.
pub(crate) fn unreachable(error: &ProxyError) -> Response {
    let reason = remote_call::unreachable_reason(error);
    Response::internal_error(format!("the shop could not be reached: {reason}"))
        .with_data(json!({ "code": "shop-unreachable", "reason": reason }))
}
