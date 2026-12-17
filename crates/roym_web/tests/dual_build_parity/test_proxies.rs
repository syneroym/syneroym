use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use serde_json::Value;
use syneroym_rpc::{
    AuthLevel, CallerContext, JsonRpcRequest, NativeInvocation, NativeService, ProxyError,
    ProxyRequest, ServiceProxy, SessionContext,
};
use syneroym_sandbox_wasm::AppSandboxEngine;

use super::{custom_caller, did_for_service, trust_harness};

/// The identity a fan-out `find` / `publish-to-source` call presents to a
/// *foreign* node over the wire -- deliberately not this node's own owner,
/// so a publication limiter (keyed on the verified connection identity) sees
/// a distinct party.
pub(crate) fn foreign_searcher_caller() -> CallerContext {
    custom_caller("did:key:zForeignSearcher")
}

/// A wire caller with no verified identity -- `AuthLevel::System` maps to
/// `CallerOrigin::Anonymous` (only `Delegated` / `Ucan` map to `Verified`).
pub(crate) fn anon_wire_caller() -> CallerContext {
    CallerContext {
        caller_did: String::new(),
        app_instance: None,
        session: SessionContext::default(),
        auth: AuthLevel::System,
        proof: None,
        on_behalf_did: None,
        delivery: None,
    }
}

/// Maps a fan-out source DID onto the instance it stands for and whether the
/// call arrives anonymously. `hForeignWire` / `hForeignAnon` reach this
/// node's own directory over a genuine wire round trip; `hForeignWire2`
/// reaches the second, independently-stored directory; `hForeignShop` and
/// `hForeignShopAnon` reach this node's own `catalog`, as a buyer's node
/// reaches a shop. `hForeign` is intentionally absent: it keeps its existing
/// local routing so the earlier client-half scenarios that use it are
/// unchanged.
pub(crate) fn foreign_wire_route(target: &str) -> Option<(String, bool)> {
    match target {
        "did:key:hForeignWire" => Some((did_for_service("directory"), false)),
        "did:key:hForeignAnon" => Some((did_for_service("directory"), true)),
        "did:key:hForeignWire2" => Some((did_for_service("directory2"), false)),
        "did:key:hForeignWire2Anon" => Some((did_for_service("directory2"), true)),
        "did:key:hForeignShop" => Some((did_for_service("catalog"), false)),
        "did:key:hForeignShopAnon" => Some((did_for_service("catalog"), true)),
        _ => None,
    }
}

#[derive(Debug)]
pub(crate) struct TestWasmServiceProxy {
    pub(crate) engine: Arc<AppSandboxEngine>,
    pub(crate) invocations: AtomicUsize,
}

#[async_trait::async_trait]
impl ServiceProxy for TestWasmServiceProxy {
    async fn invoke(&self, request: ProxyRequest) -> Result<Value, ProxyError> {
        self.invocations.fetch_add(1, Ordering::SeqCst);
        let target = request.target_service.as_str();

        if let Some(canned) = trust_harness::canned_source_response(target, &request.params).await {
            return Ok(canned);
        }

        if let Some((service_id, anon)) = foreign_wire_route(target) {
            let caller = if anon { anon_wire_caller() } else { foreign_searcher_caller() };
            let rpc_req = JsonRpcRequest {
                jsonrpc: "2.0".to_string(),
                method: request.method,
                params: request.params,
                id: None,
                idempotency_key: request.idempotency_key,
            };
            return self
                .engine
                .execute_wasm_json_from_wire(
                    &service_id,
                    &request.interface,
                    &rpc_req,
                    Some(caller),
                )
                .await
                .map_err(|e| ProxyError::Internal(e.to_string()));
        }

        let service_id = if target == "did:key:hForeign" {
            did_for_service("directory")
        } else {
            target.to_string()
        };

        if service_id.contains("unbound") {
            return Err(ProxyError::ServiceNotFound("unbound".to_string()));
        }
        if service_id.contains("timeout") {
            return Err(ProxyError::Timeout(Duration::from_secs(30)));
        }

        let rpc_req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            method: request.method,
            params: request.params,
            id: None,
            idempotency_key: request.idempotency_key,
        };

        let res = self
            .engine
            .execute_wasm_json(&service_id, &request.interface, &rpc_req, Some(request.caller))
            .await;

        match res {
            Ok(v) => Ok(v),
            Err(e) => {
                eprintln!(
                    "TestWasmServiceProxy error invoking {service_id} {}: {e:?}",
                    request.interface
                );
                Err(ProxyError::Internal(e.to_string()))
            }
        }
    }
}

pub(crate) struct TestNativeServiceProxy {
    pub(crate) services: HashMap<&'static str, Arc<dyn NativeService>>,
    /// `host_for_wire`-built instances the foreign-wire targets route to,
    /// so a fan-out call is a real wire round trip on the native stack too.
    pub(crate) wires: HashMap<&'static str, Arc<dyn NativeService>>,
    pub(crate) invocations: AtomicUsize,
}

impl std::fmt::Debug for TestNativeServiceProxy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TestNativeServiceProxy").field("invocations", &self.invocations).finish()
    }
}

#[async_trait::async_trait]
impl ServiceProxy for TestNativeServiceProxy {
    async fn invoke(&self, request: ProxyRequest) -> Result<Value, ProxyError> {
        self.invocations.fetch_add(1, Ordering::SeqCst);
        let target = request.target_service.as_str();

        if let Some(canned) = trust_harness::canned_source_response(target, &request.params).await {
            return Ok(canned);
        }

        if let Some((service_id, anon)) = foreign_wire_route(target) {
            let svc = if service_id == did_for_service("catalog") {
                &self.wires["catalog"]
            } else if service_id == did_for_service("directory2") {
                &self.wires["directory2"]
            } else {
                &self.wires["directory"]
            };
            let caller = if anon { anon_wire_caller() } else { foreign_searcher_caller() };
            let inv = NativeInvocation {
                interface: request.interface,
                method: request.method,
                params: request.params,
                caller,
            };
            return svc
                .dispatch(inv)
                .await
                .map(|r| r.payload)
                .map_err(|e| ProxyError::Internal(e.to_string()));
        }

        // The two synthetic failures the wasm proxy also answers, so both
        // builds can prove the words `shop-unreachable` carries.
        if target.contains("unbound") {
            return Err(ProxyError::ServiceNotFound("unbound".to_string()));
        }
        if target.contains("timeout") {
            return Err(ProxyError::Timeout(Duration::from_secs(30)));
        }

        let svc: Arc<dyn NativeService> = if target == "did:key:hForeign" {
            self.services["directory"].clone()
        } else {
            self.services
                .iter()
                .find(|(name, _)| did_for_service(name) == target)
                .map(|(_, svc)| svc.clone())
                .ok_or_else(|| ProxyError::ServiceNotFound(target.to_string()))?
        };

        let inv = NativeInvocation {
            interface: request.interface,
            method: request.method,
            params: request.params,
            caller: request.caller,
        };

        let res = svc.dispatch(inv).await;
        match res {
            Ok(resp) => Ok(resp.payload),
            Err(e) => Err(ProxyError::Internal(e.to_string())),
        }
    }
}
