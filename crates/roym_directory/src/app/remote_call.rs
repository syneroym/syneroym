//! Bounded outbound calls from `directory` to another node's service.

use serde_json::{Value, json};
use syneroym_app_host::{
    AppHost,
    types::proxy::{CallOptions, CallTarget, ProxyError},
};
use syneroym_roym_core::{
    directory::DEFAULT_SOURCE_TIMEOUT_MS, envelope::Response, services::Service,
};
use syneroym_roym_federated_query as federated_query;

#[cfg(test)]
mod tests;

/// One bounded `invoke` call to another node's service.
pub(in crate::app) async fn call_remote<H: AppHost>(
    host: &H,
    target: &str,
    service: Service,
    frame: &str,
    idempotent: bool,
) -> Result<String, ProxyError> {
    host.call(
        CallTarget::Service(target.to_string()),
        service.interface.to_string(),
        "invoke".to_string(),
        json!([frame]).to_string(),
        Some(CallOptions {
            protocol: None,
            idempotent,
            timeout_ms: Some(DEFAULT_SOURCE_TIMEOUT_MS),
            routing_key: None,
            idempotency_key: None,
        }),
    )
    .await
}

/// Maps a proxy error to the reason word a directory source already uses.
pub(in crate::app) fn unreachable_reason(error: &ProxyError) -> String {
    let source = federated_query::map_proxy_error(error);
    serde_json::to_value(&source)
        .ok()
        .and_then(|value| value.get("kind").and_then(Value::as_str).map(str::to_string))
        .unwrap_or_default()
}

/// Refuses an answer that exceeds the method's raw-JSON byte cap.
pub(in crate::app) fn check_answer_cap(
    raw: &str,
    cap: usize,
    code: &str,
    message: &str,
) -> Result<(), Response> {
    if raw.len() > cap {
        return Err(Response::invalid_params(message)
            .with_data(json!({ "code": code, "bytes": raw.len(), "cap": cap })));
    }
    Ok(())
}
