//! The native half of the parity harness: one service row per Roym service
//! instance, built over the shared `NativeHostFactory` handles.

use std::{collections::HashMap, path::PathBuf, sync::Arc, time::Duration};

use syneroym_app_host_native::{NativeAppHost, NativeHostFactory};
use syneroym_app_orchestration::{
    AppInstanceId, AppRegistry, LogicalServiceName, ServiceId, StaticInventory, TopologyEntry,
    TopologyEpoch, TopologyKey, TopologyMode,
};
use syneroym_core::{local_registry::EndpointRegistry, test_constants};
use syneroym_roym_catalog::native::NativeCatalog;
use syneroym_roym_conversation::native::NativeConversation;
use syneroym_roym_core::services;
use syneroym_roym_exchange::native::NativeExchange;
use syneroym_roym_inbox::native::NativeInbox;
use syneroym_roym_membership::native::NativeMembership;
use syneroym_roym_obligation::native::NativeObligation;
use syneroym_roym_profile::native::NativeProfile;
use syneroym_roym_scheduling::native::NativeScheduling;
use syneroym_roym_transaction::native::NativeTransaction;
use syneroym_roym_web::native::NativeWeb;
use syneroym_rpc::NativeService;

use super::did_for_service;
use crate::trust_fixtures;

/// One native service constructor, abstracted over its concrete type.
pub(crate) trait NativeCtor: NativeService + Sized {
    fn from_factory(id: String, factory: Arc<NativeHostFactory>, wire: bool) -> Self;
}

macro_rules! basic_native {
    ($($native:ident),+ $(,)?) => {
        $(
            impl NativeCtor for $native<NativeAppHost> {
                fn from_factory(id: String, factory: Arc<NativeHostFactory>, wire: bool) -> Self {
                    let f = factory;
                    Self::new(id, move |caller| if wire { f.host_for_wire(caller) } else { f.host_for(caller) })
                }
            }
        )+
    };
}

basic_native!(
    NativeProfile,
    NativeConversation,
    NativeCatalog,
    NativeTransaction,
    NativeScheduling,
    NativeObligation,
    NativeExchange,
    NativeMembership,
    NativeInbox,
);

impl NativeCtor for NativeWeb<NativeAppHost> {
    fn from_factory(id: String, factory: Arc<NativeHostFactory>, wire: bool) -> Self {
        let host = factory.clone();
        let http = factory;
        Self::new(
            id,
            move |caller| if wire { host.host_for_wire(caller) } else { host.host_for(caller) },
            move |caller| http.host_for_wire(caller),
        )
    }
}

fn via<T: NativeCtor + 'static>(
    id: String,
    factory: Arc<NativeHostFactory>,
    wire: bool,
) -> Arc<dyn NativeService> {
    Arc::new(T::from_factory(id, factory, wire))
}

/// One table row per service instance: its name, the base service whose
/// interface it serves, its wasm path and its native constructor.
pub(crate) struct ServiceRow {
    pub(crate) name: &'static str,
    pub(crate) base: &'static str,
    pub(crate) wasm_path: fn() -> PathBuf,
    pub(crate) build: fn(String, Arc<NativeHostFactory>, bool) -> Arc<dyn NativeService>,
}

pub(crate) const SERVICE_ROWS: &[ServiceRow] = &[
    ServiceRow {
        name: "web",
        base: "web",
        wasm_path: test_constants::roym_web_wasm_path,
        build: via::<NativeWeb<NativeAppHost>>,
    },
    ServiceRow {
        name: "profile",
        base: "profile",
        wasm_path: test_constants::roym_profile_wasm_path,
        build: via::<NativeProfile<NativeAppHost>>,
    },
    ServiceRow {
        name: "conversation",
        base: "conversation",
        wasm_path: test_constants::roym_conversation_wasm_path,
        build: via::<NativeConversation<NativeAppHost>>,
    },
    ServiceRow {
        name: "catalog",
        base: "catalog",
        wasm_path: test_constants::roym_catalog_wasm_path,
        build: via::<NativeCatalog<NativeAppHost>>,
    },
    ServiceRow {
        name: "transaction",
        base: "transaction",
        wasm_path: test_constants::roym_transaction_wasm_path,
        build: via::<NativeTransaction<NativeAppHost>>,
    },
    ServiceRow {
        name: "scheduling",
        base: "scheduling",
        wasm_path: test_constants::roym_scheduling_wasm_path,
        build: via::<NativeScheduling<NativeAppHost>>,
    },
    ServiceRow {
        name: "exchange",
        base: "exchange",
        wasm_path: test_constants::roym_exchange_wasm_path,
        build: via::<NativeExchange<NativeAppHost>>,
    },
    ServiceRow {
        name: "obligation",
        base: "obligation",
        wasm_path: test_constants::roym_obligation_wasm_path,
        build: via::<NativeObligation<NativeAppHost>>,
    },
    ServiceRow {
        name: "membership",
        base: "membership",
        wasm_path: test_constants::roym_membership_wasm_path,
        build: via::<NativeMembership<NativeAppHost>>,
    },
    ServiceRow {
        name: "inbox",
        base: "inbox",
        wasm_path: test_constants::roym_inbox_wasm_path,
        build: via::<NativeInbox<NativeAppHost>>,
    },
    ServiceRow {
        name: "membership2",
        base: "membership",
        wasm_path: test_constants::roym_membership_wasm_path,
        build: via::<NativeMembership<NativeAppHost>>,
    },
    ServiceRow {
        name: "exchange2",
        base: "exchange",
        wasm_path: test_constants::roym_exchange_wasm_path,
        build: via::<NativeExchange<NativeAppHost>>,
    },
];

pub(crate) struct NativeServices {
    pub(crate) web: Arc<NativeWeb<NativeAppHost>>,
    pub(crate) services: HashMap<&'static str, Arc<dyn NativeService>>,
    pub(crate) wires: HashMap<&'static str, Arc<dyn NativeService>>,
}

pub(crate) fn build(factories: &HashMap<&'static str, Arc<NativeHostFactory>>) -> NativeServices {
    let mut services: HashMap<&'static str, Arc<dyn NativeService>> = HashMap::new();
    let mut web: Option<Arc<NativeWeb<NativeAppHost>>> = None;

    for row in SERVICE_ROWS {
        let factory = factories[row.name].clone();
        let id = did_for_service(row.name);
        if row.name == "web" {
            let f = factory.clone();
            let f_http = factory;
            let built = Arc::new(NativeWeb::new(
                id,
                move |caller| f.host_for(caller),
                move |caller| f_http.host_for_wire(caller),
            ));
            services.insert(row.name, built.clone() as Arc<dyn NativeService>);
            web = Some(built);
        } else if row.name == "conversation" {
            use std::sync::Weak;

            use syneroym_app_host_native::ConversationSink;
            let f = factory.clone();
            let built = Arc::new(NativeConversation::new(id, move |caller| f.host_for(caller)));
            factory.set_conversation_sink(Arc::downgrade(&built) as Weak<dyn ConversationSink>);
            services.insert(row.name, built as Arc<dyn NativeService>);
        } else {
            services.insert(row.name, (row.build)(id, factory, false));
        }
    }

    let wires = SERVICE_ROWS
        .iter()
        .map(|row| {
            let factory = factories[row.name].clone();
            (row.name, (row.build)(did_for_service(row.name), factory, true))
        })
        .collect();

    NativeServices { web: web.expect("the service table has a web row"), services, wires }
}

/// The app instance of the second exchange. Its `membership` is
/// `membership2` and every other sibling is the primary node's, so it reads
/// the primary authority as a remote one.
pub(crate) const SECOND_APP_INSTANCE: &str = "roym2";

fn singleton(service_did: String) -> TopologyEntry {
    TopologyEntry {
        mode: TopologyMode::Singleton,
        members: vec![ServiceId::new(service_did)],
        sharding_strategy: None,
        epoch: TopologyEpoch(1),
        cache_ttl: Duration::from_secs(60),
        not_after: None,
    }
}

/// Registers every sibling of the primary app instance, and the second
/// instance, whose logical names resolve to the primary services except
/// `exchange` and `membership`.
pub(crate) fn populate_inventory(
    inventory: &StaticInventory,
    app_instance: &AppInstanceId,
    skip: Option<&'static str>,
) {
    let second = AppInstanceId::new(SECOND_APP_INSTANCE);
    for svc in services::SIBLINGS {
        if skip == Some(svc.name) {
            continue;
        }
        let name = LogicalServiceName::new(svc.name);
        inventory.register(
            TopologyKey::local(app_instance.clone(), name.clone()),
            singleton(did_for_service(svc.name)),
        );
        let second_did = match svc.name {
            "exchange" => did_for_service("exchange2"),
            "membership" => did_for_service("membership2"),
            other => did_for_service(other),
        };
        inventory.register(TopologyKey::local(second.clone(), name), singleton(second_did));
    }
}

/// Puts `exchange2` and `membership2` into their own app instance, under the
/// second exchange's owner.
pub(crate) async fn register_second_org(reg: &EndpointRegistry) {
    for (service, logical) in [("exchange2", "exchange"), ("membership2", "membership")] {
        let id = did_for_service(service);
        reg.set_app_context(id.clone(), SECOND_APP_INSTANCE.to_string(), logical.to_string())
            .await
            .unwrap();
        reg.set_owner(id, trust_fixtures::dir2_owner_did()).await.unwrap();
    }
}
