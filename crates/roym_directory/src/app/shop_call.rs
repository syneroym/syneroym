//! `directory.shop-call`: the one local method that calls another person's
//! shop.
//!
//! `directory` is already the only Roym service that talks to a stranger's
//! node, so the outbound call lives here. The method is owner-only: it is not
//! in the service's admit table, so another node cannot use this one to make
//! this node call out.

use serde_json::{Value, json};
use syneroym_app_host::{
    AppHost,
    types::proxy::{CallOptions, CallTarget, ProxyError},
};
use syneroym_roym_core::{
    directory::DEFAULT_SOURCE_TIMEOUT_MS,
    envelope::Response,
    intent::MAX_SHOP_ADDRESS_LEN,
    method::{
        Reply,
        shop::{SHOP_CALL_METHODS, ShopAnswer, ShopCallInput},
    },
    services,
};
use syneroym_roym_federated_query::map_proxy_error;

use super::client_sources::remote_reply;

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
    let raw = match host
        .call(
            CallTarget::Service(shop_address),
            services::CATALOG.interface.to_string(),
            "invoke".to_string(),
            json!([frame]).to_string(),
            Some(CallOptions {
                protocol: None,
                idempotent: true,
                timeout_ms: Some(DEFAULT_SOURCE_TIMEOUT_MS),
                routing_key: None,
                idempotency_key: None,
            }),
        )
        .await
    {
        Ok(raw) => raw,
        Err(e) => return Err(unreachable(&e)),
    };
    if raw.len() > cap {
        return Err(Response::invalid_params("the shop answered more than this method may")
            .with_data(
                json!({ "code": "shop-answer-too-large", "bytes": raw.len(), "cap": cap }),
            ));
    }
    remote_reply::<ShopAnswer>(&raw)
}

/// The call did not reach a shop. `reason` is the word a directory source
/// already uses for the same failure.
fn unreachable(error: &ProxyError) -> Response {
    let source = map_proxy_error(error);
    let reason = serde_json::to_value(&source)
        .ok()
        .and_then(|value| value.get("kind").and_then(Value::as_str).map(str::to_string))
        .unwrap_or_default();
    Response::internal_error(format!("the shop could not be reached: {reason}"))
        .with_data(json!({ "code": "shop-unreachable", "reason": reason }))
}
