use syneroym_rpc::{QueuedState, QueuedStatus, ReceiverMailbox};

use super::helpers::*;

/// The tracked-call surface of both builds: the same `enqueue` options reach
/// the proxy, and both read the same status the proxy answers.
#[tokio::test]
async fn both_builds_queue_and_read_the_same_status() {
    let h = harness().await;

    let cases = [
        QueuedState::Pending,
        QueuedState::Deposited,
        QueuedState::Delivered,
        QueuedState::GivenUp,
        QueuedState::Rejected { code: "call_failed".to_string(), signed: false },
        QueuedState::Rejected { code: "not_eligible".to_string(), signed: true },
    ];
    let mailboxes = [
        ReceiverMailbox::Unknown,
        ReceiverMailbox::NoMailbox,
        ReceiverMailbox::Mailbox("did:key:zMailbox".to_string()),
    ];

    let case_count = cases.len();
    for (n, state) in cases.into_iter().enumerate() {
        let mailbox = mailboxes[n % mailboxes.len()].clone();
        let key = format!("key-{n}");
        h._stub_proxy.statuses.lock().unwrap().insert(
            key.clone(),
            Some(QueuedStatus {
                state,
                receiver_mailbox: mailbox.clone(),
                deposit_proofs: vec!["{}".to_string()],
            }),
        );
        let request = json!({
            "op": "tracked-call",
            "name": "did:key:zIssuer",
            "idempotency_key": key,
            "deposit_first": true,
            "retry_until_secs": 60,
        })
        .to_string();

        let wasm = h.wasm.run(&request).await.unwrap();
        let native = h.native.run(&request).await.unwrap();
        assert_eq!(wasm, native, "a tracked call must match across builds");

        let parsed: Value = serde_json::from_str(&wasm).unwrap();
        assert_eq!(parsed["ok"]["enqueued"], json!(true), "{parsed}");
        assert_eq!(parsed["ok"]["status"]["deposit_proofs"], json!(["{}"]), "{parsed}");
    }

    let recorded = h._stub_proxy.tracked.lock().unwrap().clone();
    assert_eq!(recorded.len(), case_count * 2, "one call per build and case");
    for call in recorded {
        assert!(call.tracked);
        assert!(call.deposit_first);
        assert_eq!(call.retry_until_ms, Some(60_000));
        assert_eq!(call.interface, "syneroym-test:dual-build-fixture/test-driver@0.1.0");
    }
}
