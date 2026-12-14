//! Shared dual-build helpers for Roym services.

use std::future::Future;

use serde_json::Value;
use syneroym_app_host::AppHost;

use crate::{
    admit::WireRule,
    envelope::{Request, Response},
};

/// Parses an `invoke` request string, dispatches it through the app's own
/// handler, and encodes the response. The `Err` arm is reserved for a
/// request that could not be parsed at all.
pub async fn handle_invoke<'a, H, F, Fut>(
    host: &'a H,
    request: &str,
    f: F,
) -> Result<String, String>
where
    H: AppHost,
    F: FnOnce(&'a H, Request) -> Fut,
    Fut: Future<Output = Response>,
{
    let req: Request = match serde_json::from_str(request) {
        Ok(r) => r,
        Err(e) => return Err(format!("Invalid request JSON: {e}")),
    };
    let resp = f(host, req).await;
    serde_json::to_string(&resp).map_err(|e| format!("Serialization error: {e}"))
}

/// Reserved JSON-RPC error code for a wire refusal that asks the sender to
/// retry later without tripping the dedup fence. Mirrors
/// `syneroym_rpc::CALL_RETRY_LATER_RPC_CODE` so WASM guests need not link
/// `syneroym-rpc`.
pub const CALL_RETRY_LATER_RPC_CODE: i32 = -32089;

/// As [`handle_invoke`], but an error answer of a method in `wire` becomes the
/// `Err` arm, so the sender's router reads a refusal instead of a delivery.
/// Local methods keep the `Ok` arm: their callers read the error body.
/// `retry-later` and `rate-limited` wire refusals carry
/// [`CALL_RETRY_LATER_RPC_CODE`] so the router releases the fence and retries.
pub async fn handle_wire_invoke<'a, H, F, Fut>(
    host: &'a H,
    request: &str,
    wire: &[(&str, WireRule)],
    f: F,
) -> Result<String, String>
where
    H: AppHost,
    F: FnOnce(&'a H, Request) -> Fut,
    Fut: Future<Output = Response>,
{
    let req: Request = match serde_json::from_str(request) {
        Ok(r) => r,
        Err(e) => return Err(format!("Invalid request JSON: {e}")),
    };
    let is_wire = wire.iter().any(|(method, _)| *method == req.method);
    let mut resp = f(host, req).await;
    if is_wire
        && let Some(err) = resp.error.as_mut()
        && matches!(err.message.as_str(), "retry-later" | "rate-limited")
    {
        err.code = i64::from(CALL_RETRY_LATER_RPC_CODE);
    }
    let body = serde_json::to_string(&resp).map_err(|e| format!("Serialization error: {e}"))?;
    if is_wire && resp.error.is_some() { Err(body) } else { Ok(body) }
}

/// The same two parameter shapes `json_to_wasm_params` accepts on the WASM
/// side -- positional `["<json>"]` or named `{"request": "<json>"}` -- so
/// one client frame drives both builds. Lifted verbatim from the fixture's
/// `extract_request_param`.
pub fn extract_request_param(params: &Value) -> Option<String> {
    match params {
        Value::Array(items) => items.first()?.as_str().map(str::to_string),
        Value::Object(map) => map.get("request")?.as_str().map(str::to_string),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::testing::TestHost;

    #[tokio::test]
    async fn handle_wire_invoke_routes_wire_errors_to_err_and_keeps_local_errors_ok() {
        let host = TestHost::default();
        let table = &[("obligation.demand", WireRule::VerifiedOnly)];

        let wire_err = json!({ "method": "obligation.demand", "params": {} }).to_string();
        let res = handle_wire_invoke(&host, &wire_err, table, |_, _| async {
            Response::invalid_params("eep-unknown")
        })
        .await;
        let err_body = res.expect_err("wire error must be Err");
        let parsed: Response = serde_json::from_str(&err_body).unwrap();
        assert_eq!(parsed.error.unwrap().message, "eep-unknown");

        let local_err = json!({ "method": "obligation.issue", "params": {} }).to_string();
        let res = handle_wire_invoke(&host, &local_err, table, |_, _| async {
            Response::invalid_params("no-active-offering")
        })
        .await;
        let ok_body = res.expect("local error must stay Ok");
        let parsed: Response = serde_json::from_str(&ok_body).unwrap();
        assert_eq!(parsed.error.unwrap().message, "no-active-offering");

        let wire_ok = json!({ "method": "obligation.demand", "params": {} }).to_string();
        let res =
            handle_wire_invoke(&host, &wire_ok, table, |_, _| async { Response::ok(json!({})) })
                .await;
        let ok_body = res.expect("wire success must be Ok");
        let parsed: Response = serde_json::from_str(&ok_body).unwrap();
        assert_eq!(parsed.result, Some(json!({})));

        for code_msg in ["retry-later", "rate-limited"] {
            let res = handle_wire_invoke(&host, &wire_err, table, |_, _| async {
                Response::invalid_params(code_msg)
            })
            .await;
            let err_body = res.expect_err("retryable wire error must be Err");
            let parsed: Response = serde_json::from_str(&err_body).unwrap();
            let err = parsed.error.unwrap();
            assert_eq!(err.code, i64::from(CALL_RETRY_LATER_RPC_CODE));
            assert_eq!(err.message, code_msg);
        }

        let res = handle_wire_invoke(&host, &local_err, table, |_, _| async {
            Response::invalid_params("rate-limited")
        })
        .await;
        let ok_body = res.expect("local error must stay Ok");
        let parsed: Response = serde_json::from_str(&ok_body).unwrap();
        assert_eq!(parsed.error.unwrap().code, -32602);
    }
}
