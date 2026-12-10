use super::helpers::*;

/// `syneroym:invocation/service-id` names the service the guest runs as.
/// Both builds must answer the fixture's own id: the id is a fact of the
/// node, not of the caller.
#[tokio::test]
async fn both_builds_answer_the_same_service_id() {
    let h = harness().await;
    let req = json!({ "op": "service-id" }).to_string();

    let wasm = h.wasm.run_with_caller(&req, caller()).await.unwrap();
    let native = h.native.run_with_caller(&req, caller()).await.unwrap();
    assert_eq!(wasm, native, "service-id must match across builds");

    let parsed: Value = serde_json::from_str(&wasm).unwrap();
    assert_eq!(parsed, json!({ "ok": { "service_id": SERVICE_ID } }));
}
