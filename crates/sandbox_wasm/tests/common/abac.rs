//! Shared `abac-test` fixture: one policy, engine and seeded rows for the
//! stage-4 after-step integration tests.

use std::{
    fs,
    path::Path,
    sync::{Arc, Weak},
};

use serde_json::json;
use syneroym_core::{
    config::SubstrateConfig, local_registry::EndpointRegistry, storage::MockStorage, test_constants,
};
use syneroym_data_blob::{BlobProvider, ObjectStoreBlobProvider};
use syneroym_data_db::{SqliteStorageProvider, StorageProvider, host_store::RecordWriteValue};
use syneroym_data_keystore::KeyStore;
use syneroym_fdae::{Policy, parse_and_validate};
use syneroym_mqtt_broker::{MqttBroker, MqttBrokerConfig};
use syneroym_rpc::{Ability, AuthLevel, CallerContext, Capability, ResourceUri, RowAuthorizer};
use syneroym_sandbox_wasm::{
    AppSandboxEngine, HostState, MessagingContext, StreamContext, empty_service_proxy,
};

use super::wasm_deploy_manifest;

pub const SERVICE_ID: &str = "abac-test-svc";

/// A single permission opted into the stage-4 after-step (ADR-0017 §7),
/// reachable via `data-layer/read` and terminating in a bare `caller`
/// match against `profiles.creator_uuid` (no join needed) -- mirrors
/// `data_layer_integration.rs`'s `principal_column`-direct shape.
///
/// `lookup_targets` is also stage-4-gated, via an unconditionally public
/// permission (`paths: []`, no `principal_column` needed):
/// `stage4_nested_read_does_not_re_enter_the_after_step` needs a nested
/// read that reliably returns rows *today*, under the
/// intact `LocalReadOnly` exemption, so a regression in that exemption
/// flips the fixture's decision and fails the test's outer assertion.
/// `paths: []` only makes the row-level predicate unconditional; it does
/// **not** bypass `applicable_permissions`' capability gate
/// (`compile.rs::applicable_permissions`), which requires a *held
/// capability* before any permission -- public or not -- becomes
/// applicable. `CallerContext::service_abac` is deliberately capability-less,
/// so if the exemption were ever narrowed, this nested read would
/// compile `deny_all()` (zero rows, deny-closed), not re-enter
/// `authorize_rows` -- the capability gate independently blocks true
/// recursion regardless of this exemption. See the test's own doc comment
/// for what the test does and doesn't prove.
///
/// `lookup_targets` also carries a `fields.deny` (CLS), unlike `profiles`,
/// so `stage4_cls_mask_unions_with_the_after_step_redact_set` has a
/// permission combining both to assert against, which
/// no existing `profiles` permission does (adding `fields.deny` there would
/// change what `stage4_redact_removes_the_named_field_before_the_guest_sees_it`
/// asserts survives the redact).
pub fn abac_policy() -> String {
    r#"{
        "version": "fdae/v1",
        "definitions": {
            "profiles": {
                "table": "profiles",
                "principal_column": "creator_uuid",
                "permissions": {
                    "view": {
                        "allows": ["data-layer/read"],
                        "paths": [["caller"]],
                        "fields": { "deny": ["ssn"] },
                        "authorize_rows": true
                    }
                }
            },
            "lookup_targets": {
                "table": "lookup_targets",
                "permissions": {
                    "view": {
                        "allows": ["data-layer/read"],
                        "paths": [],
                        "fields": { "deny": ["classification"] },
                        "authorize_rows": true
                    }
                }
            }
        }
    }"#
    .to_string()
}

pub fn test_messaging_context() -> MessagingContext {
    MessagingContext {
        broker: Arc::new(MqttBroker::new(MqttBrokerConfig::default()).unwrap()),
        engine: Weak::new(),
    }
}

pub fn test_streaming_context() -> StreamContext {
    StreamContext {
        registry: EndpointRegistry::new_mock(Arc::new(MockStorage::new())),
        engine: Weak::new(),
    }
}

pub async fn make_engine_with_storage(
    dir: &Path,
) -> (Arc<AppSandboxEngine>, Arc<dyn StorageProvider>, Arc<KeyStore>, Arc<dyn BlobProvider>) {
    let mut config = SubstrateConfig {
        app_local_data_dir: dir.join("data"),
        app_data_dir: dir.join("user_data"),
        app_cache_dir: dir.join("cache"),
        app_log_dir: dir.join("logs"),
        profile: "full".to_string(),
        ..SubstrateConfig::default()
    };
    config.resolve_paths();

    let key_store = Arc::new(KeyStore::new());
    let storage_provider: Arc<dyn StorageProvider> =
        Arc::new(SqliteStorageProvider::new(&config.storage.db_dir, false).unwrap());
    let blob_provider: Arc<dyn BlobProvider> =
        Arc::new(ObjectStoreBlobProvider::in_memory(u64::MAX, None));

    let engine = AppSandboxEngine::init(
        &config,
        vec![],
        key_store.clone(),
        storage_provider.clone(),
        blob_provider.clone(),
        Arc::new(MqttBroker::new(MqttBrokerConfig::default()).unwrap()),
        EndpointRegistry::new_mock(Arc::new(MockStorage::new())),
        syneroym_app_orchestration::empty_resolver(),
    )
    .await
    .unwrap();
    (Arc::new(engine), storage_provider, key_store, blob_provider)
}

pub fn real_caller(did: &str) -> CallerContext {
    CallerContext::verified(
        did,
        AuthLevel::Ucan,
        vec![Capability {
            with: ResourceUri::service(SERVICE_ID, SERVICE_ID),
            can: Ability(Ability::DATA_LAYER_READ.to_string()),
            caveats: None,
        }],
    )
}

/// Coerces the concrete engine to `Arc<dyn RowAuthorizer>` at this typed
/// `let` (same unsized-coercion pattern `build_store_and_instantiate`
/// itself uses for `self_weak`), then downgrades -- the resulting `Weak`
/// shares the same underlying allocation as `engine`, so it upgrades
/// successfully as long as `engine` (or any clone) is still alive.
pub fn row_authorizer_for(engine: &Arc<AppSandboxEngine>) -> Weak<dyn RowAuthorizer> {
    let trait_object: Arc<dyn RowAuthorizer> = engine.clone();
    Arc::downgrade(&trait_object)
}

#[allow(clippy::too_many_arguments)]
pub fn build_host_state(
    key_store: Arc<KeyStore>,
    storage_provider: Arc<dyn StorageProvider>,
    blob_provider: Arc<dyn BlobProvider>,
    caller: CallerContext,
    config_generation: u64,
    policy: Arc<Policy>,
    row_authorizer: Weak<dyn RowAuthorizer>,
) -> HostState {
    HostState::new(
        SERVICE_ID.to_string(),
        None,
        key_store,
        storage_provider,
        blob_provider,
        caller,
        config_generation,
        test_messaging_context(),
        test_streaming_context(),
        empty_service_proxy(),
        Some(policy),
        false,
        row_authorizer,
        None,
        syneroym_app_orchestration::empty_resolver(),
    )
}

pub struct Deployed {
    pub engine: Arc<AppSandboxEngine>,
    pub storage_provider: Arc<dyn StorageProvider>,
    pub key_store: Arc<KeyStore>,
    pub blob_provider: Arc<dyn BlobProvider>,
    pub policy: Arc<Policy>,
    pub config_generation: u64,
}

/// Deploys the fixture under `mode`, seeds `profiles` with two rows (one
/// owned by `did:key:zAlice`, one by a different principal), and returns
/// everything a test needs to drive `HostState::store::Host` as Alice.
/// `None` when the WASM artifact hasn't been built.
pub async fn deploy_with_mode(dir: &Path, mode: &str) -> Option<Deployed> {
    let wasm_bytes = fs::read(test_constants::abac_test_wasm_path()).ok()?;
    let (engine, storage_provider, key_store, blob_provider) = make_engine_with_storage(dir).await;
    // Mirrors the composition root (`runtime.rs`): without this, the
    // after-step's own throw-away instance gets `empty_row_authorizer()`
    // (`build_store_and_instantiate` falls back to it when `self_weak` is
    // unset), so any nested read from inside `authorize_rows` could never
    // actually re-enter it -- silently defeating any test of the
    // after-step recursion bound.
    engine.self_weak.set(Arc::downgrade(&engine)).unwrap();

    storage_provider.save_fdae_policy(SERVICE_ID, &abac_policy()).await.unwrap();
    let config_generation = storage_provider
        .save_config_generation(SERVICE_ID, &json!({ "mode": mode }).to_string())
        .await
        .unwrap();

    let manifest = wasm_deploy_manifest(wasm_bytes, vec![]);
    engine.deploy_wasm(SERVICE_ID, &manifest).await.unwrap();

    let store = storage_provider.open_service_db(SERVICE_ID, &key_store).await.unwrap();
    store
        .put(
            "profiles",
            &RecordWriteValue {
                id: "owned-by-alice".to_string(),
                payload: json!({
                    "creator_uuid": "did:key:zAlice",
                    "title": "plumber",
                    "classification": "secret",
                    "ssn": "111-22-3333"
                })
                .to_string()
                .into_bytes(),
            },
            SERVICE_ID,
            None,
        )
        .await
        .unwrap();
    store
        .put(
            "profiles",
            &RecordWriteValue {
                id: "owned-by-someone-else".to_string(),
                payload: json!({"creator_uuid": "did:key:zBob", "title": "plumber"})
                    .to_string()
                    .into_bytes(),
            },
            SERVICE_ID,
            None,
        )
        .await
        .unwrap();
    drop(store);

    let policy = Arc::new(parse_and_validate(&abac_policy()).unwrap());
    Some(Deployed { engine, storage_provider, key_store, blob_provider, policy, config_generation })
}

/// Skips (or, under `CI`, fails) a test whose fixture artifact wasn't
/// built. The silent-skip half is the house pattern shared by every
/// WASM-fixture test in this workspace (`data_layer_integration.rs` and
/// friends), kept here for local-dev convenience; the `CI` panic is
/// deliberately narrower than that pattern -- these tests are the
/// stage-4 after-step's security evidence, and CI is known to build this
/// fixture (`.github/actions/ci-build-and-test/action.yml`), so a silent
/// skip there would mean a green run stopped proving what it claims to.
#[allow(unused_macros)]
macro_rules! skip_if_missing_artifact {
    ($test_name:expr) => {
        panic!(
            "{}: abac-test WASM artifact not found. Run `mise run build:test-components` to build \
             test fixtures.",
            $test_name
        );
    };
}

#[allow(unused_imports)]
pub(crate) use skip_if_missing_artifact;
