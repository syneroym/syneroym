use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use serde_json::Value;
use syneroym_rpc::{
    AuthLevel, CallOrigin, CallerContext, DEFAULT_PROXY_CALL_TIMEOUT, JsonRpcRequest,
    NativeInvocation, NativeService, ProxyError, ProxyRequest, ServiceProxy, SessionContext,
};
use syneroym_sandbox_wasm::AppSandboxEngine;
use tokio::time;

use super::{custom_caller, did_for_service, trust_harness};
use crate::fixtures_status;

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

pub(crate) enum ForeignCaller {
    Searcher,
    Anonymous,
    Verified(String),
}

fn foreign_wire_caller(caller: &ForeignCaller) -> CallerContext {
    match caller {
        ForeignCaller::Searcher => foreign_searcher_caller(),
        ForeignCaller::Anonymous => anon_wire_caller(),
        ForeignCaller::Verified(did) => custom_caller(did),
    }
}

/// Maps a fan-out source DID onto the instance it stands for and the caller
/// it presents. `hForeignWire` / `hForeignAnon` reach this node's own
/// exchange over a genuine wire round trip; `hForeignWire2` reaches the
/// second, independently-stored exchange; `hForeignShop` and
/// `hForeignShopAnon` reach this node's own `catalog`, as a buyer's node
/// reaches a shop; `hForeignAuthority` reaches the primary `membership`
/// service as the second exchange. `hForeign` is intentionally absent: it
/// keeps its existing local routing so the earlier client-half scenarios
/// that use it are unchanged.
pub(crate) fn foreign_wire_route(target: &str) -> Option<(String, ForeignCaller)> {
    match target {
        "did:key:hForeignWire" => Some((did_for_service("exchange"), ForeignCaller::Searcher)),
        "did:key:hForeignAnon" => Some((did_for_service("exchange"), ForeignCaller::Anonymous)),
        "did:key:hForeignWire2" => Some((did_for_service("exchange2"), ForeignCaller::Searcher)),
        "did:key:hForeignWire2Anon" => {
            Some((did_for_service("exchange2"), ForeignCaller::Anonymous))
        }
        "did:key:hForeignShop" => Some((did_for_service("catalog"), ForeignCaller::Searcher)),
        "did:key:hForeignShopAnon" => Some((did_for_service("catalog"), ForeignCaller::Anonymous)),
        "did:key:hForeignAuthority" => Some((
            did_for_service("membership"),
            ForeignCaller::Verified(did_for_service("exchange2")),
        )),
        _ => None,
    }
}

/// A call from one of the two exchanges to the other. It arrives at the other
/// node over the wire, with the caller's own identity, as it would between
/// two nodes.
fn friend_exchange_route(request: &ProxyRequest) -> Option<(String, ForeignCaller)> {
    let CallOrigin::Guest { service_id } = &request.origin else {
        return None;
    };
    let pair = [did_for_service("exchange"), did_for_service("exchange2")];
    let target = &request.target_service;
    let between_exchanges =
        service_id != target && pair.contains(service_id) && pair.contains(target);
    between_exchanges.then(|| (target.clone(), ForeignCaller::Verified(service_id.clone())))
}

/// The canned answer for a target that is no service of this harness, given up
/// at the caller's own time limit, as the router gives a call up. These proxies
/// stand in for the router, and the host does not limit the time of one call.
async fn canned_within_the_limit(request: &ProxyRequest) -> Option<Result<Value, ProxyError>> {
    let limit = request.timeout.unwrap_or(DEFAULT_PROXY_CALL_TIMEOUT);
    let answer = trust_harness::canned_source_response(&request.target_service, &request.params);
    match time::timeout(limit, answer).await {
        Ok(answer) => answer.map(Ok),
        Err(_) => Some(Err(ProxyError::Timeout(limit))),
    }
}

#[derive(Debug)]
pub(crate) struct TestWasmServiceProxy {
    pub(crate) engine: Arc<AppSandboxEngine>,
    pub(crate) invocations: AtomicUsize,
    pub(crate) targets: Mutex<HashMap<String, usize>>,
}

impl TestWasmServiceProxy {
    pub(crate) fn target_invocations(&self, target: &str) -> usize {
        self.targets.lock().unwrap().get(target).copied().unwrap_or(0)
    }
}

#[async_trait::async_trait]
impl ServiceProxy for TestWasmServiceProxy {
    async fn invoke(&self, request: ProxyRequest) -> Result<Value, ProxyError> {
        self.invocations.fetch_add(1, Ordering::SeqCst);
        let target = request.target_service.as_str();
        *self.targets.lock().unwrap().entry(target.to_string()).or_insert(0) += 1;

        if let Some(answer) = canned_within_the_limit(&request).await {
            return answer;
        }
        if let Some(canned) = fixtures_status::canned_authority_response(target, &request.params) {
            return Ok(canned);
        }

        let route = foreign_wire_route(target).or_else(|| friend_exchange_route(&request));
        if let Some((service_id, caller_kind)) = route {
            let caller = foreign_wire_caller(&caller_kind);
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
            did_for_service("exchange")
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
    pub(crate) targets: Mutex<HashMap<String, usize>>,
}

impl TestNativeServiceProxy {
    pub(crate) fn target_invocations(&self, target: &str) -> usize {
        self.targets.lock().unwrap().get(target).copied().unwrap_or(0)
    }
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
        *self.targets.lock().unwrap().entry(target.to_string()).or_insert(0) += 1;

        if let Some(answer) = canned_within_the_limit(&request).await {
            return answer;
        }
        if let Some(canned) = fixtures_status::canned_authority_response(target, &request.params) {
            return Ok(canned);
        }

        let route = foreign_wire_route(target).or_else(|| friend_exchange_route(&request));
        if let Some((service_id, caller_kind)) = route {
            let svc = self
                .wires
                .iter()
                .find(|(name, _)| did_for_service(name) == service_id)
                .map(|(_, svc)| svc.clone())
                .ok_or_else(|| ProxyError::ServiceNotFound(service_id.clone()))?;
            let caller = foreign_wire_caller(&caller_kind);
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
            self.services["exchange"].clone()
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
