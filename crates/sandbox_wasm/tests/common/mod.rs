//! Shared test fixtures and helpers for `crates/sandbox_wasm/tests/`
//! integration tests.

#[allow(dead_code)]
pub mod abac;

use syneroym_wit_interfaces::control_plane::exports::syneroym::control_plane::orchestrator::{
    ArtifactSource, DeployManifest, ServiceConfig, ServiceType, WasmManifest,
};

/// Builds a [`DeployManifest`] for a WASM component with the specified byte
/// payload and exposed interfaces.
pub fn wasm_deploy_manifest(bytes: Vec<u8>, interfaces: Vec<String>) -> DeployManifest {
    DeployManifest::unpublished(
        ServiceConfig {
            env: vec![],
            args: vec![],
            custom_config: None,
            quota: None,
            schema: None,
            rotation_policy: None,
            fdae_policy: None,
            health_check: None,
            wake: None,
            assets: None,
            visibility: None,
        },
        ServiceType::Wasm(WasmManifest {
            source: ArtifactSource::Binary(bytes),
            hash: None,
            interfaces,
        }),
    )
}
