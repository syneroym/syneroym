//! Shared full-substrate-instance bootstrap for `crates/substrate/tests/*.rs`
//! integration suites. Each consuming file (`http_passthrough_e2e.rs`,
//! `stream_client_e2e.rs`, `messaging_client_e2e.rs`) pulls this in via
//! `mod common;` -- since every `tests/*.rs` file is compiled as its own
//! independent test binary, this module (and `SUBSTRATE_TEST_LOCK` below)
//! is duplicated once per consuming binary, not shared process-wide.
//!
//! Extracted from three near-verbatim ~90-line copies that had already
//! started drifting (`http_passthrough_e2e.rs`'s copy added the DHT-port
//! lock guard below; the other two didn't have it).
//!
//! [`SubstrateNode`] (in [`node`]) is the multi-node counterpart: a builder
//! for one node at a time, with the serial guarantee left to the caller via
//! [`serial_guard`]. A test that needs two live nodes uses that; a
//! single-node test can use either.

#![allow(clippy::cognitive_complexity, dead_code)]

// Keeps the macOS SystemConfiguration interface-name crash out of every test
// binary that uses this module.
syneroym_core::install_macos_network_compat!();

mod node;

/// Stand-ins for coordinators and registries, for the home-relay tests.
mod relay;

/// Supervisor-family test fixtures. Gated on the `supervisor` feature (in the
/// default set) because it pulls the inventory type from the optional
/// `syneroym-app-supervisor` crate.
#[cfg(feature = "supervisor")]
mod fixtures;

/// Shared deploy helpers: `deploy_app`, `try_deploy_app`.
mod deploy;

pub mod conversation_fixture;
pub mod conversation_peer;
pub mod mailbox_client;
pub mod mailbox_passport;
pub mod mailbox_receiver;
pub mod mailbox_world;
pub mod outbox;
pub mod passport;
pub mod roym;
pub mod roym_contacts;
pub mod roym_exchange;
pub mod roym_flow;
pub mod roym_group;
pub mod roym_mailbox;
pub mod roym_match;
pub mod roym_reputation;
pub mod roym_wait;
pub mod roym_want;
pub mod session;
pub mod streams;

use std::{
    net::{Ipv4Addr, SocketAddr, TcpListener as StdTcpListener},
    sync::{
        Mutex as StdMutex,
        atomic::{AtomicU16, Ordering},
    },
    time::Duration,
};

#[allow(unused_imports)]
pub use deploy::*;
#[cfg(feature = "supervisor")]
#[allow(unused_imports)]
pub use fixtures::*;
#[allow(unused_imports)]
pub use node::*;
#[allow(unused_imports)]
pub use relay::*;
use syneroym_core::{
    config::{ClientGatewayRole, LogTarget, SubstrateConfig},
    dht_registry::EndpointMechanism,
};
use syneroym_identity::{Identity, substrate};
use syneroym_sdk::SyneroymClient;
use syneroym_substrate::identity;
use tempfile::TempDir;
use tokio::{
    sync::{Mutex, MutexGuard, mpsc, mpsc::Sender},
    task::JoinHandle,
    time,
};

/// Every consuming test file spins up a full substrate instance, and each
/// one includes a `mainline` DHT component that (independent of the
/// caller's own per-test `iroh_port`/`registry_port`/`gateway_port`
/// arguments) always tries the standard BitTorrent DHT port `6881` first.
/// With `cargo test`'s default in-binary parallelism, two tests in the same
/// binary starting at once can reliably lose that race with an `Address
/// already in use` startup failure. Serializing full-substrate-instance
/// setup within one binary (not a fix to the DHT component itself, which is
/// out of scope here) avoids it; cross-binary parallelism (separate
/// `cargo test --test` processes, each with its own copy of this static) is
/// unaffected.
///
/// The guard this returns is held by `SubstrateTestContext` for its whole
/// lifetime (a struct field, dropped only at `teardown`/drop), not just
/// through `setup` -- so, incidentally, no two tests in one binary ever
/// have a substrate live at the same time either, not only never mid-setup.
/// At least one consuming file (`static_assets_e2e.rs`'s `counter_value`)
/// now depends on that full-lifetime property, not just the port race, to
/// read a process-global metrics counter safely -- narrowing this lock back
/// to just the setup race would silently reopen that.
static SUBSTRATE_TEST_LOCK: Mutex<()> = Mutex::const_new(());

/// Hold this for a whole test body to keep any other test in the same binary
/// from running a substrate stack at the same time. [`SubstrateNode`] does
/// not take it on its own -- a multi-node test needs several nodes live at
/// once, so the serialisation boundary is the test, not the node.
/// [`SubstrateTestContext`] takes the same lock internally instead.
pub async fn serial_guard() -> MutexGuard<'static, ()> {
    SUBSTRATE_TEST_LOCK.lock().await
}

/// Ports below 32_768 sit outside the OS's ephemeral range on Linux and
/// macOS (`net.ipv4.ip_local_port_range` defaults to roughly 32768-60999 on
/// Linux, the default on GitHub Actions runners). The kernel never hands a
/// port down here to an unrelated outbound socket on its own -- the only
/// way something else holds one is another explicit bind, i.e. another test
/// binary (within one binary, `SUBSTRATE_TEST_LOCK` above already
/// serializes tests, so there's no same-binary contention to race against).
/// A probe bind -- try it, keep it if it succeeds, move on if it doesn't --
/// is therefore a reliable free-port check in this range. It would not be
/// inside the ephemeral one, where a bind can lose a race to a transient
/// outbound connection that releases the port moments later; that's what
/// made a hardcoded port in that range (`gateway_hostname_e2e.rs`'s old
/// `42_600`) an intermittent CI failure.
const PORT_POOL_START: u16 = 18_000;
const PORT_POOL_END: u16 = 32_768;

static NEXT_PORT_HINT: AtomicU16 = AtomicU16::new(0);

fn probe_bind(port: u16) -> Option<StdTcpListener> {
    StdTcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, port))).ok()
}

/// Reserve `N` distinct free ports below the OS ephemeral range.
///
/// Ports are claimed via TCP probe listeners and kept open in
/// [`PROBE_LISTENERS`] to prevent other test threads from claiming them.
///
/// # Port Allocation Nuance
/// - **Check-then-use window**: Probe listeners hold the reserved ports until
///   [`release_held_ports`] is called immediately prior to substrate daemon /
///   service bind. This minimizes the gap to milliseconds for in-process binds
///   (or seconds on the process-spawn path while child daemons boot), though it
///   is not strictly zero until substrate supports binding port `:0` directly.
/// - **Transport coverage**: Probes are TCP-only. QUIC/UDP listeners reuse the
///   verified-free port number from the pool.
pub fn alloc_ports<const N: usize>() -> [u16; N] {
    let span = PORT_POOL_END - PORT_POOL_START;
    // `NEXT_PORT_HINT` is one static per test *binary*, i.e. per OS process
    // (see this module's own doc comment) -- nextest launches many of these
    // processes at once, and a millisecond-resolution wall-clock seed gives
    // two of them starting in the same millisecond the same seed, so they
    // scan the same port block and race each other's binds. Nanosecond
    // resolution plus the pid (hashed, so its low bits spread across the
    // whole range instead of just nudging the seed by a small integer)
    // decorrelates same-millisecond processes without needing them to talk
    // to each other.
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let pid_hash = (std::process::id() as u128).wrapping_mul(2_654_435_761);
    let seed = (nanos.wrapping_add(pid_hash) % (span as u128)) as u16;
    let _ = NEXT_PORT_HINT.compare_exchange(0, seed, Ordering::Relaxed, Ordering::Relaxed);
    loop {
        let block_size = N as u16;
        let offset = NEXT_PORT_HINT.fetch_add(block_size, Ordering::Relaxed) % span;
        let start = PORT_POOL_START + offset;
        if start as u32 + block_size as u32 > PORT_POOL_END as u32 {
            continue; // wrapped mid-block; the next fetch_add tries elsewhere
        }

        let mut listeners = Vec::with_capacity(N);
        let mut all_free = true;
        for port in start..start + block_size {
            match probe_bind(port) {
                Some(listener) => listeners.push(listener),
                None => {
                    all_free = false;
                    break;
                }
            }
        }
        if !all_free {
            continue;
        }

        let ports: Vec<u16> =
            listeners.iter().map(|l| l.local_addr().expect("bound listener").port()).collect();
        PROBE_LISTENERS.lock().expect("probe listener registry").append(&mut listeners);
        return ports.try_into().expect("exactly N ports collected");
    }
}

static PROBE_LISTENERS: StdMutex<Vec<StdTcpListener>> = StdMutex::new(Vec::new());

/// Release any held probe listeners for the specified port numbers so the
/// service can bind them.
pub fn release_held_ports(ports: &[u16]) {
    PROBE_LISTENERS.lock().expect("probe listener registry").retain(|l| {
        if let Ok(addr) = l.local_addr() { !ports.contains(&addr.port()) } else { false }
    });
}

/// Re-probe and hold listeners for the specified port numbers so other tests
/// running concurrently cannot claim them between a teardown and a reboot.
pub fn rehold_ports(ports: &[u16]) {
    let mut listeners = Vec::with_capacity(ports.len());
    for &port in ports {
        let start = std::time::Instant::now();
        while start.elapsed() < Duration::from_secs(5) {
            if let Some(l) = probe_bind(port) {
                listeners.push(l);
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    PROBE_LISTENERS.lock().expect("probe listener registry").extend(listeners);
}

pub struct SubstrateTestContext {
    #[allow(dead_code)]
    config: SubstrateConfig,
    pub substrate_client: SyneroymClient,
    pub node_did: String,
    #[allow(dead_code)]
    pub registry_url: String,
    #[allow(dead_code)]
    pub substrate_mechanisms: Vec<EndpointMechanism>,
    /// The DID that owns this substrate (an unowned
    /// substrate now fails closed, so every harness must own its own
    /// node). Exposed for tests that build an extra client of their own.
    #[allow(dead_code)]
    pub owner_did: String,
    #[allow(dead_code)]
    pub owner: Identity,
    shutdown_tx: Sender<()>,
    substrate_handle: JoinHandle<()>,
    #[allow(dead_code)]
    temp_dir: TempDir,
    _lock_guard: MutexGuard<'static, ()>,
}

impl SubstrateTestContext {
    pub async fn setup(iroh_port: u16, registry_port: u16, gateway_port: u16) -> Self {
        Self::setup_with(iroh_port, registry_port, gateway_port, |_| {}).await
    }

    /// [`Self::setup`], plus a hook to mutate the `SubstrateConfig` before
    /// the substrate boots -- e.g. setting `roles.app_sandbox` to
    /// exercise a non-default `AppSandboxRole` knob (such as
    /// `max_concurrent_guest_http_per_service`). Additive: `setup` above is
    /// unchanged for its existing callers.
    pub async fn setup_with(
        iroh_port: u16,
        registry_port: u16,
        gateway_port: u16,
        configure: impl FnOnce(&mut SubstrateConfig),
    ) -> Self {
        use syneroym_core::config::{CoordinatorIrohConfig, CoordinatorRole, ServiceRegistryRole};

        let lock_guard = SUBSTRATE_TEST_LOCK.lock().await;

        // The iroh coordinator's QUIC listener defaults to a fixed port
        // (`0.0.0.0:7965`). The caller only allocates the HTTP/registry/gateway
        // ports, so left at the default every substrate test process binds the
        // same QUIC port -- fine while `cargo test` runs one test binary at a
        // time, an `AddrInUse` the moment a runner (nextest) runs two
        // concurrently. Allocate it here alongside the rest.
        let [quic_port] = alloc_ports::<1>();

        let temp_dir = tempfile::tempdir().expect("Failed to create temp dir");
        let base_path = temp_dir.path();
        let mut config = SubstrateConfig {
            app_local_data_dir: base_path.join("data"),
            app_data_dir: base_path.join("user_data"),
            app_cache_dir: base_path.join("cache"),
            app_log_dir: base_path.join("logs"),
            profile: "full".to_string(),
            ..SubstrateConfig::default()
        };
        config.resolve_paths();
        config.logging.target = LogTarget::Stdout;

        config.roles.coordinator = Some(CoordinatorRole {
            iroh: Some(CoordinatorIrohConfig {
                enable_relay: true,
                http_bind_address: format!("127.0.0.1:{iroh_port}"),
                quic_bind_address: format!("127.0.0.1:{quic_port}"),
                info_http_bind_address: Some("127.0.0.1:0".to_string()),
                ..Default::default()
            }),
            ..Default::default()
        });
        config.roles.community_registry = Some(ServiceRegistryRole {
            http_bind_address: format!("127.0.0.1:{registry_port}"),
            ..Default::default()
        });
        let registry_url = format!("http://127.0.0.1:{registry_port}");
        config.substrate.registry_url = Some(registry_url.clone());
        config.substrate.enable_bep0044_dht = false;
        config.parent_coordinator.iroh.url = Some(format!("http://127.0.0.1:{iroh_port}"));
        config.roles.client_gateway =
            Some(ClientGatewayRole { http_port: gateway_port, ..Default::default() });
        config.roles.auth = Some(syneroym_core::config::AuthRole::default());

        let owner = Identity::generate().expect("owner identity");
        let owner_did = substrate::derive_did_key(&owner.public_key());
        config.iam.admin_ucan_root = Some(owner_did.clone());

        configure(&mut config);

        let substrate_identity_state =
            identity::setup_substrate_identity(&config.identity, &config.app_data_dir)
                .expect("Failed to setup identity");
        let substrate_service_id = substrate_identity_state.did.clone();

        let (shutdown_tx, mut shutdown_rx) = mpsc::channel::<()>(1);
        release_held_ports(&[iroh_port, registry_port, gateway_port, quic_port]);
        let runtime =
            syneroym_substrate::init(config.clone()).await.expect("Failed to initialize runtime");

        let config_clone = config.clone();
        let substrate_handle = tokio::spawn(async move {
            syneroym_substrate::run_with_signal(config_clone, runtime, async {
                let _ = shutdown_rx.recv().await;
            })
            .await
            .expect("Substrate failed to run");
        });

        let owner_clone = Identity::from_bytes(&owner.to_bytes());
        let mut substrate_client = SyneroymClient::new_with_identity(
            substrate_service_id.clone(),
            registry_url.clone(),
            owner,
        )
        .with_registry_dht(false);
        substrate_client
            .wait_for_ready(Duration::from_secs(30))
            .await
            .expect("Substrate did not become available in time");

        let substrate_info =
            substrate_client.lookup().await.expect("Failed to lookup substrate info from registry");
        let substrate_mechanisms = substrate_info.info.mechanisms;

        Self {
            config,
            substrate_client,
            node_did: substrate_service_id.clone(),
            registry_url,
            substrate_mechanisms,
            owner_did,
            owner: owner_clone,
            shutdown_tx,
            substrate_handle,
            temp_dir,
            _lock_guard: lock_guard,
        }
    }

    pub async fn teardown(mut self) {
        let _ = self.substrate_client.shutdown().await;
        let _ = self.shutdown_tx.send(()).await;
        let _ = time::timeout(Duration::from_secs(20), self.substrate_handle)
            .await
            .map_err(|_| eprintln!("[teardown] substrate_handle join TIMED OUT"));
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}

/// Writes a pre-issued controller agreement and node identity key into
/// `<dir>/user_data`, making the node boot in the `Verified` state without
/// relying on config-level `admin_ucan_root`.
pub fn write_claim(dir: &std::path::Path, controller: &Identity) -> Identity {
    let data = dir.join("user_data");
    std::fs::create_dir_all(&data).expect("create user_data");

    let node_key = Identity::generate().expect("node identity");
    node_key
        .save_to_path(data.join(syneroym_core::config::DEFAULT_SUBSTRATE_KEY_FILE))
        .expect("save node key");
    let agreement =
        syneroym_identity::substrate::ControllerAgreement::issue(&node_key, controller, None)
            .expect("issue agreement");
    std::fs::write(
        data.join(syneroym_core::config::DEFAULT_CONTROLLER_AGREEMENT_FILE),
        serde_json::to_string(&agreement).expect("serialize agreement"),
    )
    .expect("write agreement.json");
    node_key
}

/// Generates a self-signed certificate for testing TLS.
pub fn generate_self_signed_cert(
    cert_path: &std::path::Path,
    key_path: &std::path::Path,
    common_name: &str,
) {
    let status = std::process::Command::new("openssl")
        .args([
            "req",
            "-x509",
            "-newkey",
            "rsa:2048",
            "-nodes",
            "-keyout",
            key_path.to_str().expect("valid key path"),
            "-out",
            cert_path.to_str().expect("valid cert path"),
            "-days",
            "1",
            "-subj",
            &format!("/CN=127.0.0.1/OU={common_name}"),
            "-addext",
            "basicConstraints = critical,CA:FALSE",
            "-addext",
            "extendedKeyUsage = serverAuth",
            "-addext",
            "subjectAltName = IP:127.0.0.1",
        ])
        .status()
        .expect("Failed to execute openssl");
    assert!(status.success(), "openssl command failed");
}
