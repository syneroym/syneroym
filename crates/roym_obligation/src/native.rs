#![cfg(not(target_arch = "wasm32"))]
//! Native service wiring for the obligation service.

use std::fmt;

use serde_json::Value;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{dual_build, envelope::Response};
use syneroym_rpc::{
    CALL_RETRY_LATER_RPC_CODE, CallerContext, NativeInvocation, NativeResponse, NativeService,
    RpcError, RpcResult,
};

use crate::{api::WIRE_REACHABLE, app};

pub struct NativeObligation<H: AppHost + 'static> {
    service_id: String,
    host_for: Box<dyn Fn(CallerContext) -> H + Send + Sync>,
}

impl<H: AppHost + 'static> fmt::Debug for NativeObligation<H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NativeObligation")
            .field("service_id", &self.service_id)
            .finish_non_exhaustive()
    }
}

impl<H: AppHost + 'static> NativeObligation<H> {
    pub fn new(
        service_id: String,
        host_for: impl Fn(CallerContext) -> H + Send + Sync + 'static,
    ) -> Self {
        Self { service_id, host_for: Box::new(host_for) }
    }
}

#[async_trait::async_trait]
impl<H: AppHost + 'static> NativeService for NativeObligation<H> {
    async fn dispatch(&self, inv: NativeInvocation) -> RpcResult<NativeResponse> {
        let host = (self.host_for)(inv.caller);
        match inv.method.as_str() {
            "invoke" => {
                let req_str = dual_build::extract_request_param(&inv.params).ok_or_else(|| {
                    RpcError::InvalidParams("expected one string param".to_string())
                })?;
                match dual_build::handle_wire_invoke(&host, &req_str, WIRE_REACHABLE, app::invoke)
                    .await
                {
                    Ok(payload) => Ok(NativeResponse { payload: Value::String(payload) }),
                    Err(e) => Err(wire_rpc_error(e)),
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

fn wire_rpc_error(body: String) -> RpcError {
    let is_retry_later = serde_json::from_str::<Response>(&body)
        .ok()
        .and_then(|resp| resp.error)
        .is_some_and(|err| err.code == i64::from(CALL_RETRY_LATER_RPC_CODE));
    if is_retry_later {
        RpcError::Custom(CALL_RETRY_LATER_RPC_CODE, body, None)
    } else {
        RpcError::InternalError(body)
    }
}
