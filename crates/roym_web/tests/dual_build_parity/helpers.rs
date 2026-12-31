use std::{
    collections::HashMap,
    fs,
    sync::{Arc, Mutex, Weak, atomic::AtomicUsize},
    time::{SystemTime, UNIX_EPOCH},
};

use serde_json::{Value, json};
use syneroym_app_host::types::http::{CallerAuth, CallerIdentity, HttpRequest, HttpResponse};
use syneroym_app_host_native::{
    HttpSink, NativeAppHost, NativeHostFactory, NativeHttpAdapter, WebSocketSink,
};
use syneroym_app_orchestration::{AppInstanceId, LogicalResolver, StaticInventory};
use syneroym_async_queue::QueueConfig;
use syneroym_conversation::{ConversationConfig, ConversationService};
use syneroym_core::{
    config::{AppSandboxRole, RetryPolicy, SubstrateConfig},
    event_bus::EventBus,
    local_registry::EndpointRegistry,
    record_signer::{NodeRecordSigner, RecordClock, RecordSalts},
    storage::MockStorage,
};
use syneroym_data_blob::{BlobProvider, ObjectStoreBlobProvider};
use syneroym_data_db::{SqliteStorageProvider, StorageProvider, host_store::QueryOptions};
use syneroym_data_keystore::KeyStore;
use syneroym_identity::{
    Identity,
    delegation::{DelegationCertificate, SCOPE_SERVICE_INSTANCE},
    substrate::derive_did_key,
};
use syneroym_mqtt_broker::{MqttBroker, MqttBrokerConfig};
use syneroym_roym_core::services;
use syneroym_roym_web::native::NativeWeb;
use syneroym_rpc::{
    AuthLevel, CallerContext, ConversationDeliveryState, ConversationHost, ConversationMessage,
    ConversationNotifier, JsonRpcRequest, NativeHttpService, NativeInvocation, NativeService,
    ServiceProxy, WebSocketSenders,
};
use syneroym_sandbox_wasm::{AppSandboxEngine, GuestHttpOutcome};
use syneroym_wit_interfaces::control_plane::exports::syneroym::control_plane::orchestrator::{
    ArtifactSource, DeployManifest, ServiceConfig, ServiceType, WasmManifest,
};

#[path = "native_wiring.rs"]
mod native_wiring;

pub(crate) use super::volatile::{strip_quote_expiry, strip_volatile, stripped};
use super::{fixtures::*, trust_fixtures, trust_harness};

pub(crate) fn did_for_service(name: &str) -> String {
    format!("did:key:zRoym{name}")
}

pub(crate) fn owner_identity() -> Identity {
    Identity::from_bytes(&[42; 32])
}

pub(crate) fn owner_did() -> String {
    derive_did_key(&owner_identity().public_key())
}

pub(crate) fn caller() -> CallerContext {
    custom_caller(&owner_did())
}

pub(crate) fn custom_caller(did: &str) -> CallerContext {
    CallerContext::verified(did, AuthLevel::Delegated, Vec::new())
}

/// The second exchange's own owner, presented on its local dispatches:
/// its record-signing certificate must chain to the caller's own subject.
pub(crate) fn dir2_owner_caller() -> CallerContext {
    custom_caller(&trust_fixtures::dir2_owner_did())
}

pub(crate) trait Driver {
    async fn invoke_web(&self, request: &str) -> Result<String, String>;
    async fn status(&self, service_name: &str) -> Result<String, String>;
}

pub(crate) struct WasmDriver {
    pub(crate) engine: Arc<AppSandboxEngine>,
}

impl Driver for WasmDriver {
    async fn invoke_web(&self, request: &str) -> Result<String, String> {
        let req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            method: "invoke".to_string(),
            params: json!([request]),
            id: None,
            idempotency_key: None,
        };
        let web_id = did_for_service("web");
        let result = self
            .engine
            .execute_wasm_json(&web_id, services::WEB.interface, &req, Some(caller()))
            .await
            .map_err(|e| e.to_string())?;
        match result {
            Value::String(s) => Ok(s),
            other => Ok(other.to_string()),
        }
    }

    async fn status(&self, service_name: &str) -> Result<String, String> {
        let svc = services::ALL.iter().find(|s| s.name == service_name).expect("service not found");
        let service_id = did_for_service(service_name);
        let req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            method: "status".to_string(),
            params: json!([]),
            id: None,
            idempotency_key: None,
        };
        let result = self
            .engine
            .execute_wasm_json(&service_id, svc.interface, &req, Some(caller()))
            .await
            .map_err(|e| e.to_string())?;
        match result {
            Value::String(s) => Ok(s),
            other => Ok(other.to_string()),
        }
    }
}

pub(crate) struct NativeDriver {
    pub(crate) web: Arc<NativeWeb<NativeAppHost>>,
    pub(crate) services: HashMap<&'static str, Arc<dyn NativeService>>,
}

impl Driver for NativeDriver {
    async fn invoke_web(&self, request: &str) -> Result<String, String> {
        let inv = NativeInvocation {
            interface: services::WEB.interface.to_string(),
            method: "invoke".to_string(),
            params: json!([request]),
            caller: caller(),
        };
        let response = self.web.dispatch(inv).await.map_err(|e| e.to_string())?;
        match response.payload {
            Value::String(s) => Ok(s),
            other => Ok(other.to_string()),
        }
    }

    async fn status(&self, service_name: &str) -> Result<String, String> {
        let svc_dispatch = self
            .services
            .get(service_name)
            .unwrap_or_else(|| panic!("unknown service {service_name}"));
        let inv = NativeInvocation {
            interface: "api".to_string(),
            method: "status".to_string(),
            params: json!([]),
            caller: caller(),
        };
        let response = svc_dispatch.dispatch(inv).await.map_err(|e| e.to_string())?;
        match response.payload {
            Value::String(s) => Ok(s),
            other => Ok(other.to_string()),
        }
    }
}

pub(crate) trait HttpDriver {
    async fn post(
        &self,
        path_and_query: &str,
        body: Vec<u8>,
        caller: Option<CallerContext>,
    ) -> HttpResponse;
}

pub(crate) struct WasmHttpDriver {
    pub(crate) engine: Arc<AppSandboxEngine>,
}

impl HttpDriver for WasmHttpDriver {
    async fn post(
        &self,
        path_and_query: &str,
        body: Vec<u8>,
        caller: Option<CallerContext>,
    ) -> HttpResponse {
        let req = HttpRequest {
            method: "POST".to_string(),
            path: path_and_query.to_string(),
            query: String::new(),
            route: path_and_query.to_string(),
            path_params: vec![],
            headers: vec![("content-type".into(), "application/json".into())],
            body,
            caller: caller.as_ref().map(|c| CallerIdentity {
                did: c.caller_did.clone(),
                auth: if matches!(c.auth, AuthLevel::Delegated) {
                    CallerAuth::Delegated
                } else if matches!(c.auth, AuthLevel::Ucan) {
                    CallerAuth::Ucan
                } else {
                    CallerAuth::SelfAsserted
                },
                app_instance: c.app_instance.clone(),
            }),
        };
        let web_id = did_for_service("web");
        let outcome = self
            .engine
            .handle_guest_http_request(&web_id, &req, caller)
            .await
            .expect("wasm http execution failed");
        match outcome {
            GuestHttpOutcome::Response(resp) => resp,
            GuestHttpOutcome::Failed(f) => panic!("WASM HTTP failed: {f:?}"),
        }
    }
}

pub(crate) struct NativeHttpDriver {
    pub(crate) adapter: Arc<NativeHttpAdapter>,
}

impl HttpDriver for NativeHttpDriver {
    async fn post(
        &self,
        path_and_query: &str,
        body: Vec<u8>,
        caller: Option<CallerContext>,
    ) -> HttpResponse {
        let req = HttpRequest {
            method: "POST".to_string(),
            path: path_and_query.to_string(),
            query: String::new(),
            route: path_and_query.to_string(),
            path_params: vec![],
            headers: vec![("content-type".into(), "application/json".into())],
            body,
            caller: caller.as_ref().map(|c| CallerIdentity {
                did: c.caller_did.clone(),
                auth: if matches!(c.auth, AuthLevel::Delegated) {
                    CallerAuth::Delegated
                } else if matches!(c.auth, AuthLevel::Ucan) {
                    CallerAuth::Ucan
                } else {
                    CallerAuth::SelfAsserted
                },
                app_instance: c.app_instance.clone(),
            }),
        };
        self.adapter.handle_request(req, caller).await.expect("native http adapter failed")
    }
}

pub(crate) struct Harness {
    pub(crate) owner: Identity,
    pub(crate) owner_did: String,
    pub(crate) wasm: WasmDriver,
    pub(crate) native: NativeDriver,
    pub(crate) wasm_http: WasmHttpDriver,
    pub(crate) native_http: NativeHttpDriver,
    /// The second exchange's local (`host_for`) native instance -- used
    /// only by test setup helpers that must reach a local-only verb
    /// (`exchange.set-settings`) or seed its store directly. The fan-out
    /// path reaches it over the wire through the proxies.
    pub(crate) native_exchange2: Arc<dyn NativeService>,
    pub(crate) native_factories: Vec<Arc<NativeHostFactory>>,
    pub(crate) wasm_proxy: Arc<TestWasmServiceProxy>,
    pub(crate) native_proxy: Arc<TestNativeServiceProxy>,
    /// The one factory whose conversation sink is wired, so a test can
    /// push an inbound message straight at Roym's own inbox on the native
    /// stack the same way `AppSandboxEngine` does on the wasm one.
    pub(crate) _conv_factory: Arc<NativeHostFactory>,
    /// The shared host `ConversationService` per stack -- a test creates a
    /// group here (a kind the inbox refuses) or reads delivery state.
    pub(crate) wasm_conversation: Arc<ConversationService>,
    pub(crate) native_conversation: Arc<ConversationService>,
    #[allow(dead_code)]
    pub(crate) wasm_event_bus: Arc<EventBus>,
    #[allow(dead_code)]
    pub(crate) native_event_bus: Arc<EventBus>,
    /// `host_for_wire`-built native instances: the parity harness is the
    /// only caller of that constructor, and it is what makes the wire
    /// refusal a real two-build comparison rather than a wasm-only one.
    pub(crate) wire_native: Vec<(&'static str, Arc<dyn NativeService>)>,
    /// Storage + keystore per stack, so a test can read a collection no
    /// verb exposes (`refused_messages`).
    pub(crate) wasm_storage: Arc<dyn StorageProvider>,
    pub(crate) native_storage: Arc<dyn StorageProvider>,
    pub(crate) wasm_ks: Arc<KeyStore>,
    pub(crate) native_ks: Arc<KeyStore>,
    pub(crate) _wasm_ws_senders: Arc<WebSocketSenders>,
    pub(crate) _native_ws_senders: Arc<WebSocketSenders>,
    pub(crate) _wasm_dir: tempfile::TempDir,
    pub(crate) _native_dir: tempfile::TempDir,
    pub(crate) inventories: [Arc<StaticInventory>; 2],
}

impl Harness {
    pub(crate) fn caller(&self) -> CallerContext {
        custom_caller(&self.owner_did)
    }

    /// The same as `wire_invoke` but for the ungated `api.status` export.
    pub(crate) async fn wire_status(&self, svc: services::Service) -> (Value, Value) {
        let req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            method: "status".to_string(),
            params: json!([]),
            id: None,
            idempotency_key: None,
        };
        let wasm = self
            .wasm
            .engine
            .execute_wasm_json_from_wire(
                &did_for_service(svc.name),
                svc.interface,
                &req,
                Some(caller()),
            )
            .await
            .expect("wasm wire status");
        let native = self
            .wire_native
            .iter()
            .find(|(n, _)| *n == svc.name)
            .expect("wire instance")
            .1
            .dispatch(NativeInvocation {
                interface: "api".to_string(),
                method: "status".to_string(),
                params: json!([]),
                caller: caller(),
            })
            .await
            .expect("native wire status");
        (unwrap_payload(wasm), unwrap_payload(native.payload))
    }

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

    /// Drives one local verb on the **second** exchange in both builds, to
    /// seed its store through a local-only method such as `set-settings`.
    pub(crate) async fn dir2_local(&self, method: &str, params: Value) -> (Value, Value) {
        let env_str = env(method, params).to_string();
        let req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            method: "invoke".to_string(),
            params: json!([env_str]),
            id: None,
            idempotency_key: None,
        };
        let wasm = self
            .wasm
            .engine
            .execute_wasm_json(
                &did_for_service("exchange2"),
                services::EXCHANGE.interface,
                &req,
                Some(dir2_owner_caller()),
            )
            .await
            .expect("wasm dir2 local invoke");
        let native = self
            .native_exchange2
            .dispatch(NativeInvocation {
                interface: services::EXCHANGE.interface.to_string(),
                method: "invoke".to_string(),
                params: json!([env_str]),
                caller: dir2_owner_caller(),
            })
            .await
            .expect("native dir2 local invoke");
        (unwrap_payload(wasm), unwrap_payload(native.payload))
    }

    /// Pushes one inbound message at Roym's own inbox on the chosen stack,
    /// the same entry point `ConversationService`'s delivery worker uses.
    pub(crate) async fn deliver(&self, wasm: bool, msg: ConversationMessage) {
        let conv_id = did_for_service("conversation");
        let conv = if wasm { &self.wasm_conversation } else { &self.native_conversation };
        conv.deliver_inbound(&conv_id, msg).await.expect("deliver inbound");
    }

    /// Runs the host's background re-ask pass on both stacks, which is what
    /// answers a message that `readmit` returned to the app.
    pub(crate) async fn ask_undecided_now(&self) {
        self.wasm_conversation.ask_undecided_now().await;
        self.native_conversation.ask_undecided_now().await;
    }

    pub(crate) async fn notify_state(
        &self,
        wasm: bool,
        message_id: &str,
        state: ConversationDeliveryState,
    ) {
        let conv_id = did_for_service("conversation");
        let conv = if wasm { &self.wasm_conversation } else { &self.native_conversation };
        conv.update_delivery_state(&conv_id, message_id, state)
            .await
            .expect("update delivery state");
    }

    /// Reads every row of a `conversation`-service collection no verb
    /// exposes (`refused_messages`), on the chosen stack.
    pub(crate) async fn conv_rows(&self, wasm: bool, collection: &str) -> Vec<Value> {
        let (storage, ks) = if wasm {
            (&self.wasm_storage, &self.wasm_ks)
        } else {
            (&self.native_storage, &self.native_ks)
        };
        let db = storage
            .open_service_db(&did_for_service("conversation"), ks)
            .await
            .expect("open conversation db");
        let opts = QueryOptions { filter: None, limit: Some(500), cursor: None };
        let page = match db.query(collection, &opts, None).await {
            Ok(p) => p,
            // A collection the inbox never created yet is "no rows", not a
            // failure.
            Err(_) => return Vec::new(),
        };
        page.value
            .records
            .into_iter()
            .filter_map(|r| serde_json::from_slice::<Value>(&r.payload).ok())
            .collect()
    }
}

/// The roym services return their JSON-RPC response as a JSON string;
/// unwrap that one level so a scenario compares structured values.
pub(crate) fn unwrap_payload(v: Value) -> Value {
    match v {
        Value::String(s) => serde_json::from_str(&s).unwrap_or(Value::String(s)),
        other => other,
    }
}

#[path = "normalize.rs"]
pub(crate) mod normalize;
pub(crate) use normalize::*;

impl Drop for Harness {
    fn drop(&mut self) {
        for f in &self.native_factories {
            f.shutdown();
        }
    }
}

#[path = "test_proxies.rs"]
pub(crate) mod test_proxies;
pub(crate) use test_proxies::*;

#[path = "wire.rs"]
mod wire;

pub(crate) fn wasm_deploy_manifest(bytes: Vec<u8>, iface: &str) -> DeployManifest {
    DeployManifest::unpublished(
        ServiceConfig::default(),
        ServiceType::Wasm(WasmManifest {
            source: ArtifactSource::Binary(bytes),
            hash: None,
            interfaces: vec![iface.to_string()],
        }),
    )
}

pub(crate) fn test_conversation_service(
    storage_provider: Arc<dyn StorageProvider>,
    key_store: Arc<KeyStore>,
    registry: EndpointRegistry,
) -> Arc<ConversationService> {
    ConversationService::new(
        storage_provider,
        key_store,
        registry,
        QueueConfig {
            retry: RetryPolicy {
                max_attempts: 5,
                initial_backoff_ms: 10,
                backoff_multiplier: 2.0,
                max_backoff_ms: 1000,
            },
            visibility_timeout_ms: 5000,
            dlq_max_rows: 100,
            max_pending_rows: 1000,
        },
        ConversationConfig::default(),
    )
    .unwrap()
}

pub(crate) async fn harness() -> Harness {
    // Keep the large builder future off the test's own stack.
    Box::pin(harness_with_unbound(None)).await
}
/// A harness whose signing clock follows real time, so a short-lived record
/// can expire inside a test.
#[allow(dead_code)]
pub(crate) async fn harness_with_system_clock() -> Harness {
    Box::pin(harness_with_unbound_offset(None, None, DEFAULT_INSTRUCTIONS)).await
}

async fn configure_service_registry(
    reg: &EndpointRegistry,
    app_instance: &str,
    owner: &Identity,
    owner_did: &str,
) {
    for svc in services::ALL {
        let service_id = did_for_service(svc.name);
        reg.set_app_context(service_id.clone(), app_instance.to_string(), svc.name.to_string())
            .await
            .unwrap();
        reg.set_owner(service_id.clone(), owner_did.to_string()).await.unwrap();
        let instance = Identity::generate().unwrap();
        let mut cert = DelegationCertificate::issue(
            owner,
            instance.public_key(),
            86_400 * 365,
            SCOPE_SERVICE_INSTANCE.to_string(),
        )
        .unwrap();
        cert.temporary_did = service_id.clone();
        reg.set_instance_cert(service_id, cert).await.unwrap();
    }
    native_wiring::register_second_org(reg).await;
}

pub(crate) async fn harness_with_unbound(skip: Option<&'static str>) -> Harness {
    harness_with_unbound_offset(skip, Some(240), DEFAULT_INSTRUCTIONS).await
}

/// The budget a node gives one call.
const DEFAULT_INSTRUCTIONS: u64 = 10_000_000_000;

/// A harness whose guests have `instructions` for each call.
#[allow(dead_code)]
pub(crate) async fn harness_with_instruction_limit(instructions: u64) -> Harness {
    Box::pin(harness_with_unbound_offset(None, Some(240), instructions)).await
}

#[expect(clippy::too_many_lines, reason = "complex dual-build harness builder")]
async fn harness_with_unbound_offset(
    skip: Option<&'static str>,
    signing_offset_secs: Option<u64>,
    instructions: u64,
) -> Harness {
    let mut wasm_binaries = Vec::new();
    for row in native_wiring::SERVICE_ROWS {
        let bytes = fs::read((row.wasm_path)()).unwrap_or_else(|e| {
            panic!(
                "roym dual_build_parity: WASM artifact for {} not found ({e}) -- run `mise run \
                 build:roym`",
                row.name
            )
        });
        wasm_binaries.push((row.name, row.base, bytes));
    }

    let wasm_dir = tempfile::tempdir().unwrap();
    let native_dir = tempfile::tempdir().unwrap();

    let mut config = SubstrateConfig {
        app_local_data_dir: wasm_dir.path().join("data"),
        app_data_dir: wasm_dir.path().join("user_data"),
        app_cache_dir: wasm_dir.path().join("cache"),
        app_log_dir: wasm_dir.path().join("logs"),
        profile: "full".to_string(),
        ..SubstrateConfig::default()
    };
    config.resolve_paths();

    // The default epoch budget (5s dispatch) is a wall-clock deadline, not a
    // CPU one: a guest that is ready to run but not scheduled still burns the
    // budget. Under a saturated CI host running every scenario in parallel,
    // legitimate profile-service work (cross-service calls plus delegation-
    // certificate crypto) blows past 5s and traps as `wasm trap: interrupt`.
    // Give the sandbox a generous budget so only a real hang fails the test.
    config.roles.app_sandbox = Some(AppSandboxRole {
        dispatch_epoch_timeout_secs: 120,
        lifecycle_hook_epoch_timeout_secs: 120,
        default_max_instructions: Some(instructions),
        ..AppSandboxRole::default()
    });

    // 1. WASM Stack setup
    let wasm_ks = Arc::new(KeyStore::new());
    wasm_ks.inject_kek([0x42; 32]).expect("inject kek");

    let wasm_storage: Arc<dyn StorageProvider> =
        Arc::new(SqliteStorageProvider::new(wasm_dir.path().join("db"), true).unwrap());
    let wasm_blobs: Arc<dyn BlobProvider> =
        Arc::new(ObjectStoreBlobProvider::in_memory(u64::MAX, None));
    let wasm_mqtt = Arc::new(MqttBroker::new(MqttBrokerConfig::default()).unwrap());
    let wasm_reg = EndpointRegistry::new_mock(Arc::new(MockStorage::new()));

    let app_instance = AppInstanceId::new("roym");
    let wasm_inventory = Arc::new(StaticInventory::new());
    native_wiring::populate_inventory(&wasm_inventory, &app_instance, skip);

    let owner = owner_identity();
    let owner_did = owner_did();
    let node_identity = Arc::new(Identity::generate().unwrap());
    let wasm_resolver = Arc::new(LogicalResolver::new(wasm_inventory.clone()));
    configure_service_registry(&wasm_reg, app_instance.as_str(), &owner, &owner_did).await;

    let wasm_conversation =
        test_conversation_service(wasm_storage.clone(), wasm_ks.clone(), wasm_reg.clone());

    let wasm_engine = Arc::new(
        AppSandboxEngine::init(
            &config,
            vec![],
            wasm_ks.clone(),
            wasm_storage.clone(),
            wasm_blobs,
            wasm_mqtt,
            wasm_reg.clone(),
            wasm_resolver,
        )
        .await
        .unwrap(),
    );
    wasm_engine.self_weak.set(Arc::downgrade(&wasm_engine)).expect("self_weak set once");
    let wasm_event_bus = EventBus::new(wasm_reg.clone());
    let _ = wasm_engine.set_event_bus(wasm_event_bus.clone());
    wasm_conversation.set_event_bus(wasm_event_bus.clone());
    let wasm_ws_senders = WebSocketSenders::new();
    wasm_engine.websocket_senders.set(wasm_ws_senders.clone()).expect("set ws senders");
    wasm_engine
        .conversation
        .set(Arc::downgrade(&wasm_conversation) as Weak<dyn ConversationHost>)
        .expect("conversation set once");
    // The wasm delivery path: `ConversationService` wakes the engine, which
    // invokes the deployed conversation component's `guest-api` export. The
    // native side registers its own notifier in `NativeHostFactory::new`.
    wasm_conversation.set_notifier(Arc::downgrade(&wasm_engine) as Weak<dyn ConversationNotifier>);

    let wasm_proxy = Arc::new(TestWasmServiceProxy {
        engine: wasm_engine.clone(),
        invocations: AtomicUsize::new(0),
        targets: Mutex::new(HashMap::new()),
    });
    wasm_engine
        .service_proxy
        .set(Arc::downgrade(&wasm_proxy) as Weak<dyn ServiceProxy>)
        .expect("set service proxy");

    for (name, base, bytes) in wasm_binaries {
        let iface = services::by_name(base).map(|s| s.interface).unwrap();
        let service_id = did_for_service(name);
        let manifest = wasm_deploy_manifest(bytes, iface);
        wasm_engine.deploy_wasm(&service_id, &manifest).await.expect("deploy wasm service");
    }

    // Pinned so the two stacks stamp every envelope with the same second
    // and compare byte for byte. The value has to clear two windows at
    // once: a delegated record must be dated at or after its certificate's
    // own `issued_at` (the certificate is minted a few seconds into each
    // scenario, after this harness is built), and on import an offering is
    // re-verified against the verifier's wall clock, which rejects a record
    // more than `max_clock_skew_secs` (300s) in the future. A step ahead of
    // "now" satisfies both.
    //
    // Read here rather than at the top of the harness: everything above
    // this line -- above all the wasm compile per deployed component --
    // would otherwise spend the same budget, and under a loaded run (every
    // scenario in this file builds its own harness, several at a time) that
    // setup alone can outlast it. Then the certificate minted later, at
    // real wall-clock time, is dated *after* the pinned signing clock and
    // every signature in the scenario fails with "Delegation certificate
    // issued_at is in the future". Below this line only the cheap native
    // half of the harness is left, so the budget covers the scenario body.
    let wall_now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    let fixed_clock = match signing_offset_secs {
        Some(offset) => RecordClock::Fixed(wall_now + offset),
        None => RecordClock::System,
    };
    let salts = RecordSalts::Seeded(42);

    let wasm_record_signer =
        NodeRecordSigner::with_clock(node_identity.clone(), wasm_reg, fixed_clock, salts);
    wasm_engine.record_signer.set(wasm_record_signer).expect("set wasm record_signer");

    // 2. Native Stack setup
    let native_ks = Arc::new(KeyStore::new());
    native_ks.inject_kek([0x42; 32]).expect("inject kek");

    let native_storage: Arc<dyn StorageProvider> =
        Arc::new(SqliteStorageProvider::new(native_dir.path().join("db"), true).unwrap());
    let native_blobs: Arc<dyn BlobProvider> =
        Arc::new(ObjectStoreBlobProvider::in_memory(u64::MAX, None));
    let native_mqtt = Arc::new(MqttBroker::new(MqttBrokerConfig::default()).unwrap());
    let native_reg = EndpointRegistry::new_mock(Arc::new(MockStorage::new()));
    let native_ws_senders = WebSocketSenders::new();

    let native_inventory = Arc::new(StaticInventory::new());
    native_wiring::populate_inventory(&native_inventory, &app_instance, skip);
    let native_resolver = Arc::new(LogicalResolver::new(native_inventory.clone()));
    configure_service_registry(&native_reg, app_instance.as_str(), &owner, &owner_did).await;

    let native_conversation =
        test_conversation_service(native_storage.clone(), native_ks.clone(), native_reg.clone());

    let native_event_bus = EventBus::new(native_reg.clone());
    native_conversation.set_event_bus(native_event_bus.clone());

    let native_record_signer =
        NodeRecordSigner::with_clock(node_identity, native_reg.clone(), fixed_clock, salts);

    let make_factory = |name: &str| {
        NativeHostFactory::new(
            did_for_service(name),
            native_ks.clone(),
            native_storage.clone(),
            native_blobs.clone(),
            native_mqtt.clone(),
            native_reg.clone(),
            native_resolver.clone(),
            native_conversation.clone(),
            native_ws_senders.clone(),
            name == "conversation",
        )
        .with_event_bus(native_event_bus.clone())
    };

    let mut factory_map: HashMap<&'static str, Arc<NativeHostFactory>> = HashMap::new();
    let mut native_factories = Vec::new();
    for row in native_wiring::SERVICE_ROWS {
        let f = make_factory(row.name);
        factory_map.insert(row.name, f.clone());
        native_factories.push(f);
    }

    let native_wiring::NativeServices {
        web: native_web,
        services: native_services,
        wires: native_wires,
    } = native_wiring::build(&factory_map);

    let f_conversation = factory_map["conversation"].clone();
    let f_web = factory_map["web"].clone();

    let wire_native: Vec<(&'static str, Arc<dyn NativeService>)> =
        native_wires.iter().map(|(name, svc)| (*name, svc.clone())).collect();

    let native_proxy = Arc::new(TestNativeServiceProxy {
        services: native_services.clone(),
        wires: native_wires,
        invocations: AtomicUsize::new(0),
        targets: Mutex::new(HashMap::new()),
    });
    let native_exchange2 = native_services["exchange2"].clone();

    for f in &native_factories {
        f.set_service_proxy(Arc::downgrade(&native_proxy) as Weak<dyn ServiceProxy>);
        f.set_record_signer(native_record_signer.clone());
    }

    let web_http: Arc<dyn HttpSink> = native_web.clone();
    let web_ws: Arc<dyn WebSocketSink> = native_web.clone();

    f_web.set_http_sink(Arc::downgrade(&web_http));
    f_web.set_websocket_sink(Arc::downgrade(&web_ws));
    let native_http_adapter = Arc::new(NativeHttpAdapter::new(
        f_web.clone(),
        Arc::downgrade(&web_http),
        Arc::downgrade(&web_ws),
    ));

    Harness {
        owner,
        owner_did,
        wasm: WasmDriver { engine: wasm_engine.clone() },
        native: NativeDriver { web: native_web.clone(), services: native_services },
        wasm_http: WasmHttpDriver { engine: wasm_engine.clone() },
        native_http: NativeHttpDriver { adapter: native_http_adapter },
        native_exchange2: native_exchange2.clone(),
        native_factories,
        wasm_proxy,
        native_proxy,
        _conv_factory: f_conversation.clone(),
        wasm_conversation: wasm_conversation.clone(),
        native_conversation: native_conversation.clone(),
        wasm_event_bus,
        native_event_bus,
        wire_native,
        wasm_storage: wasm_storage.clone(),
        native_storage: native_storage.clone(),
        wasm_ks: wasm_ks.clone(),
        native_ks: native_ks.clone(),
        _wasm_ws_senders: wasm_ws_senders,
        _native_ws_senders: native_ws_senders,
        _wasm_dir: wasm_dir,
        _native_dir: native_dir,
        inventories: [wasm_inventory, native_inventory],
    }
}
