#![cfg(not(target_arch = "wasm32"))]
//! Native service wiring for exchange service.

use std::fmt;

use serde_json::Value;
use syneroym_app_host::AppHost;
use syneroym_roym_core::dual_build::{extract_request_param, handle_wire_invoke};
use syneroym_rpc::{
    CallerContext, NativeInvocation, NativeResponse, NativeService, RpcError, RpcResult,
};

use crate::{api, app};

pub struct NativeExchange<H: AppHost + 'static> {
    service_id: String,
    host_for: Box<dyn Fn(CallerContext) -> H + Send + Sync>,
}

impl<H: AppHost + 'static> fmt::Debug for NativeExchange<H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NativeExchange")
            .field("service_id", &self.service_id)
            .finish_non_exhaustive()
    }
}

impl<H: AppHost + 'static> NativeExchange<H> {
    pub fn new(
        service_id: String,
        host_for: impl Fn(CallerContext) -> H + Send + Sync + 'static,
    ) -> Self {
        Self { service_id, host_for: Box::new(host_for) }
    }
}

#[async_trait::async_trait]
impl<H: AppHost + 'static> NativeService for NativeExchange<H> {
    async fn dispatch(&self, inv: NativeInvocation) -> RpcResult<NativeResponse> {
        let host = (self.host_for)(inv.caller);
        match inv.method.as_str() {
            "invoke" => {
                let req_str = extract_request_param(&inv.params).ok_or_else(|| {
                    RpcError::InvalidParams("expected one string param".to_string())
                })?;
                match handle_wire_invoke(&host, &req_str, api::QUEUED_WIRE, app::invoke).await {
                    Ok(payload) => Ok(NativeResponse { payload: Value::String(payload) }),
                    Err(e) => Err(syneroym_rpc::wire_rpc_error(e)),
                }
            }
            "status" => match app::status(&host).await {
                Ok(payload) => Ok(NativeResponse { payload: Value::String(payload) }),
                Err(e) => Err(RpcError::InternalError(e)),
            },
            other => Err(RpcError::MethodNotFound(other.to_string())),
        }
    }
}
