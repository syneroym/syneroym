//! Roym native SynApp initialization and dispatch.

#[cfg(feature = "roym")]
use std::sync::Arc;

#[cfg(feature = "roym")]
use syneroym_app_host_native::NativeHostFactory;
#[cfg(feature = "roym")]
use syneroym_core::{
    config::SubstrateConfig,
    http_routes::HttpRoute,
    local_registry::{EndpointRegistry, HTTP_NATIVE_INTERFACE},
};

#[cfg(feature = "roym")]
use super::handles::SharedNodeHandles;

#[cfg(all(test, feature = "roym"))]
mod tests;

#[cfg(feature = "roym")]
use syneroym_roym_core::services;

#[cfg(feature = "roym")]
const ROYM_APP_INSTANCE: &str = "roym";

#[cfg(feature = "roym")]
/// Internal dispatch id for one Roym service's native build — the key its
/// `NativeService`, its `endpoint_registry` `NativeHostChannel`, and every
/// sibling `TopologyEntry` member share. Shaped as a `did:key:` string so
/// it satisfies `ServiceId`'s invariant; it is never resolved as a real
/// DID (native dispatch is in-process, no handshake), only matched.
///
/// An inbound remote stream naming this id fails the E2E handshake because
/// no ed25519 private key exists for `did:key:roym-*`, and native services
/// are registered only in the local registry (`EndpointRegistry::register`),
/// never published to the external community registry.
pub(super) fn roym_dispatch_id(name: &str) -> String {
    format!("did:key:roym-{name}")
}

#[cfg(feature = "roym")]
fn roym_http_routes() -> Vec<HttpRoute> {
    vec![
        HttpRoute {
            method: "POST".into(),
            path: "/rpc".into(),
            target: "guest".into(),
            operation: "handle-request".into(),
            collection: None,
            topic: None,
            protocol: None,
            public: true,
        },
        HttpRoute {
            method: "GET".into(),
            path: "/health".into(),
            target: "guest".into(),
            operation: "handle-request".into(),
            collection: None,
            topic: None,
            protocol: None,
            public: true,
        },
        HttpRoute {
            method: "GET".into(),
            path: "/ws".into(),
            target: "guest".into(),
            operation: "handle-upgrade".into(),
            collection: None,
            topic: None,
            protocol: None,
            public: true,
        },
    ]
}

/// Initialises all Roym services, wires HTTP and topology, and optionally
/// loads the Hub UI bundle. Sequencing function — each phase is extracted
/// into a named helper below.
#[cfg(feature = "roym")]
pub(super) async fn init_roym(
    shared: &SharedNodeHandles,
    endpoint_registry: &EndpointRegistry,
    node_service_id: &str,
    config: &SubstrateConfig,
) -> anyhow::Result<Vec<Arc<NativeHostFactory>>> {
    use syneroym_identity::substrate;

    let factories = init_roym_services(shared, endpoint_registry, node_service_id).await?;

    // 2. App context and dependency bindings.
    let web_id = roym_dispatch_id(services::WEB.name);
    wire_roym_topology(shared, endpoint_registry, &web_id).await?;

    // 3. The UI bundle.
    load_roym_ui_bundle(shared, &web_id, config).await;

    for factory in &factories {
        factory.set_record_signer(shared.record_signer().clone());
    }

    if let Some(owner_did) = config.roles.roym.as_ref().and_then(|r| r.owner_did.as_ref()) {
        substrate::resolve_did_key(owner_did)
            .map_err(|e| anyhow::anyhow!("invalid roym.owner_did '{owner_did}': {e}"))?;
        for svc in services::ALL {
            endpoint_registry.set_owner(roym_dispatch_id(svc.name), owner_did.clone()).await?;
        }
    }

    Ok(factories)
}

/// Builds one factory and NativeService for every Roym service.
#[cfg(feature = "roym")]
async fn init_roym_services(
    shared: &SharedNodeHandles,
    endpoint_registry: &EndpointRegistry,
    node_service_id: &str,
) -> anyhow::Result<Vec<Arc<NativeHostFactory>>> {
    use syneroym_rpc::NativeService;

    let factory_web = init_roym_web(shared, endpoint_registry, node_service_id).await?;
    let factory_profile =
        init_roym_service(shared, endpoint_registry, services::PROFILE, |factory, id| {
            let f = factory.clone();
            Arc::new(syneroym_roym_profile::native::NativeProfile::new(id, move |caller| {
                f.host_for(caller)
            })) as Arc<dyn NativeService>
        })
        .await?;
    let factory_conv =
        init_roym_service(shared, endpoint_registry, services::CONVERSATION, |factory, id| {
            use std::sync::Weak;

            use syneroym_app_host_native::ConversationSink;
            let f = factory.clone();
            let conv = Arc::new(syneroym_roym_conversation::native::NativeConversation::new(
                id,
                move |caller| f.host_for(caller),
            ));
            factory.set_conversation_sink(Arc::downgrade(&conv) as Weak<dyn ConversationSink>);
            conv
        })
        .await?;
    let factory_cat =
        init_roym_service(shared, endpoint_registry, services::CATALOG, |factory, id| {
            let f = factory.clone();
            Arc::new(syneroym_roym_catalog::native::NativeCatalog::new(id, move |caller| {
                f.host_for(caller)
            })) as Arc<dyn NativeService>
        })
        .await?;
    let factory_tx =
        init_roym_service(shared, endpoint_registry, services::TRANSACTION, |factory, id| {
            let f = factory.clone();
            Arc::new(syneroym_roym_transaction::native::NativeTransaction::new(id, move |caller| {
                f.host_for(caller)
            })) as Arc<dyn NativeService>
        })
        .await?;
    let factory_sched =
        init_roym_service(shared, endpoint_registry, services::SCHEDULING, |factory, id| {
            let f = factory.clone();
            Arc::new(syneroym_roym_scheduling::native::NativeScheduling::new(id, move |caller| {
                f.host_for(caller)
            })) as Arc<dyn NativeService>
        })
        .await?;
    let factory_dir =
        init_roym_service(shared, endpoint_registry, services::EXCHANGE, |factory, id| {
            let f = factory.clone();
            Arc::new(syneroym_roym_exchange::native::NativeExchange::new(id, move |caller| {
                f.host_for(caller)
            })) as Arc<dyn NativeService>
        })
        .await?;
    let factory_obl =
        init_roym_service(shared, endpoint_registry, services::OBLIGATION, |factory, id| {
            let f = factory.clone();
            Arc::new(syneroym_roym_obligation::native::NativeObligation::new(id, move |caller| {
                f.host_for(caller)
            })) as Arc<dyn NativeService>
        })
        .await?;
    let factory_membership =
        init_roym_service(shared, endpoint_registry, services::MEMBERSHIP, |factory, id| {
            let f = factory.clone();
            Arc::new(syneroym_roym_membership::native::NativeMembership::new(id, move |caller| {
                f.host_for(caller)
            })) as Arc<dyn NativeService>
        })
        .await?;
    let factory_inbox =
        init_roym_service(shared, endpoint_registry, services::INBOX, |factory, id| {
            let f = factory.clone();
            Arc::new(syneroym_roym_inbox::native::NativeInbox::new(id, move |caller| {
                f.host_for(caller)
            })) as Arc<dyn NativeService>
        })
        .await?;

    Ok(vec![
        factory_web,
        factory_profile,
        factory_conv,
        factory_cat,
        factory_tx,
        factory_sched,
        factory_dir,
        factory_obl,
        factory_membership,
        factory_inbox,
    ])
}

/// Builds one Roym service's native factory, instance and endpoint entry.
#[cfg(feature = "roym")]
async fn init_roym_service<F>(
    shared: &SharedNodeHandles,
    endpoint_registry: &EndpointRegistry,
    service: services::Service,
    make_native: F,
) -> anyhow::Result<Arc<NativeHostFactory>>
where
    F: FnOnce(Arc<NativeHostFactory>, String) -> Arc<dyn syneroym_rpc::NativeService>,
{
    use syneroym_core::local_registry::SubstrateEndpoint;

    let id = roym_dispatch_id(service.name);
    let factory = NativeHostFactory::new(
        id.clone(),
        shared.key_store().clone(),
        shared.storage_provider().clone(),
        shared.blob_provider().clone(),
        shared.messaging_broker().clone(),
        endpoint_registry.clone(),
        shared.logical_resolver().clone(),
        shared.conversation().clone(),
        shared.websocket_senders().clone(),
        service.name == services::CONVERSATION.name,
    )
    .with_call_all(shared.call_all().clone())
    .with_event_bus(shared.event_bus().clone());
    let native = make_native(factory.clone(), id.clone());
    shared.native_dispatch().insert(id.clone(), native);
    endpoint_registry
        .register(
            id.clone(),
            service.interface.to_string(),
            SubstrateEndpoint::NativeHostChannel { service_id: id },
        )
        .await?;
    Ok(factory)
}

#[cfg(feature = "roym")]
async fn init_roym_web(
    shared: &SharedNodeHandles,
    endpoint_registry: &EndpointRegistry,
    node_service_id: &str,
) -> anyhow::Result<Arc<NativeHostFactory>> {
    use std::sync::Weak;

    use syneroym_app_host_native::{HttpSink, NativeHttpAdapter, WebSocketSink};
    use syneroym_core::local_registry::SubstrateEndpoint;
    use syneroym_rpc::NativeHttpService;

    let factory = init_roym_service(shared, endpoint_registry, services::WEB, |factory, id| {
        use syneroym_roym_web::native::NativeWeb;

        let f = factory.clone();
        let f_http = factory.clone();
        let web = Arc::new(NativeWeb::new(
            id.clone(),
            move |caller| f.host_for(caller),
            // A guest HTTP / websocket request is router ingress, so the
            // native shim builds a wire-origin host for it, matching the WASM
            // engine's unconditional `from_wire` on every guest HTTP request.
            move |caller| f_http.host_for_wire(caller),
        ));
        factory.set_http_sink(Arc::downgrade(&web) as Weak<dyn HttpSink>);
        factory.set_websocket_sink(Arc::downgrade(&web) as Weak<dyn WebSocketSink>);
        let adapter = Arc::new(NativeHttpAdapter::new(
            factory.clone(),
            Arc::downgrade(&web) as Weak<dyn HttpSink>,
            Arc::downgrade(&web) as Weak<dyn WebSocketSink>,
        ));
        shared.native_http().insert(id.clone(), adapter.clone() as Arc<dyn NativeHttpService>);
        shared
            .native_http()
            .insert(node_service_id.to_string(), adapter as Arc<dyn NativeHttpService>);
        shared.http_routes().insert(id.clone(), roym_http_routes());
        shared.http_routes().insert(node_service_id.to_string(), roym_http_routes());
        web as Arc<dyn syneroym_rpc::NativeService>
    })
    .await?;

    let web_id = roym_dispatch_id(services::WEB.name);
    endpoint_registry
        .register(
            web_id.clone(),
            HTTP_NATIVE_INTERFACE.to_string(),
            SubstrateEndpoint::NativeHostChannel { service_id: web_id.clone() },
        )
        .await?;
    endpoint_registry
        .register(
            node_service_id.to_string(),
            HTTP_NATIVE_INTERFACE.to_string(),
            SubstrateEndpoint::NativeHostChannel { service_id: web_id },
        )
        .await?;
    Ok(factory)
}

// ── Topology and UI bundle wiring ────────────────────────────────────────────

#[cfg(feature = "roym")]
fn singleton_entry(name: &str) -> syneroym_app_orchestration::TopologyEntry {
    use std::time::Duration;

    use syneroym_app_orchestration::{
        TopologyEntry, TopologyEpoch, TopologyMode, models::ServiceId,
    };

    TopologyEntry {
        mode: TopologyMode::Singleton,
        members: vec![ServiceId::new(roym_dispatch_id(name))],
        sharding_strategy: None,
        epoch: TopologyEpoch(1),
        cache_ttl: Duration::from_secs(60),
        not_after: None,
    }
}

/// Every intra-app dependency binding the linked build needs, as
/// `(consumer, dependency)`. `roym.toml` declares the same edges; a test
/// compares the two, so a new `depends_on` without a binding fails the build
/// instead of failing one call at run time.
#[cfg(feature = "roym")]
pub(crate) const ROYM_BINDINGS: &[(&str, &str)] = &[
    (services::CONVERSATION.name, services::PROFILE.name),
    (services::CATALOG.name, services::PROFILE.name),
    (services::CATALOG.name, services::INBOX.name),
    (services::EXCHANGE.name, services::CATALOG.name),
    (services::EXCHANGE.name, services::MEMBERSHIP.name),
    (services::EXCHANGE.name, services::INBOX.name),
    (services::TRANSACTION.name, services::CONVERSATION.name),
    (services::TRANSACTION.name, services::SCHEDULING.name),
    (services::TRANSACTION.name, services::CATALOG.name),
    (services::TRANSACTION.name, services::OBLIGATION.name),
    (services::TRANSACTION.name, services::EXCHANGE.name),
    (services::TRANSACTION.name, services::PROFILE.name),
    (services::OBLIGATION.name, services::CATALOG.name),
];

/// Registers the Roym app context for every service and persists all
/// intra-app dependency bindings so they survive a restart.
#[cfg(feature = "roym")]
async fn wire_roym_topology(
    shared: &SharedNodeHandles,
    endpoint_registry: &EndpointRegistry,
    web_id: &str,
) -> anyhow::Result<()> {
    use syneroym_app_orchestration::{AppInstanceId, LogicalServiceName, TopologyKey};

    for svc in services::ALL {
        endpoint_registry
            .set_app_context(
                roym_dispatch_id(svc.name),
                ROYM_APP_INSTANCE.to_string(),
                svc.name.to_string(),
            )
            .await?;
    }
    for dep in services::SIBLINGS {
        let entry = singleton_entry(dep.name);
        shared.logical_resolver().register(
            TopologyKey::local(
                AppInstanceId::new(ROYM_APP_INSTANCE),
                LogicalServiceName::new(dep.name),
            ),
            entry.clone(),
        );
        endpoint_registry
            .save_binding(web_id, ROYM_APP_INSTANCE, dep.name, &serde_json::to_string(&entry)?)
            .await?;
    }

    for (consumer, dependency) in ROYM_BINDINGS {
        endpoint_registry
            .save_binding(
                &roym_dispatch_id(consumer),
                ROYM_APP_INSTANCE,
                dependency,
                &serde_json::to_string(&singleton_entry(dependency))?,
            )
            .await?;
    }

    register_roym_wakes(endpoint_registry).await?;

    Ok(())
}

#[cfg(feature = "roym")]
pub(super) const ROYM_MANIFEST_TOML: &str = include_str!("../../../roym_core/app/roym.toml");

#[cfg(feature = "roym")]
pub(super) async fn register_roym_wakes(
    endpoint_registry: &EndpointRegistry,
) -> anyhow::Result<()> {
    use syneroym_app_orchestration::SynAppManifest;
    use syneroym_core::storage::DeployFacts;

    let manifest = SynAppManifest::from_toml(ROYM_MANIFEST_TOML)
        .map_err(|e| anyhow::anyhow!("failed to parse embedded roym.toml: {e}"))?;
    for (svc_name, spec) in manifest.services {
        if let Some(wake) = spec.config.wake {
            let wake_json = serde_json::to_string(&wake).map_err(|e| {
                anyhow::anyhow!("failed to serialize wake spec for {svc_name}: {e}")
            })?;
            let facts = DeployFacts::new("nativehost").with_wake_json(wake_json);
            endpoint_registry.set_deploy_facts(roym_dispatch_id(svc_name.as_ref()), facts).await?;
        }
    }
    Ok(())
}

/// Unpacks the Hub UI bundle from the configured path and registers it in
/// the blob store and asset table. Errors are warned and skipped rather
/// than propagated — a missing or unreadable bundle degrades to serving
/// the API without the Hub, not a startup failure.
#[cfg(feature = "roym")]
async fn load_roym_ui_bundle(shared: &SharedNodeHandles, web_id: &str, config: &SubstrateConfig) {
    use std::{collections::BTreeSet, fs};

    use syneroym_control_plane::assets;
    use syneroym_core::asset_manifest::ServiceAssets;

    let Some(path) = config.roles.roym.as_ref().and_then(|r| r.ui_bundle_path.as_ref()) else {
        tracing::info!("no roym.ui_bundle_path configured; serving the API without the Hub");
        return;
    };

    let archive = match fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            tracing::warn!(?path, %e, "Roym UI bundle could not be read; serving API without Hub");
            return;
        }
    };

    // A DEK load failure must not silently downgrade to unpacking the
    // bundle unencrypted — skip bundle registration and log a warning
    // instead, the same way an unpack or manifest-store failure below does.
    let dek = match shared.storage_provider().load_service_dek(web_id, shared.key_store()).await {
        Ok(d) => d,
        Err(e) => {
            tracing::warn!(
                ?path,
                %e,
                "Roym UI bundle's service DEK could not be loaded; serving API \
                 without Hub rather than unpacking it unencrypted"
            );
            return;
        }
    };

    let mut written = BTreeSet::new();
    let manifest = assets::unpack_asset_bundle(
        web_id,
        &archive,
        None,
        &roym_http_routes(),
        shared.blob_provider(),
        dek.clone(),
        &mut written,
    )
    .await;

    match manifest {
        Ok(m) => match assets::store_manifest(web_id, &m, shared.blob_provider(), dek).await {
            Ok(manifest_hash) => {
                shared.assets().insert(
                    web_id.to_string(),
                    ServiceAssets { manifest: Arc::new(m), public: true, manifest_hash },
                );
            }
            Err(e) => {
                tracing::warn!(
                    ?path,
                    %e,
                    "Roym UI bundle manifest could not be stored; serving API without Hub"
                );
            }
        },
        Err(e) => {
            tracing::warn!(?path, %e, "Roym UI bundle unpack failed; serving API without Hub");
        }
    }
}
