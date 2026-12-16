use serde_json::json;
use syneroym_roym_core::services;

use super::{fixtures::*, helpers::*};

#[tokio::test]
async fn membership_changes_reads_only_from_a_local_caller_parity() {
    let h = harness().await;
    let settings = json!({
        "name": "Guild",
        "rules": "r",
        "area": [],
        "categories": ["plumbing"],
        "support_contact": "s@example.org",
        "dispute_path": "d",
    });
    let (sw, sn) =
        h.local_invoke(services::MEMBERSHIP, &env("membership.set-settings", settings)).await;
    assert!(sw["result"].is_object(), "wasm settings: {sw}");
    assert!(sn["result"].is_object(), "native settings: {sn}");

    let (ww, wn) = h
        .wire_invoke_as(
            services::MEMBERSHIP,
            &env("membership.changes", json!({ "since_secs": 0 })),
            caller(),
        )
        .await;
    assert_eq!(ww["error"]["code"], -32013, "wasm wire changes: {ww}");
    assert_eq!(wn["error"]["code"], -32013, "native wire changes: {wn}");

    let (lw, ln) = h
        .local_invoke(services::MEMBERSHIP, &env("membership.changes", json!({ "since_secs": 0 })))
        .await;
    assert!(lw["result"]["members"].is_array(), "wasm local changes: {lw}");
    assert!(ln["result"]["members"].is_array(), "native local changes: {ln}");
}
