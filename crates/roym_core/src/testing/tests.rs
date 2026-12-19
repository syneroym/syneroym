use serde_json::json;
use syneroym_app_host::{
    AppDataLayer, AppProxy,
    types::{
        data_layer::{QueryOptions, RecordWriteValue},
        proxy::{CallRequest, CallTarget, ProxyError},
    },
};

use super::{HostCallKind, TestHost, data_layer::matches_filter};

fn request(n: usize) -> CallRequest {
    CallRequest {
        target: CallTarget::Dependency("membership".to_string()),
        interface: "iface".to_string(),
        method: "invoke".to_string(),
        params: json!({ "method": format!("membership.m{n}"), "params": {} }).to_string(),
        options: None,
    }
}

#[tokio::test]
async fn call_all_runs_calls_in_order_and_records_the_batch_shape() {
    let host = TestHost::default();
    for n in 0..3usize {
        host.on_call("membership", &format!("membership.m{n}"), move |_| {
            Ok(json!({ "result": n }).to_string())
        });
    }
    let results = host.call_all(vec![request(0), request(1), request(2)]).await.unwrap();
    let vals: Vec<serde_json::Value> = results
        .into_iter()
        .map(|r| {
            let value: serde_json::Value = serde_json::from_str(&r.unwrap()).unwrap();
            value["result"].clone()
        })
        .collect();
    assert_eq!(vals, vec![json!(0), json!(1), json!(2)]);
    let log = host.call_log();
    assert_eq!(log.len(), 1);
    assert_eq!(log[0].kind, HostCallKind::Batch(3));
    assert_eq!(log[0].calls.len(), 3);
    assert_eq!(host.last_call().unwrap().params, request(2).params);

    host.call(
        CallTarget::Dependency("membership".to_string()),
        "iface".to_string(),
        "invoke".to_string(),
        request(1).params,
        None,
    )
    .await
    .unwrap();
    let log = host.call_log();
    assert_eq!(log.len(), 2);
    assert_eq!(log[1].kind, HostCallKind::Single);
}

#[tokio::test]
async fn fail_call_all_fails_the_next_batch_only() {
    let host = TestHost::default();
    host.on_call("membership", "membership.m0", |_| Ok(json!({ "result": 0 }).to_string()));
    host.fail_call_all(ProxyError::Internal("call-all busy: no wait time left".to_string()));
    let err = host.call_all(vec![request(0), request(0)]).await.unwrap_err();
    assert!(matches!(err, ProxyError::Internal(ref s) if s.contains("call-all busy")));
    let ok = host.call_all(vec![request(0)]).await.unwrap();
    assert_eq!(ok.len(), 1);
    assert!(ok[0].is_ok());
}

#[tokio::test]
async fn create_refuses_a_row_id_repeated_inside_one_call() {
    let host = TestHost::default();
    let row = |id: &str| RecordWriteValue { id: id.to_string(), payload: b"{}".to_vec() };
    let clash =
        AppDataLayer::create(&host, "c".to_string(), vec![row("a"), row("a")]).await.unwrap();
    assert_eq!(clash.as_deref(), Some("a"));

    // Neither row was written, so the next single write of the same id wins.
    assert!(AppDataLayer::create(&host, "c".to_string(), vec![row("a")]).await.unwrap().is_none());
}

#[test]
fn matches_filter_supports_gte_and_lte() {
    let payload = serde_json::to_vec(&json!({
        "recorded_at_secs": 100,
        "name": "alice"
    }))
    .unwrap();

    let f_gte_match = json!({"recorded_at_secs": {"$gte": 100}});
    assert!(matches_filter(&payload, &f_gte_match));

    let f_gte_match_lower = json!({"recorded_at_secs": {"$gte": 99}});
    assert!(matches_filter(&payload, &f_gte_match_lower));

    let f_gte_no_match = json!({"recorded_at_secs": {"$gte": 101}});
    assert!(!matches_filter(&payload, &f_gte_no_match));

    let f_lte_match = json!({"recorded_at_secs": {"$lte": 100}});
    assert!(matches_filter(&payload, &f_lte_match));

    let f_lte_match_higher = json!({"recorded_at_secs": {"$lte": 101}});
    assert!(matches_filter(&payload, &f_lte_match_higher));

    let f_lte_no_match = json!({"recorded_at_secs": {"$lte": 99}});
    assert!(!matches_filter(&payload, &f_lte_no_match));

    let f_range = json!({
        "recorded_at_secs": {
            "$gte": 100,
            "$lte": 100
        }
    });
    assert!(matches_filter(&payload, &f_range));
}

#[tokio::test]
async fn test_host_records_reads_for_get_and_query() {
    let host = TestHost::default();
    host.put(
        "records".to_string(),
        RecordWriteValue {
            id: "rec_1".to_string(),
            payload: serde_json::to_vec(&json!({"foo": "bar"})).unwrap(),
        },
    )
    .await
    .unwrap();

    let got = host.get("records".to_string(), "rec_1".to_string()).await.unwrap();
    assert!(got.is_some());

    let q = host
        .query(
            "records".to_string(),
            QueryOptions {
                filter: Some(json!({"foo": "bar"}).to_string()),
                limit: Some(10),
                cursor: None,
            },
        )
        .await
        .unwrap();
    assert_eq!(q.records.len(), 1);

    let reads = host.reads();
    assert_eq!(reads.len(), 2);
    assert_eq!(reads[0], ("records".to_string(), "rec_1".to_string()));
    assert_eq!(reads[1], ("records".to_string(), json!({"foo": "bar"}).to_string()));
}

#[tokio::test]
async fn the_test_host_reports_the_service_id_it_was_given() {
    let host = TestHost::default();
    assert_eq!(crate::admit::service_id(&host).await, "");

    host.set_service_id("did:key:zOwnService");
    assert_eq!(crate::admit::service_id(&host).await, "did:key:zOwnService");
}

#[tokio::test]
async fn the_test_host_reports_the_delivery_it_was_given() {
    use syneroym_app_host::types::{
        invocation::{CallerOrigin, DeliveryInfo},
        proxy::CallTarget,
        queued::{CallStatus, QueueOptions, QueuedState, ReceiverMailbox, Rejection},
    };

    let host = TestHost::default();
    assert!(crate::admit::delivery(&host).await.is_none());

    host.set_delivery(Some(DeliveryInfo {
        mailbox: "did:key:zMailbox".to_string(),
        stored_at_secs: 1_700_000_000,
    }));
    let delivery = crate::admit::delivery(&host).await.expect("the set delivery");
    assert_eq!(delivery.mailbox, "did:key:zMailbox");
    assert_eq!(delivery.stored_at_secs, 1_700_000_000);

    host.set_caller_origin(CallerOrigin::Internal);
    assert_eq!(
        crate::admit::caller(&host).await,
        crate::admit::Caller::Internal,
        "the delivery fact does not change the caller"
    );

    {
        use syneroym_app_host::AppQueued;
        host.enqueue_tracked(
            CallTarget::Service("did:key:zIssuer".to_string()),
            "obligation".to_string(),
            "demand".to_string(),
            "{}".to_string(),
            None,
            QueueOptions { deposit_first: true, retry_until_secs: Some(60) },
        )
        .await
        .unwrap();
    }
    let recorded = host.tracked_calls();
    assert_eq!(recorded.len(), 1);
    assert!(recorded[0].queue.deposit_first);
    assert_eq!(recorded[0].queue.retry_until_secs, Some(60));

    let status = CallStatus {
        state: QueuedState::Rejected(Rejection { code: "call_failed".to_string(), signed: false }),
        receiver_mailbox: ReceiverMailbox::NoMailbox,
        deposit_proofs: vec!["{}".to_string()],
    };
    host.set_queued_status("key-1", Some(status));
    {
        use syneroym_app_host::AppQueued;
        let read = host.queued_status("key-1".to_string()).await.unwrap().unwrap();
        assert!(matches!(read.state, QueuedState::Rejected(r) if r.code == "call_failed"));
        assert!(matches!(read.receiver_mailbox, ReceiverMailbox::NoMailbox));
        assert_eq!(read.deposit_proofs, vec!["{}".to_string()]);
        assert!(host.queued_status("key-2".to_string()).await.unwrap().is_none());
    }
}

#[tokio::test]
async fn the_test_host_returns_the_deposit_proof_check_it_was_given() {
    use syneroym_app_host::{
        AppDepositProofs,
        types::deposit_proofs::{CheckedDeposit, CheckedFinal, FinalOutcome, KeyStatus},
    };

    let host = TestHost::default();
    assert_eq!(
        host.check_deposit_proof("{}".to_string(), "obligation".to_string()).await.unwrap_err(),
        "proof-invalid"
    );

    host.set_deposit_proof_check(|proof, iface| {
        if proof == "good" && iface == "obligation" {
            Ok(CheckedDeposit {
                destination: "did:key:zDest".to_string(),
                sender: "did:key:zSender".to_string(),
                mailbox: "did:key:zMbox".to_string(),
                stored_at_secs: 1_700_000_010,
                sent_at_secs: 1_700_000_000,
                request: "{}".to_string(),
                sender_key_status: KeyStatus::Good,
                final_receipt: Some(CheckedFinal {
                    outcome: FinalOutcome::Delivered,
                    at_secs: 1_700_000_020,
                    key_status: KeyStatus::Good,
                }),
            })
        } else {
            Err("wrong-call".to_string())
        }
    });

    let ok = host.check_deposit_proof("good".to_string(), "obligation".to_string()).await.unwrap();
    assert_eq!(ok.destination, "did:key:zDest");
    assert_eq!(ok.stored_at_secs, 1_700_000_010);
    assert!(matches!(ok.sender_key_status, KeyStatus::Good));
    assert!(matches!(
        ok.final_receipt,
        Some(CheckedFinal { outcome: FinalOutcome::Delivered, at_secs: 1_700_000_020, .. })
    ));
    assert_eq!(
        host.check_deposit_proof("bad".to_string(), "obligation".to_string()).await.unwrap_err(),
        "wrong-call"
    );
}
