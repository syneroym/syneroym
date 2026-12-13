//! Wire invocations of one service, on both builds. A call here arrived
//! from the network, so a method outside its service's admit table answers
//! its wire refusal.

use serde_json::{Value, json};
use syneroym_roym_core::services;
use syneroym_rpc::{CallerContext, JsonRpcRequest, NativeInvocation};

use super::{Harness, caller, did_for_service, unwrap_payload};

impl Harness {
    /// Drives one service's `invoke` as a call that arrived over the network
    /// from this node's own verified owner.
    pub(crate) async fn wire_invoke(
        &self,
        svc: services::Service,
        envelope: &Value,
    ) -> (Value, Value) {
        self.wire_invoke_as(svc, envelope, caller()).await
    }

    /// The same, with a chosen caller: a verified stranger, or one with no
    /// identity at all. Wasm goes through `execute_wasm_json_from_wire`, the
    /// native build through its `host_for_wire` instance.
    pub(crate) async fn wire_invoke_as(
        &self,
        svc: services::Service,
        envelope: &Value,
        who: CallerContext,
    ) -> (Value, Value) {
        let env_str = envelope.to_string();
        let req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            method: "invoke".to_string(),
            params: json!([env_str]),
            id: None,
            idempotency_key: None,
        };
        let wasm = match self
            .wasm
            .engine
            .execute_wasm_json_from_wire(
                &did_for_service(svc.name),
                svc.interface,
                &req,
                Some(who.clone()),
            )
            .await
        {
            Ok(v) => unwrap_payload(v),
            Err(e) => json!({ "error": { "code": -32603, "message": e.to_string() } }),
        };
        let native = self
            .wire_native
            .iter()
            .find(|(n, _)| *n == svc.name)
            .expect("wire instance")
            .1
            .dispatch(NativeInvocation {
                interface: svc.interface.to_string(),
                method: "invoke".to_string(),
                params: json!([env_str]),
                caller: who,
            })
            .await;
        let native = match native {
            Ok(resp) => unwrap_payload(resp.payload),
            Err(e) => json!({ "error": { "code": -32603, "message": e.to_string() } }),
        };
        (wasm, native)
    }
}
