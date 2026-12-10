//! Router setup, dependency construction, and composition root.

use std::sync::{Arc, Weak};

use dashmap::DashMap;
use syneroym_app_orchestration::{
    AppInstanceId, AppRegistry, LogicalResolver, LogicalServiceName, StaticInventory,
    TopologyEntry, TopologyKey,
};
use syneroym_control_plane::ControlPlaneService;
use syneroym_conversation::{
    ConversationConfig, ConversationService, store::ConversationConfig as StoreConversationConfig,
};
use syneroym_core::{
    asset_manifest::AssetRegistry,
    config::{BlobBackend, RetryPolicy, SubstrateConfig},
    dht_registry::{RegistryClient, RevocationReader},
    endpoint_publisher::EndpointPublisher,
    event_bus::EventBus,
    host_identity::HostIdentity,
    http_routes::HttpRouteRegistry,
    local_registry::{EndpointRegistry, SubstrateEndpoint},
    protocol_utils::{AUTH_SERVICE_ALIAS, SessionRevocationCheck},
    record_signer::NodeRecordSigner,
};
use syneroym_data_blob::{BlobProvider, ObjectStoreBlobProvider};
use syneroym_data_db::{SqliteStorageProvider, registry_store, traits::StorageProvider};
use syneroym_data_keystore::KeyStore;
use syneroym_identity::Identity;
use syneroym_mqtt_broker::{MqttBroker, MqttBrokerConfig};
use syneroym_passport::LeaseStore;
use syneroym_router::{ConnectionRouter, RouteHandlerDeps};
use syneroym_rpc::{
    ConversationHost, ConversationNotifier, NativeDispatchRegistry, NativeHttpRegistry,
    NativeHttpService, ServiceProxy, WebSocketSenders,
};
use syneroym_sandbox_podman::ContainerEngine;
use syneroym_sandbox_wasm::{AppSandboxEngine, CallAll};
use tracing::{debug, warn};

#[cfg(feature = "auth")]
use super::auth::init_auth_service;
#[cfg(feature = "dual_build_fixture")]
use super::dual_build_fixture::init_dual_build_fixture;
#[cfg(feature = "roym")]
use super::roym::init_roym;
use super::{
    handles::SharedNodeHandles,
    home_relay::{self, HomeRelaySource},
    mailbox::{MailboxParts, init_mailbox},
    publish,
    supervisor::{SUPERVISOR_DISPATCH_ID, SupervisorHandle, init_supervisor},
};
use crate::identity;

/// What `setup_connection_router` builds for the rest of the runtime.
pub(super) struct RouterSetup {
    pub(super) router: ConnectionRouter,
    pub(super) endpoint_registry: EndpointRegistry,
    pub(super) supervisor: Option<Arc<SupervisorHandle>>,
    pub(super) conversation: Arc<ConversationService>,
    pub(super) auth_did: Option<String>,
    pub(super) mailbox: Option<MailboxParts>,
    pub(super) event_bus: Arc<EventBus>,
}

/// The host identity, loaded before any component starts.
pub(super) struct HostKeys {
    pub(super) host: HostIdentity,
    pub(super) secret_key: [u8; 32],
}

/// Load (or make) the node key and read the controller agreement. File
/// work only, so it runs before the components that need the host DID.
pub(super) fn load_host_identity(config: &SubstrateConfig) -> anyhow::Result<HostKeys> {
    let state = identity::setup_substrate_identity(&config.identity, &config.app_data_dir)?;
    let secret_key = identity::get_secret(&config.identity, &config.app_data_dir)?;
    Ok(HostKeys { host: HostIdentity::new(&state), secret_key })
}

/// Sets up the connection router and its tightly coupled dependencies,
/// including the substrate identity, data store, endpoint registry, and the
/// native service.
pub(super) async fn setup_connection_router(
    config: &SubstrateConfig,
    keys: HostKeys,
    relay_leases: Option<LeaseStore>,
) -> anyhow::Result<RouterSetup> {
    // A verified `ControllerAgreement` (mutually signed by the substrate and
    // its controller, see `identity::setup_substrate_identity`) is the
    // authoritative substrate owner and takes precedence over the plain
    // `[iam].admin_ucan_root` config string -- a controller cannot claim
    // ownership unilaterally, only a two-way-signed agreement counts. The
    // config value remains a fallback for deployments with no agreement
    // configured at all.
    let mut effective_config = config.clone();
    if let Some(controller) = &keys.host.verified_controller {
        effective_config.iam.admin_ucan_root = Some(controller.clone());
    }
    let config = &effective_config;

    // No verified ControllerAgreement controller and no
    // [iam].admin_ucan_root means the substrate is unowned and fails
    // closed -- no caller holds any node-wide capability at all
    // (`build_caller`, `crates/router/src/route_handler/io.rs`). Logged
    // loudly because the operator-facing fix is a local, offline step.
    if config.iam.admin_ucan_root.is_none() {
        warn!(
            "substrate has no verified ControllerAgreement controller and no \
             [iam].admin_ucan_root: running UNOWNED and FAIL-CLOSED -- no caller can deploy, \
             undeploy, status-check, or reach the security interface (KEK/secrets) on this node. \
             Establish ownership on this host with: roymctl substrate claim --controller <name>  \
             (then restart)"
        );
    }

    setup_router(config, &keys.host, keys.secret_key, relay_leases).await
}

/// The node's own `orchestrator` and `security` interfaces.
async fn register_node_interfaces(
    endpoint_registry: &EndpointRegistry,
    service_id: &str,
) -> anyhow::Result<()> {
    debug!("Registering native SubstrateService at {}", service_id);
    for interface in ["orchestrator", "security"] {
        let endpoint = SubstrateEndpoint::NativeHostChannel { service_id: service_id.to_string() };
        endpoint_registry.register(service_id.to_string(), interface.to_string(), endpoint).await?;
    }
    Ok(())
}

async fn setup_router(
    config: &SubstrateConfig,
    host: &HostIdentity,
    secret_key: [u8; 32],
    relay_leases: Option<LeaseStore>,
) -> anyhow::Result<RouterSetup> {
    let service_id = host.node_did.as_str();
    let relay_source = HomeRelaySource::from_config(config)?;
    let data_store = registry_store::init_store(config).await?;
    let endpoint_registry = EndpointRegistry::new(data_store).await?;

    register_node_interfaces(&endpoint_registry, service_id).await?;

    let (route_handler_deps, shared) =
        build_route_handler_deps(config, service_id, &endpoint_registry, secret_key).await?;
    let control_plane = route_handler_deps.control_plane.clone();
    if let (Some(control_plane), Some(leases)) = (&control_plane, relay_leases) {
        control_plane.set_relay_passports(leases);
    }

    let supervisor = register_supervisor(config, service_id, &endpoint_registry, &shared).await?;
    let mailbox = init_mailbox(
        config,
        host,
        Arc::new(Identity::from_bytes(&secret_key)),
        &shared,
        &endpoint_registry,
    )
    .await?;
    #[cfg(feature = "mailbox")]
    if let (Some(control_plane), Some(parts)) = (&control_plane, &mailbox) {
        control_plane.set_mailbox_passports(parts.leases.clone());
    }

    #[cfg(feature = "dual_build_fixture")]
    let fixture_factory = init_dual_build_fixture(&shared, &endpoint_registry, service_id).await?;
    // Only wire the Roym SynApp's native build when this node actually
    // runs the role. The `roym` feature can be compiled in (CI builds the
    // whole workspace with `--all-features`) without every substrate boot
    // wanting seven extra `NativeService`s registered against no deploy
    // record.
    #[cfg(feature = "roym")]
    let roym_factories = if config.roles.roym.is_some() {
        init_roym(&shared, &endpoint_registry, service_id, config).await?
    } else {
        Vec::new()
    };

    let router = ConnectionRouter::init(
        endpoint_registry.clone(),
        config.clone(),
        secret_key,
        service_id.to_string(),
        route_handler_deps,
    )
    .await?;

    if let Some(handle) = router.home_relay() {
        let passport = home_relay::connect_home_relay(handle, relay_source, service_id, secret_key);
        if let (Some(control_plane), Some(passport)) = (&control_plane, passport) {
            control_plane.set_home_relay(passport);
        }
    }

    // `ProxyRouter` (the sole `ServiceProxy`) exists only now -- wired the
    // same post-construction way `AppSandboxEngine.service_proxy`/
    // `ControlPlaneService.service_proxy` already are.
    if let Some(proxy) = router.proxy() {
        ConversationService::set_service_proxy(
            shared.conversation(),
            Arc::downgrade(&proxy) as Weak<dyn ServiceProxy>,
        );
        #[cfg(feature = "dual_build_fixture")]
        if let Some(factory) = fixture_factory {
            factory.set_service_proxy(Arc::downgrade(&proxy) as Weak<dyn ServiceProxy>);
        }
        #[cfg(feature = "roym")]
        for factory in &roym_factories {
            factory.set_service_proxy(Arc::downgrade(&proxy) as Weak<dyn ServiceProxy>);
        }
    }

    // Built here rather than in `build_route_handler_deps` because it needs
    // the finished `EndpointRegistry`, and handed to the control plane so a
    // deploy can publish immediately instead of waiting for the heartbeat.
    let publisher = build_registry_publisher(config, &shared);

    if let Some(publisher) = &publisher {
        // A registry is configured, so a deploy must be able to publish. A
        // type-erased control plane cannot, and silently skipping the wiring
        // would leave deploy-time publishing off with nothing to notice it.
        let control_plane = control_plane.ok_or_else(|| {
            anyhow::anyhow!(
                "a community registry is configured but no concrete ControlPlaneService was \
                 built, so a deploy could not publish its endpoint record"
            )
        })?;
        control_plane.set_endpoint_publisher(publisher.clone());

        publish::start_self_record(
            config,
            service_id,
            secret_key,
            &router,
            &control_plane,
            publisher.clone(),
        );
    }

    let auth_did = shared
        .native_http()
        .get(AUTH_SERVICE_ALIAS)
        .and_then(|svc| NativeHttpService::service_id(&**svc.value()).map(ToString::to_string));

    Ok(RouterSetup {
        router,
        endpoint_registry,
        supervisor,
        conversation: shared.conversation().clone(),
        auth_did,
        mailbox,
        event_bus: shared.event_bus().clone(),
    })
}

/// Builds the one registry client this node uses for publishing and for a
/// guest's anchor reads, and returns the publisher over it.
///
/// A second client with the DHT on would open a second pkarr socket for the
/// same node, so the reader shares this one.
fn build_registry_publisher(
    config: &SubstrateConfig,
    shared: &SharedNodeHandles,
) -> Option<Arc<EndpointPublisher>> {
    if config.substrate.registry_url.is_none() && !config.substrate.enable_bep0044_dht {
        return None;
    }
    let client = Arc::new(RegistryClient::new(
        config.substrate.enable_bep0044_dht,
        config.substrate.registry_url.clone(),
    ));
    shared.record_signer().set_revocation_reader(Arc::new(RevocationReader::new(client.clone())));
    Some(Arc::new(EndpointPublisher::new(client, config.hosted_apps_dir())))
}

/// Registers the supervisor role's two reserved endpoints (`supervisor`,
/// and the `messaging` endpoint its own alert publication needs) and starts
/// it, or does nothing when the role isn't configured. Extracted from
/// `setup_router` so that function reads as sequential composition rather
/// than one large conditional block.
async fn register_supervisor(
    config: &SubstrateConfig,
    service_id: &str,
    endpoint_registry: &EndpointRegistry,
    shared: &SharedNodeHandles,
) -> anyhow::Result<Option<Arc<SupervisorHandle>>> {
    if config.roles.supervisor.is_none() {
        return Ok(None);
    }

    let supervisor_endpoint =
        SubstrateEndpoint::NativeHostChannel { service_id: SUPERVISOR_DISPATCH_ID.to_string() };
    endpoint_registry
        .register(service_id.to_string(), "supervisor".to_string(), supervisor_endpoint)
        .await?;
    // Gives the supervisor's own alert publication a `messaging`
    // endpoint to publish under -- a supervisor role is not a deployed
    // service, so without this registration nothing resolves
    // `SUPERVISOR_DISPATCH_ID` for the
    // `messaging` interface at all. **Deliberately** registered under
    // the same reserved id every other supervisor verb uses: the
    // router's own subscribe path (`dispatch.rs::handle_messaging_
    // subscribe`) namespaces this one service id with the
    // publish-side (unconditional-prefix) rule instead of the
    // ordinary subscribe-side rule every deployed service's
    // `messaging` endpoint gets -- see that function's own comment
    // for why. Do not "correct" that divergence back to the ordinary
    // rule: it is what keeps a caller's subscribe confined to
    // `svc/supervisor/...` on a node that hosts no deployed services
    // of its own to share the reach with.
    let messaging_endpoint =
        SubstrateEndpoint::NativeHostChannel { service_id: SUPERVISOR_DISPATCH_ID.to_string() };
    endpoint_registry
        .register(service_id.to_string(), "messaging".to_string(), messaging_endpoint)
        .await?;
    Ok(Some(init_supervisor(config, service_id, shared).await?))
}

/// Rebuilds the in-memory `StaticInventory` from every dependency binding
/// `EndpointRegistry` has persisted (ADR-0021 §5) -- a restarted
/// substrate must answer a guest's first call, and nothing re-pushes on
/// restart. A row that fails to parse is warned and skipped, exactly like
/// the unparseable-`TopologyEntry`-JSON case beside it: every one of the
/// three stored strings is caller-supplied at some point in its history,
/// so `LogicalServiceName::new` would *panic* substrate startup on a row
/// containing a `/`, which is a strictly worse outcome than skipping that
/// one row.
pub(super) async fn replay_persisted_bindings(
    registry: &EndpointRegistry,
) -> anyhow::Result<Arc<StaticInventory>> {
    let app_registry = Arc::new(StaticInventory::new());
    for (_service_id, instance, dep_name, entry_json) in registry.all_bindings().await? {
        let parsed = (|| -> anyhow::Result<_> {
            Ok((
                AppInstanceId::try_new(&instance)?,
                LogicalServiceName::try_new(&dep_name)?,
                serde_json::from_str::<TopologyEntry>(&entry_json)?,
            ))
        })();
        match parsed {
            Ok((instance_id, service_name, entry)) => {
                app_registry.register(TopologyKey::local(instance_id, service_name), entry);
            }
            Err(e) => {
                warn!(%instance, %dep_name, error = %e, "skipping an unreadable persisted binding");
            }
        }
    }
    Ok(app_registry)
}

struct BaseCapabilities {
    node_identity: Arc<Identity>,
    key_store: Arc<KeyStore>,
    storage_provider: Arc<dyn StorageProvider>,
    blob_provider: Arc<dyn BlobProvider>,
    messaging_broker: Arc<MqttBroker>,
    logical_resolver: Arc<LogicalResolver>,
}

/// Constructs every capability the connection router holds and dispatches
/// through but does not itself build: storage, blob, and messaging
/// backends, the WASM and container sandboxes, and the control-plane
/// native service. This is the substrate's composition root -- `router`
/// only needs the finished handles, not the knowledge of how to build them.
async fn init_base_capabilities(
    config: &SubstrateConfig,
    secret_key: [u8; 32],
    registry: &EndpointRegistry,
) -> anyhow::Result<BaseCapabilities> {
    // Shared with `ControlPlaneService`'s native `data-layer` dispatch
    // (`SynSvcNativeService`), which signs relationship-proof
    // records as this node's own asserter identity -- the same key material
    // `ConnectionRouter::init` (below, in the caller) separately constructs
    // its own `Identity` from for `ProxyRouter`'s `node_identity`.
    let node_identity = Arc::new(Identity::from_bytes(&secret_key));
    let key_store = Arc::new(KeyStore::new());
    let storage_provider: Arc<dyn StorageProvider> =
        Arc::new(SqliteStorageProvider::new(&config.storage.db_dir, config.storage.encryption)?);
    let blob_provider = build_blob_provider(config)?;
    let messaging_broker = Arc::new(MqttBroker::new(MqttBrokerConfig {
        channel_capacity: config.mqtt.channel_capacity as usize,
    })?);
    // ADR-0021 §2: replay persisted bindings before anything can
    // resolve one -- a restarted substrate must answer a guest's first
    // call, and nothing re-pushes on restart (ADR-0021 §5 -- push failure
    // is sticky, and so is push absence).
    let app_registry = replay_persisted_bindings(registry).await?;
    let logical_resolver = Arc::new(LogicalResolver::new(app_registry));
    Ok(BaseCapabilities {
        node_identity,
        key_store,
        storage_provider,
        blob_provider,
        messaging_broker,
        logical_resolver,
    })
}

fn wire_conversation_and_engine(
    conversation: &Arc<ConversationService>,
    app_sandbox_engine: &Arc<AppSandboxEngine>,
) -> anyhow::Result<()> {
    // Both directions, `Weak` on both sides: the engine reaches
    // `conversation` for the guest-facing WIT surface, `conversation`
    // reaches the engine to notify a wasm-hosted service of an inbound
    // message/state change.
    app_sandbox_engine
        .conversation
        .set(Arc::downgrade(conversation) as Weak<dyn ConversationHost>)
        .map_err(|_| anyhow::anyhow!("AppSandboxEngine::conversation set more than once"))?;
    conversation.set_notifier(Arc::downgrade(app_sandbox_engine) as Weak<dyn ConversationNotifier>);
    Ok(())
}

async fn build_route_handler_deps(
    config: &SubstrateConfig,
    service_id: &str,
    registry: &EndpointRegistry,
    secret_key: [u8; 32],
) -> anyhow::Result<(RouteHandlerDeps, SharedNodeHandles)> {
    let base = init_base_capabilities(config, secret_key, registry).await?;

    let (app_sandbox_engine, podman_sandbox_engine, websocket_senders, call_all) =
        build_sandbox_engines(
            config,
            registry,
            &base.key_store,
            &base.storage_provider,
            &base.blob_provider,
            &base.messaging_broker,
            &base.logical_resolver,
        )
        .await?;

    // Shared with `ControlPlaneService`, which registers/deregisters
    // per-deployment native services (data-layer/vault/app-config/
    // blob-store) and HTTP routes into these same tables on deploy/undeploy
    // -- `RouteHandler`'s own dispatch path reads through the identical
    // handles.
    let native_dispatch: NativeDispatchRegistry = Arc::new(DashMap::new());
    let native_http: NativeHttpRegistry = Arc::new(DashMap::new());
    let http_routes: HttpRouteRegistry = Arc::new(DashMap::new());
    let assets: AssetRegistry = Arc::new(DashMap::new());

    // Cloning the `Arc`, not `node_identity` itself -- `Identity`
    // deliberately does not implement `Clone`, but a second handle to the
    // same key material is exactly what's needed here. The supervisor role
    // (when configured) uses this as the identity it presents when it
    // connects, as a client, to the substrates it manages (ADR-0021 §8).
    let supervisor_client_identity = base.node_identity.clone();

    let conversation =
        build_conversation_service(config, &base.storage_provider, &base.key_store, registry)?;
    wire_conversation_and_engine(&conversation, &app_sandbox_engine)?;

    let record_signer = NodeRecordSigner::new(base.node_identity.clone(), registry.clone());
    let _ = app_sandbox_engine.record_signer.set(record_signer.clone());

    let control_plane_service = ControlPlaneService::init(
        service_id.to_string(),
        service_id.to_string(),
        app_sandbox_engine.clone(),
        podman_sandbox_engine,
        registry.clone(),
        config.hosted_apps_dir(),
        base.key_store.clone(),
        base.storage_provider.clone(),
        base.blob_provider.clone(),
        base.messaging_broker.clone(),
        native_dispatch.clone(),
        http_routes.clone(),
        assets.clone(),
        base.node_identity,
        base.logical_resolver.clone(),
    )
    .await?;
    let control_plane_service = Arc::new(control_plane_service);
    control_plane_service.set_record_signer(record_signer.clone());
    // Unlike `service_proxy`/`row_authorizer` (which need `ProxyRouter`,
    // built later in `ConnectionRouter::init`), `ConversationService`
    // already exists at this point, so it is wired in here rather than
    // deferred to `setup_router`.
    control_plane_service
        .conversation
        .set(Arc::downgrade(&conversation) as Weak<dyn ConversationHost>)
        .map_err(|_| anyhow::anyhow!("ControlPlaneService::conversation set more than once"))?;

    let event_bus = EventBus::new(registry.clone());
    let _ = app_sandbox_engine.set_event_bus(event_bus.clone());
    conversation.set_event_bus(event_bus.clone());

    let shared = SharedNodeHandles::new(
        base.key_store.clone(),
        base.storage_provider.clone(),
        native_dispatch.clone(),
        supervisor_client_identity,
        base.messaging_broker.clone(),
        base.blob_provider,
        base.logical_resolver.clone(),
        conversation.clone(),
        http_routes.clone(),
        native_http.clone(),
        websocket_senders.clone(),
        assets.clone(),
        record_signer,
        call_all,
        event_bus.clone(),
    );

    #[cfg(feature = "auth")]
    let auth_service = init_auth_service(config, &shared, registry, service_id).await?;
    #[cfg(not(feature = "auth"))]
    let auth_service: Option<Arc<dyn SessionRevocationCheck>> = None;

    Ok((
        RouteHandlerDeps {
            logical_resolver: base.logical_resolver,
            key_store: base.key_store,
            storage_provider: base.storage_provider,
            app_sandbox_engine,
            messaging_broker: base.messaging_broker,
            native_dispatch,
            native_http,
            websocket_senders,
            http_routes,
            assets,
            sse_permits: control_plane_service.sse_permits(),
            control_plane_service: control_plane_service.clone(),
            control_plane: Some(control_plane_service),
            session_revocation: auth_service.map(|a| a as Arc<dyn SessionRevocationCheck>),
            event_bus: Some(event_bus),
        },
        shared,
    ))
}

/// Builds and wires the WASM app sandbox engine, the container sandbox
/// engine, and the shared WebSocket sender table. Extracted from
/// `build_route_handler_deps` so that function reads as sequential
/// composition rather than one large allocation block.
async fn build_sandbox_engines(
    config: &SubstrateConfig,
    registry: &EndpointRegistry,
    key_store: &Arc<KeyStore>,
    storage_provider: &Arc<dyn StorageProvider>,
    blob_provider: &Arc<dyn BlobProvider>,
    messaging_broker: &Arc<MqttBroker>,
    logical_resolver: &Arc<LogicalResolver>,
) -> anyhow::Result<(Arc<AppSandboxEngine>, Arc<ContainerEngine>, Arc<WebSocketSenders>, CallAll)> {
    let call_all = CallAll::from_config(config);
    let app_sandbox_engine = Arc::new(
        AppSandboxEngine::init_with_call_all(
            config,
            registry.get_all_endpoints(),
            key_store.clone(),
            storage_provider.clone(),
            blob_provider.clone(),
            messaging_broker.clone(),
            registry.clone(),
            logical_resolver.clone(),
            call_all.clone(),
        )
        .await?,
    );
    app_sandbox_engine
        .self_weak
        .set(Arc::downgrade(&app_sandbox_engine))
        .map_err(|_| anyhow::anyhow!("AppSandboxEngine::self_weak set more than once"))?;
    let websocket_senders = WebSocketSenders::new();
    app_sandbox_engine
        .websocket_senders
        .set(websocket_senders.clone())
        .map_err(|_| anyhow::anyhow!("AppSandboxEngine::websocket_senders set more than once"))?;

    replay_persisted_subscriptions(storage_provider, &app_sandbox_engine).await?;

    let podman_path = config
        .roles
        .podman_sandbox
        .as_ref()
        .map(|cfg| cfg.podman_path.clone())
        .unwrap_or_else(|| "podman".to_string());
    let podman_sandbox_engine = Arc::new(ContainerEngine::new(
        podman_path,
        &config.app_local_data_dir,
        Some(storage_provider.clone()),
    ));

    Ok((app_sandbox_engine, podman_sandbox_engine, websocket_senders, call_all))
}

/// Constructs the `ConversationService` with its full config derived from
/// the substrate config's `app_sandbox` role. Extracted from
/// `build_route_handler_deps`; the caller is responsible for wiring the
/// bidirectional `Weak` links to `AppSandboxEngine` and `ControlPlaneService`
/// afterwards (those components don't exist at construction time).
fn build_conversation_service(
    config: &SubstrateConfig,
    storage_provider: &Arc<dyn StorageProvider>,
    key_store: &Arc<KeyStore>,
    registry: &EndpointRegistry,
) -> anyhow::Result<Arc<ConversationService>> {
    // Same lifetime as `app_sandbox_engine` above -- built
    // once, wired to the real `ServiceProxy`/engine notifier once those
    // exist (`setup_router`, after `ConnectionRouter::init`).
    let app_sandbox_role = config.roles.app_sandbox.clone().unwrap_or_default();
    ConversationService::new(
        storage_provider.clone(),
        key_store.clone(),
        registry.clone(),
        syneroym_async_queue::QueueConfig {
            retry: RetryPolicy {
                max_attempts: 54,
                initial_backoff_ms: 100,
                backoff_multiplier: 2.0,
                max_backoff_ms: 900_000,
            },
            visibility_timeout_ms: 120_000,
            dlq_max_rows: 1000,
            max_pending_rows: syneroym_async_queue::DEFAULT_MAX_PENDING_ROWS,
        },
        ConversationConfig {
            store: StoreConversationConfig {
                max_body_bytes: app_sandbox_role.conversation_max_body_bytes,
                max_pending_per_conversation: app_sandbox_role
                    .conversation_max_pending_per_conversation,
                max_messages_per_conversation: app_sandbox_role
                    .conversation_max_messages_per_conversation,
                max_pending_age_secs: app_sandbox_role.conversation_max_pending_age_secs,
                max_clock_skew_secs: app_sandbox_role.conversation_max_clock_skew_secs,
                prekey_requests_per_peer_per_hour: app_sandbox_role
                    .conversation_prekey_requests_per_peer_per_hour,
                conversation_group_sync_secs: app_sandbox_role.conversation_group_sync_secs,
                conversation_group_rekey_secs: app_sandbox_role.conversation_group_rekey_secs,
                conversation_max_group_members: app_sandbox_role.conversation_max_group_members,
                conversation_max_dag_entries_per_conversation: app_sandbox_role
                    .conversation_max_dag_entries_per_conversation,
                conversation_max_sync_entries_per_call: app_sandbox_role
                    .conversation_max_sync_entries_per_call,
                conversation_relay_fanout: app_sandbox_role.conversation_relay_fanout,
                conversation_sync_now_budget_ms: app_sandbox_role.conversation_sync_now_budget_ms,
                conversation_background_sync_budget_ms: app_sandbox_role
                    .conversation_background_sync_budget_ms,
                max_held_age_secs: app_sandbox_role.conversation_max_held_age_secs,
                admission_ask_timeout_ms: app_sandbox_role.conversation_admission_ask_timeout_ms,
                admission_claim_secs: app_sandbox_role.conversation_admission_claim_secs,
                max_dropped_per_conversation: app_sandbox_role
                    .conversation_max_dropped_per_conversation,
                scrub_min_interval_secs: app_sandbox_role.conversation_scrub_min_interval_secs,
            },
        },
    )
}

/// Guest subscriptions survive a restart (ADR-0010 Finding A1): replay
/// every persisted row into the broker before the router starts accepting
/// connections. Best-effort per row -- one bad topic shouldn't block
/// substrate startup. Replayed concurrently (independent rows, no shared
/// state) to keep this bounded by the slowest single subscribe rather than
/// their sum.
async fn replay_persisted_subscriptions(
    storage_provider: &Arc<dyn StorageProvider>,
    app_sandbox_engine: &AppSandboxEngine,
) -> anyhow::Result<()> {
    let persisted_subscriptions = storage_provider.list_all_messaging_subscriptions().await?;
    let replay_results = futures::future::join_all(persisted_subscriptions.iter().map(
        |(subscribed_service_id, topic)| {
            app_sandbox_engine.register_internal_subscription(subscribed_service_id, topic)
        },
    ))
    .await;
    for ((subscribed_service_id, topic), result) in
        persisted_subscriptions.iter().zip(replay_results)
    {
        if let Err(e) = result {
            warn!(
                service_id = %subscribed_service_id,
                topic = %topic,
                error = %e,
                "Failed to replay messaging subscription on startup"
            );
        }
    }
    Ok(())
}

/// Constructs the configured blob backend (`Local` or `S3`). `S3` requires
/// building with the `aws` cargo feature (off by default -- see the
/// `object_store`/`digest` version-pin comment in the root `Cargo.toml`);
/// selecting it otherwise fails fast here with an actionable message rather
/// than silently falling back to `Local`.
fn build_blob_provider(config: &SubstrateConfig) -> anyhow::Result<Arc<dyn BlobProvider>> {
    let bs = &config.storage.blob_store;
    match bs.backend {
        BlobBackend::Local => Ok(Arc::new(ObjectStoreBlobProvider::new_local(
            bs.local_root.clone(),
            bs.max_blob_bytes,
            bs.max_service_total_bytes,
        )?)),
        BlobBackend::S3 => {
            #[cfg(feature = "aws")]
            {
                let s3 = bs.s3.as_ref().ok_or_else(|| {
                    anyhow::anyhow!(
                        "storage.blob_store.backend = \"s3\" requires [storage.blob_store.s3] to \
                         be configured"
                    )
                })?;
                Ok(Arc::new(ObjectStoreBlobProvider::new_s3(
                    &s3.endpoint,
                    &s3.bucket,
                    &s3.region,
                    bs.max_blob_bytes,
                    bs.max_service_total_bytes,
                )?))
            }
            #[cfg(not(feature = "aws"))]
            {
                Err(anyhow::anyhow!(
                    "storage.blob_store.backend = \"s3\" requires building syneroym-substrate \
                     with the `aws` feature (off by default)"
                ))
            }
        }
    }
}
