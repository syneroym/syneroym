#![allow(
    clippy::cognitive_complexity,
    unsafe_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    dead_code
)]
//! End-to-end test (ADR-0014): a real `SyneroymClient` opens a
//! direct raw QUIC stream against a deployed WASM service's registered
//! stream protocol -- proving the initiator doesn't need to be another
//! WASM-hosted service (`SyneroymClient::connection()` is already exposed
//! today; no new client-side plumbing was needed, unlike the push
//! `subscribe` path). Covers both directions plus the unregistered-protocol
//! failure/security case.

use std::time::Duration;

use rustls::crypto::aws_lc_rs;
use syneroym_core::test_constants;
use syneroym_identity::{Identity, substrate};
use syneroym_router::{RoutePreamble, RouteProtocol, RouteTransport};
use syneroym_rpc::framing;
use syneroym_sdk::{SyneroymClient, TransportConnection};
use tokio::time;

mod common;
use common::SubstrateTestContext;

const PROTOCOL: &str = "file-transfer";
const TEST_DRIVER_INTERFACE: &str = test_constants::STREAM_TEST_DRIVER_INTERFACE;

/// Opens a raw bidirectional QUIC stream against `service_id`'s registered
/// `protocol`, writes the preamble + one framed initial payload, and
/// returns the split (send, recv) halves for the caller to drive the
/// unframed chunk transfer per ADR-0014.
async fn open_stream(
    conn: &TransportConnection,
    service_id: &str,
    protocol: &str,
    dir: &str,
    initial_payload: &[u8],
) -> (iroh::endpoint::SendStream, iroh::endpoint::RecvStream) {
    let TransportConnection::Iroh { conn, .. } = conn;
    let (mut send, recv) = conn.open_bi().await.expect("open_bi failed");

    let preamble = RoutePreamble {
        transport: RouteTransport::Raw,
        protocol: RouteProtocol::Raw,
        interface: protocol.to_string(),
        service_id: service_id.to_string(),
        enc: None,
        epk: None,
        pubkey: None,
        ts: None,
        sig: None,
        delegation: None,
        ucan: None,
        on_behalf: None,
        dir: dir.parse().ok(),
    };
    send.write_all(preamble.to_preamble_line().as_bytes()).await.expect("write preamble failed");
    framing::write_frame(&mut send, initial_payload).await.expect("write initial frame failed");

    (send, recv)
}

#[tokio::test]
async fn test_real_client_opens_direct_stream_both_directions() {
    let _ = aws_lc_rs::default_provider().install_default();

    let Ok(wasm_bytes) = std::fs::read(test_constants::stream_test_wasm_path()) else {
        eprintln!(
            "Skipping test_real_client_opens_direct_stream_both_directions: stream-test WASM \
             artifact not found (run `cargo build --target wasm32-wasip2 --release` in \
             test-components/stream-test)"
        );
        return;
    };

    let [iroh_port, registry_port, gateway_port] = common::alloc_ports::<3>();
    let ctx = SubstrateTestContext::setup(iroh_port, registry_port, gateway_port).await;

    let app_identity = Identity::generate().unwrap();
    let app_service_id = substrate::derive_did_key(&app_identity.public_key());

    // The fixture's `init()` touches `data-layer` (creates the `uploads`
    // collection), and this test's substrate instance runs with the
    // default `storage.encryption = true` -- a KEK must be injected before
    // any data-layer-using component can be deployed, or `init()` traps.
    ctx.substrate_client.inject_kek("11".repeat(32)).await.expect("inject_kek failed");

    ctx.substrate_client
        .deploy_svc_wasm(
            app_service_id.clone(),
            vec![TEST_DRIVER_INTERFACE.to_string()],
            wasm_bytes,
            syneroym_sdk::Publication::Private,
            None,
        )
        .await
        .expect("deploy_svc_wasm failed");

    // `register-stream-protocol` runs from the fixture's own `init()`
    // lifecycle hook during deploy; give it a moment to land before the
    // first raw stream request (mirrors messaging_client_e2e.rs's own
    // readiness pattern).
    time::sleep(Duration::from_millis(200)).await;

    let mut peer = SyneroymClient::new_with_mechanisms(
        app_service_id.clone(),
        ctx.substrate_mechanisms.clone(),
    )
    .with_host(&ctx.node_did)
    .with_registry_dht(false);
    peer.connect().await.expect("peer failed to connect");
    let conn = peer.connection().expect("peer has no live connection");

    // --- Download direction ---
    let request_data = b"e2e-download-request";
    let (mut send, mut recv) =
        open_stream(&conn, &app_service_id, PROTOCOL, "download", request_data).await;
    send.finish().expect("finish send for download request");

    let downloaded = time::timeout(Duration::from_secs(10), recv.read_to_end(1024 * 1024))
        .await
        .expect("download timed out")
        .expect("download read failed");

    let expected_download =
        format!("stream-test:unknown-peer:{}", String::from_utf8_lossy(request_data)).into_bytes();
    assert_eq!(downloaded, expected_download);

    // --- Upload direction ---
    let upload_metadata = b"e2e-upload-metadata";
    let upload_content = b"content pushed over a real QUIC stream end to end".to_vec();
    let (mut send, _recv) =
        open_stream(&conn, &app_service_id, PROTOCOL, "upload", upload_metadata).await;
    send.write_all(&upload_content).await.expect("upload write failed");
    send.finish().expect("finish send for upload");

    let deadline = time::Instant::now() + Duration::from_secs(10);
    let mut stored = String::new();
    while time::Instant::now() < deadline {
        let response = time::timeout(
            Duration::from_secs(5),
            peer.request(TEST_DRIVER_INTERFACE, "get-uploaded-content", serde_json::json!([])),
        )
        .await
        .expect("get-uploaded-content request timed out")
        .expect("get-uploaded-content request failed");
        stored = response.result.as_str().unwrap_or_default().to_string();
        if !stored.is_empty() {
            break;
        }
        time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(stored, String::from_utf8(upload_content).unwrap());

    let _ = peer.shutdown().await;
    ctx.teardown().await;
}

/// The failure/security case: "Peer opens a stream against an
/// unregistered protocol namespace -> host rejects the stream cleanly; no
/// panic, no hang." Deploys a plain TCP-typed service (gets the same
/// `EndpointRegistry` wiring as any deployed service, but no
/// `register-stream-protocol` call is ever made against it), then attempts
/// a raw stream against a protocol name nobody registered.
#[tokio::test]
async fn test_unregistered_stream_protocol_rejected_cleanly() {
    let _ = aws_lc_rs::default_provider().install_default();

    let [iroh_port, registry_port, gateway_port] = common::alloc_ports::<3>();
    let ctx = SubstrateTestContext::setup(iroh_port, registry_port, gateway_port).await;

    let app_identity = Identity::generate().unwrap();
    let app_service_id = substrate::derive_did_key(&app_identity.public_key());
    ctx.substrate_client
        .deploy_svc_tcp(
            app_service_id.clone(),
            vec![syneroym_sdk::NetworkEndpoint {
                interface_name: "default".to_string(),
                host: "localhost".to_string(),
                port: 30199,
            }],
            syneroym_sdk::Publication::Private,
            None,
        )
        .await
        .expect("deploy_svc_tcp failed");

    let mut peer = SyneroymClient::new_with_mechanisms(
        app_service_id.clone(),
        ctx.substrate_mechanisms.clone(),
    )
    .with_host(&ctx.node_did)
    .with_registry_dht(false);
    peer.connect().await.expect("peer failed to connect");
    let conn = peer.connection().expect("peer has no live connection");

    let (mut send, mut recv) =
        open_stream(&conn, &app_service_id, "never-registered-protocol", "download", b"req").await;
    send.finish().expect("finish send");

    // The host either closes the stream immediately or errors out of the
    // registry-miss fallback path; either way this must resolve well within
    // a generous timeout, not hang.
    let outcome = time::timeout(Duration::from_secs(10), recv.read_to_end(1024 * 1024)).await;
    assert!(outcome.is_ok(), "unregistered-protocol stream must not hang the peer");
    let buf = outcome.unwrap().unwrap_or_default();
    assert_eq!(
        buf,
        b"unknown_interface\n",
        "an unregistered protocol must yield the unknown_interface refusal line, got: {:?}",
        String::from_utf8_lossy(&buf)
    );

    let _ = peer.shutdown().await;
    ctx.teardown().await;
}
