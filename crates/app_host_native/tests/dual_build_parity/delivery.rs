use std::sync::Arc;

use syneroym_rpc::{MailboxDelivery, NativeInvocation, NativeService};
use syneroym_test_dual_build_fixture::native::NativeFixture;

use super::helpers::*;

/// The `delivery` answer of both builds: a wire call carries what the
/// mailbox puller learned, a local call has none even when its caller
/// context does.
#[tokio::test]
async fn both_builds_answer_delivery_the_same() {
    let h = harness().await;
    let req = json!({ "op": "delivery" }).to_string();
    let with_delivery =
        MailboxDelivery { mailbox: "did:key:zMailbox".to_string(), stored_at_secs: 1_700_000_000 };

    let mut local_caller = caller();
    local_caller.delivery = Some(with_delivery.clone());
    let wasm_local = h.wasm.run_with_caller(&req, local_caller.clone()).await.unwrap();
    let native_local = h.native.run_with_caller(&req, local_caller).await.unwrap();
    assert_eq!(wasm_local, native_local, "a local call has no delivery");
    let local: Value = serde_json::from_str(&wasm_local).unwrap();
    assert_eq!(local, json!({ "ok": { "delivery": null } }));

    // A wire call, through a fixture built with `host_for_wire`.
    let wire_fixture = {
        let f = h.native_factory.clone();
        let f_http = h.native_factory.clone();
        Arc::new(NativeFixture::new(
            SERVICE_ID.to_string(),
            move |c| f.host_for_wire(c),
            move |c| f_http.host_for_wire(c),
        ))
    };

    for delivery in [Some(with_delivery.clone()), None] {
        let mut wire_caller = caller();
        wire_caller.delivery = delivery.clone();
        let wasm_wire = {
            let request = JsonRpcRequest {
                jsonrpc: "2.0".to_string(),
                method: "run".to_string(),
                params: json!([req.clone()]),
                id: None,
                idempotency_key: None,
            };
            let result = h
                .wasm_engine
                .execute_wasm_json_from_wire(
                    SERVICE_ID,
                    FIXTURE_INTERFACE,
                    &request,
                    Some(wire_caller.clone()),
                )
                .await
                .unwrap();
            let Value::String(s) = result else { panic!("expected string payload") };
            s
        };
        let native_wire = {
            let inv = NativeInvocation {
                interface: "test-driver".to_string(),
                method: "run".to_string(),
                params: json!([req.clone()]),
                caller: wire_caller,
            };
            let Value::String(s) = wire_fixture.dispatch(inv).await.unwrap().payload else {
                panic!("expected string payload")
            };
            s
        };
        assert_eq!(wasm_wire, native_wire, "a wire delivery must match across builds");
        let parsed: Value = serde_json::from_str(&wasm_wire).unwrap();
        let expected = match delivery {
            Some(delivery) => json!({
                "ok": {
                    "mailbox": delivery.mailbox,
                    "stored_at_secs": delivery.stored_at_secs,
                }
            }),
            None => json!({ "ok": { "delivery": null } }),
        };
        assert_eq!(parsed, expected);
    }
}
