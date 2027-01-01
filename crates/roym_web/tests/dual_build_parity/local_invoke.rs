//! Local owner calls to a service's `invoke`, on both builds or on one.

use serde_json::{Value, json};
use syneroym_roym_core::services;
use syneroym_rpc::{JsonRpcRequest, NativeInvocation};

use super::{Harness, caller, did_for_service, unwrap_payload};

impl Harness {
    /// Drives one service's `invoke` as a local owner call on both builds,
    /// so a scenario can prove a local origin is admitted.
    pub(crate) async fn local_invoke(
        &self,
        svc: services::Service,
        envelope: &Value,
    ) -> (Value, Value) {
        let wasm = self.local_invoke_wasm(svc, envelope).await;
        (wasm, self.local_invoke_native(svc, envelope).await)
    }

    /// The same on the WASM build alone, for a scenario that times one build
    /// or must not ask twice.
    pub(crate) async fn local_invoke_wasm(
        &self,
        svc: services::Service,
        envelope: &Value,
    ) -> Value {
        let req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            method: "invoke".to_string(),
            params: json!([envelope.to_string()]),
            id: None,
            idempotency_key: None,
        };
        match self
            .wasm
            .engine
            .execute_wasm_json(&did_for_service(svc.name), svc.interface, &req, Some(caller()))
            .await
        {
            Ok(v) => unwrap_payload(v),
            Err(e) => json!({ "error": { "code": -32603, "message": e.to_string() } }),
        }
    }

    pub(crate) async fn local_invoke_native(
        &self,
        svc: services::Service,
        envelope: &Value,
    ) -> Value {
        let native_svc = self
            .native
            .services
            .get(svc.name)
            .unwrap_or_else(|| panic!("unknown service {}", svc.name));
        let native = native_svc
            .dispatch(NativeInvocation {
                interface: svc.interface.to_string(),
                method: "invoke".to_string(),
                params: json!([envelope.to_string()]),
                caller: caller(),
            })
            .await;
        match native {
            Ok(resp) => unwrap_payload(resp.payload),
            Err(e) => json!({ "error": { "code": -32603, "message": e.to_string() } }),
        }
    }
}
