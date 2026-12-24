use serde_json::json;
use syneroym_app_host::types::{
    proxy::{CallTarget, ProxyError},
    queued::{CallStatus, QueuedState, ReceiverMailbox, Rejection},
};
use syneroym_roym_core::{
    clock,
    intent::{IntentKind, IntentStatus},
    method::{catalog::IntentGetOutput, exchange::ExchangeSettings},
    testing::TestHost,
};

use super::{
    super::withdrawals::{MAX_WITHDRAWALS_PER_DRIVE, run_until},
    drive_until, settings_for,
};
use crate::app::{
    SETTINGS, SETTINGS_KEY, ensure_coll,
    published_to::{self, PublishedToRow, PublishedToWithdrawal},
    put_json,
};

fn withdrawn_intent(intent_id: &str) -> IntentGetOutput {
    IntentGetOutput {
        envelope: format!("{{\"intent_id\":\"{intent_id}\"}}"),
        record_id: format!("rec_{intent_id}"),
        intent_id: intent_id.to_string(),
        kind: IntentKind::Want,
        status: IntentStatus::Withdrawn,
        updated_at_secs: 1_000,
    }
}

fn active_intent(intent_id: &str) -> IntentGetOutput {
    IntentGetOutput { status: IntentStatus::Active, ..withdrawn_intent(intent_id) }
}

fn row(intent_id: &str, address: &str, now: u64) -> PublishedToRow {
    PublishedToRow {
        intent_id: intent_id.to_string(),
        address: address.to_string(),
        kind: IntentKind::Want,
        closes_at_secs: Some(now + 86_400),
        record_id: format!("rec_{intent_id}"),
        published_at_secs: now - 10,
        checked_at_secs: 0,
        withdrawn: false,
        done: false,
        withdrawal: None,
    }
}

fn allow_inbox(host: &TestHost) {
    host.on_call("inbox", "inbox.set-allowed", |_| Ok("{}".to_string()));
}

async fn put_row(host: &TestHost, row: &PublishedToRow) {
    published_to::store_row(host, row).await.unwrap();
}

fn answer_withdrawn(host: &TestHost) {
    host.on_call("catalog", "intent.get", |params: String| {
        let v: serde_json::Value = serde_json::from_str(&params).unwrap();
        let intent_id = v["intent_id"].as_str().unwrap_or("int_missing");
        let out = if intent_id.contains("active") {
            active_intent(intent_id)
        } else {
            withdrawn_intent(intent_id)
        };
        Ok(serde_json::to_string(&out).unwrap())
    });
}

fn now_ms(host: &TestHost) -> u64 {
    host.now() * 1_000
}

#[tokio::test]
async fn a_node_with_no_settings_still_sends_a_withdrawal() {
    let host = TestHost::default();
    let real = clock::now_secs();
    host.set_now(real);
    answer_withdrawn(&host);
    allow_inbox(&host);
    put_row(&host, &row("int_w1", "did:key:zExchange", real)).await;
    let deadline = clock::now_ms() as u64 + 3_000;
    let out = drive_until(&host, deadline).await.unwrap();
    assert_eq!(out.rounds, 0);
    assert_eq!(host.tracked_calls().len(), 1);
    let stored = published_to::rows_for_intent(&host, "int_w1").await.unwrap();
    assert_eq!(stored[0].withdrawal.as_ref().map(|w| w.record_id.as_str()), Some("rec_int_w1"));
}

#[tokio::test]
async fn a_failed_feed_read_does_not_stop_the_withdrawal() {
    let host = TestHost::default();
    let real = clock::now_secs();
    host.set_now(real);
    let settings = settings_for(&[("zAddr", "zIssuer")]);
    ensure_coll(&host, SETTINGS, &[]).await.unwrap();
    put_json(&host, SETTINGS, SETTINGS_KEY, &settings).await.unwrap();
    super::failing(&host, "zAddr");
    answer_withdrawn(&host);
    allow_inbox(&host);
    put_row(&host, &row("int_w2", "did:key:zExchange", real)).await;
    let deadline = clock::now_ms() as u64 + 3_000;
    let _ = drive_until(&host, deadline).await;
    assert_eq!(host.tracked_calls().len(), 1);
}

#[tokio::test]
async fn a_failed_withdrawal_step_does_not_stop_the_feed_read() {
    let host = TestHost::default();
    let real = clock::now_secs();
    host.set_now(real);
    let settings = settings_for(&[("zAddr", "zIssuer")]);
    ensure_coll(&host, SETTINGS, &[]).await.unwrap();
    put_json(&host, SETTINGS, SETTINGS_KEY, &settings).await.unwrap();
    super::answering(&host, "zAddr", "zIssuer", Vec::new());
    host.on_call("catalog", "intent.get", |_| Err(ProxyError::Internal("bad row".to_string())));
    allow_inbox(&host);
    put_row(&host, &row("int_w_fail", "did:key:zExchange", real)).await;
    let deadline = clock::now_ms() as u64 + 3_000;
    let out = drive_until(&host, deadline).await.unwrap();
    assert!(!out.again, "a failed withdrawal step does not ask for another drive");
    assert!(
        out.warnings.iter().any(|w| w.contains("bad row")),
        "the error is reported as a warning: {:?}",
        out.warnings
    );
    let feed_calls = host
        .call_log()
        .iter()
        .filter(|call| {
            call.calls.iter().any(|c| matches!(&c.target, CallTarget::Service(a) if a == "zAddr"))
        })
        .count();
    assert_eq!(feed_calls, 1, "the feed read still runs in the same drive");
}

#[tokio::test]
async fn a_fake_two_second_enqueue_exhausts_the_examine_budget_and_stops_before_the_limit() {
    let host = TestHost::default();
    host.set_now(2_000);
    host.set_enqueue_advance_secs(2);
    answer_withdrawn(&host);
    for i in 0..3 {
        put_row(&host, &row(&format!("int_w{i}"), &format!("did:key:zEx{i}"), 2_000)).await;
    }
    let start = now_ms(&host);
    let again = run_until(&host, start + 3_000, &|| now_ms(&host)).await.unwrap();
    assert_eq!(host.tracked_calls().len(), 1);
    assert!(again);
    assert_eq!(host.now(), 2_002);
    for call in host.tracked_calls() {
        let key = call.options.as_ref().and_then(|o| o.idempotency_key.as_ref()).unwrap();
        assert!(key.len() <= 256);
        assert_eq!(call.queue.retry_until_secs, Some(2_000 + 30 * 86_400));
    }
    for call in host.tracked_calls() {
        let params: serde_json::Value = serde_json::from_str(&call.params).unwrap();
        let frames = params.as_array().expect("invoke params are a one-element array");
        assert_eq!(frames.len(), 1);
        let frame: serde_json::Value =
            serde_json::from_str(frames[0].as_str().expect("a frame string")).unwrap();
        assert_eq!(frame["method"], "exchange.publish");
        assert!(frame["params"]["envelope"].as_str().is_some());
    }
    let stored = published_to::rows_for_intent(&host, "int_w0").await.unwrap();
    assert!(stored[0].withdrawal.is_some(), "the withdrawal state is stored before the call");
}

#[tokio::test]
async fn at_most_two_sends_start_per_drive() {
    let host = TestHost::default();
    host.set_now(2_500);
    answer_withdrawn(&host);
    for i in 0..3 {
        put_row(&host, &row(&format!("int_fast{i}"), &format!("did:key:zFast{i}"), 2_500)).await;
    }
    let start = now_ms(&host);
    let again = run_until(&host, start + 3_000, &|| now_ms(&host)).await.unwrap();
    assert_eq!(host.tracked_calls().len(), 2);
    assert!(again);
}

#[tokio::test]
async fn an_own_exchange_withdrawal_runs_in_process_with_no_queued_call() {
    let host = TestHost::default();
    host.set_now(3_000);
    host.set_service_id("did:key:zOwnExchange");
    let settings: ExchangeSettings = serde_json::from_value(json!({
        "name": "Guild", "rules": "r", "area": [], "categories": ["gardening"],
        "support_contact": "s@example.org", "dispute_path": "d",
        "retention_secs": 2_592_000,
        "publication_limits": { "window_secs": 86400, "max_per_window": 20 },
        "policy": { "mode": "open" }, "status_cache_secs": 900
    }))
    .unwrap();
    ensure_coll(&host, SETTINGS, &[]).await.unwrap();
    put_json(&host, SETTINGS, SETTINGS_KEY, &settings).await.unwrap();
    answer_withdrawn(&host);
    put_row(&host, &row("int_own", "did:key:zOwnExchange", 3_000)).await;
    let deadline = now_ms(&host) + 3_000;
    run_until(&host, deadline, &|| now_ms(&host)).await.unwrap();
    assert!(host.tracked_calls().is_empty());
}

#[tokio::test]
async fn an_enqueue_refusal_counts_a_try_and_stops_at_five() {
    let host = TestHost::default();
    host.set_now(4_000);
    answer_withdrawn(&host);
    put_row(&host, &row("int_refuse", "did:key:zExchange", 4_000)).await;
    let mut key = String::new();
    for attempt in 0..5 {
        if attempt == 0 {
            // The first attempt is refused through the known initial key.
            let stored = published_to::rows_for_intent(&host, "int_refuse").await.unwrap();
            assert!(stored[0].withdrawal.is_none());
        } else if key.is_empty() {
            key = published_to::rows_for_intent(&host, "int_refuse").await.unwrap()[0]
                .withdrawal
                .as_ref()
                .unwrap()
                .key
                .clone();
        }
        host.fail_enqueue(if key.is_empty() {
            // compute the same key shape through the public sha helper
            let digest = syneroym_roym_core::image::sha256_hex(
                "did:key:zExchange|rec_int_refuse|0".as_bytes(),
            );
            format!("wd:0:{digest}")
        } else {
            key.clone()
        });
        let deadline = now_ms(&host) + 3_000;
        run_until(&host, deadline, &|| now_ms(&host)).await.unwrap();
    }
    let stored = published_to::rows_for_intent(&host, "int_refuse").await.unwrap();
    let withdrawal = stored[0].withdrawal.as_ref().expect("withdrawal state");
    assert!(withdrawal.stopped);
    assert_eq!(withdrawal.tries, 5);
    assert!(
        published_to::rows_for_intent(&host, "int_refuse").await.unwrap()[0].withdrawal.is_some()
    );
}

#[tokio::test]
async fn status_none_reenqueues_the_same_key() {
    let host = TestHost::default();
    host.set_now(5_000);
    answer_withdrawn(&host);
    let mut r = row("int_none", "did:key:zExchange", 5_000);
    let key = "wd:0:abcdef";
    r.withdrawal = Some(PublishedToWithdrawal {
        record_id: "rec_int_none".to_string(),
        key: key.to_string(),
        queued_at_secs: 5_000,
        tries: 0,
        stopped: false,
    });
    put_row(&host, &r).await;
    let deadline = now_ms(&host) + 3_000;
    run_until(&host, deadline, &|| now_ms(&host)).await.unwrap();
    let calls = host.tracked_calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].options.as_ref().and_then(|o| o.idempotency_key.as_deref()), Some(key));
}

#[tokio::test]
async fn delivered_marks_the_row_withdrawn_and_rejected_makes_a_new_key() {
    let host = TestHost::default();
    host.set_now(6_000);
    answer_withdrawn(&host);
    let mut r = row("int_del", "did:key:zExchange", 6_000);
    let key = "wd:0:del";
    r.withdrawal = Some(PublishedToWithdrawal {
        record_id: "rec_int_del".to_string(),
        key: key.to_string(),
        queued_at_secs: 6_000,
        tries: 0,
        stopped: false,
    });
    put_row(&host, &r).await;
    host.set_queued_status(
        key,
        Some(CallStatus {
            state: QueuedState::Delivered,
            receiver_mailbox: ReceiverMailbox::NoMailbox,
            deposit_proofs: Vec::new(),
        }),
    );
    let deadline = now_ms(&host) + 3_000;
    run_until(&host, deadline, &|| now_ms(&host)).await.unwrap();
    let stored = published_to::rows_for_intent(&host, "int_del").await.unwrap();
    assert!(stored[0].withdrawn);
    assert!(stored[0].withdrawal.is_none());

    let mut r2 = row("int_rej", "did:key:zExchange", 6_000);
    let key2 = "wd:0:rej";
    r2.withdrawal = Some(PublishedToWithdrawal {
        record_id: "rec_int_rej".to_string(),
        key: key2.to_string(),
        queued_at_secs: 6_000,
        tries: 0,
        stopped: false,
    });
    put_row(&host, &r2).await;
    host.set_queued_status(
        key2,
        Some(CallStatus {
            state: QueuedState::Rejected(Rejection { code: "no".to_string(), signed: false }),
            receiver_mailbox: ReceiverMailbox::NoMailbox,
            deposit_proofs: Vec::new(),
        }),
    );
    let deadline = now_ms(&host) + 3_000;
    run_until(&host, deadline, &|| now_ms(&host)).await.unwrap();
    let stored = published_to::rows_for_intent(&host, "int_rej").await.unwrap();
    let w = stored[0].withdrawal.as_ref().unwrap();
    assert_eq!(w.tries, 1);
    assert_ne!(w.key, key2);
    assert!(w.key.starts_with("wd:1:"));
}

#[tokio::test]
async fn a_hundred_active_rows_and_one_withdrawn_want_sends_only_that_want() {
    let host = TestHost::default();
    host.set_now(7_000);
    answer_withdrawn(&host);
    for i in 0..100 {
        put_row(&host, &row(&format!("int_active_{i}"), &format!("did:key:zEx{i}"), 7_000)).await;
    }
    put_row(&host, &row("int_closed_want", "did:key:zExClosed", 7_000)).await;
    for _ in 0..4 {
        let deadline = now_ms(&host) + 3_000;
        let _ = run_until(&host, deadline, &|| now_ms(&host)).await.unwrap();
    }
    assert_eq!(host.tracked_calls().len(), 1);
    let call = &host.tracked_calls()[0];
    assert!(matches!(&call.target, CallTarget::Service(a) if a == "did:key:zExClosed"));
}

#[tokio::test]
async fn at_most_twenty_rows_are_worked_per_drive_and_again_is_set_past_the_cap() {
    let host = TestHost::default();
    host.set_now(8_000);
    answer_withdrawn(&host);
    for i in 0..25 {
        let mut r = row(&format!("int_cap_{i:02}"), &format!("did:key:zEx{i}"), 8_000);
        r.withdrawal = Some(PublishedToWithdrawal {
            record_id: format!("rec_int_cap_{i:02}"),
            key: format!("wd:0:k{i}"),
            queued_at_secs: 8_000,
            tries: 0,
            stopped: false,
        });
        put_row(&host, &r).await;
        host.set_queued_status(
            format!("wd:0:k{i}"),
            Some(CallStatus {
                state: QueuedState::Pending,
                receiver_mailbox: ReceiverMailbox::NoMailbox,
                deposit_proofs: Vec::new(),
            }),
        );
    }
    let deadline = now_ms(&host) + 3_000;
    let again = run_until(&host, deadline, &|| now_ms(&host)).await.unwrap();
    assert!(again);
    const { assert!(MAX_WITHDRAWALS_PER_DRIVE == 20) };
    assert!(host.tracked_calls().is_empty());
}

#[tokio::test]
async fn keys_fit_the_host_limit_for_a_long_address() {
    let host = TestHost::default();
    host.set_now(9_000);
    answer_withdrawn(&host);
    let long_address = "d".repeat(256);
    put_row(&host, &row("int_long", &long_address, 9_000)).await;
    let deadline = now_ms(&host) + 3_000;
    run_until(&host, deadline, &|| now_ms(&host)).await.unwrap();
    let call = &host.tracked_calls()[0];
    let key = call.options.as_ref().and_then(|o| o.idempotency_key.as_ref()).unwrap();
    assert!(key.len() <= 256, "key length {}", key.len());
}

#[tokio::test]
async fn a_stopped_row_is_skipped_and_a_closed_stopped_row_becomes_done() {
    let host = TestHost::default();
    let now = 10_000u64;
    host.set_now(now);
    answer_withdrawn(&host);
    let mut live = row("int_stopped_live", "did:key:zExchange", now);
    live.withdrawal = Some(PublishedToWithdrawal {
        record_id: "rec_int_stopped_live".to_string(),
        key: "wd:4:k".to_string(),
        queued_at_secs: now,
        tries: 5,
        stopped: true,
    });
    put_row(&host, &live).await;

    let mut closed = row("int_stopped_closed", "did:key:zExchange", now);
    closed.closes_at_secs = Some(now - 1);
    closed.withdrawal = Some(PublishedToWithdrawal {
        record_id: "rec_int_stopped_closed".to_string(),
        key: "wd:5:k".to_string(),
        queued_at_secs: now,
        tries: 5,
        stopped: true,
    });
    put_row(&host, &closed).await;

    let deadline = now_ms(&host) + 3_000;
    run_until(&host, deadline, &|| now_ms(&host)).await.unwrap();
    assert!(host.tracked_calls().is_empty(), "a stopped row starts no call");

    let stored_closed = published_to::rows_for_intent(&host, "int_stopped_closed").await.unwrap();
    assert!(stored_closed[0].done, "a closed stopped row becomes done");
    assert!(!stored_closed[0].withdrawn);
    let live_rows = published_to::live_want_rows(&host).await.unwrap();
    assert!(
        !live_rows.iter().any(|(_, r)| r.intent_id == "int_stopped_closed"),
        "a done row leaves the live read"
    );
}

#[tokio::test]
async fn status_none_reenqueues_same_key_as_one_try_and_one_send() {
    let host = TestHost::default();
    host.set_now(11_000);
    answer_withdrawn(&host);
    let mut r = row("int_none2", "did:key:zExchange", 11_000);
    let key = "wd:0:none";
    r.withdrawal = Some(PublishedToWithdrawal {
        record_id: "rec_int_none2".to_string(),
        key: key.to_string(),
        queued_at_secs: 11_000,
        tries: 0,
        stopped: false,
    });
    put_row(&host, &r).await;
    let deadline = now_ms(&host) + 3_000;
    run_until(&host, deadline, &|| now_ms(&host)).await.unwrap();
    let stored = published_to::rows_for_intent(&host, "int_none2").await.unwrap();
    let w = stored[0].withdrawal.as_ref().unwrap();
    assert_eq!(w.tries, 1);
    assert_eq!(w.key, key);
    assert_eq!(host.tracked_calls().len(), 1);
}

#[tokio::test]
async fn a_thousand_delivered_rows_leave_one_old_undelivered_want_as_the_only_send() {
    let host = TestHost::default();
    let now = 12_000u64;
    host.set_now(now);
    answer_withdrawn(&host);
    for i in 0..1_000 {
        let mut r = row(&format!("int_delivered_{i:04}"), &format!("did:key:zOld{i}"), now);
        r.withdrawn = true;
        r.withdrawal = None;
        put_row(&host, &r).await;
    }
    put_row(&host, &row("int_old_undelivered", "did:key:zOldLive", now)).await;
    let deadline = now_ms(&host) + 3_000;
    run_until(&host, deadline, &|| now_ms(&host)).await.unwrap();
    assert_eq!(host.tracked_calls().len(), 1);
    let call = &host.tracked_calls()[0];
    assert!(matches!(&call.target, CallTarget::Service(a) if a == "did:key:zOldLive"));
}

#[tokio::test]
async fn three_hundred_active_rows_still_reach_a_withdrawn_want_within_a_few_drives() {
    let host = TestHost::default();
    let now = 13_000u64;
    host.set_now(now);
    answer_withdrawn(&host);
    for i in 0..300 {
        put_row(&host, &row(&format!("int_active_{i:03}"), &format!("did:key:zActive{i}"), now))
            .await;
    }
    put_row(&host, &row("int_zz_withdrawn", "did:key:zWithdrawn", now)).await;
    let mut sent = false;
    for _ in 0..5 {
        let deadline = now_ms(&host) + 3_000;
        let _ = run_until(&host, deadline, &|| now_ms(&host)).await.unwrap();
        if !host.tracked_calls().is_empty() {
            sent = true;
            break;
        }
    }
    assert!(sent, "the withdrawn want is reached within a few drives");
    assert_eq!(host.tracked_calls().len(), 1);
}

#[tokio::test]
async fn sixteen_hundred_active_rows_examine_one_hundred_and_let_the_feed_run() {
    let host = TestHost::default();
    allow_inbox(&host);
    let now = clock::now_secs();
    host.set_now(now);
    let settings = settings_for(&[("zAddr", "zIssuer")]);
    ensure_coll(&host, SETTINGS, &[]).await.unwrap();
    put_json(&host, SETTINGS, SETTINGS_KEY, &settings).await.unwrap();
    super::answering(&host, "zAddr", "zIssuer", Vec::new());
    answer_withdrawn(&host);
    let mut rows = Vec::new();
    for i in 0..1_600 {
        rows.push((
            format!("int_active_a{i:04}|did:key:zA{i}"),
            row(&format!("int_active_a{i:04}"), &format!("did:key:zA{i}"), now),
        ));
    }
    for (key, r) in rows {
        host.set_storage_row(crate::app::PUBLISHED_TO, &key, &r);
    }
    let deadline = clock::now_ms() as u64 + 3_000;
    let again = run_until(&host, deadline, &|| clock::now_ms() as u64).await.unwrap();
    assert!(again);
    let stored = host.stored_rows(crate::app::PUBLISHED_TO);
    let examined = stored
        .iter()
        .filter(|(_, bytes)| {
            serde_json::from_slice::<PublishedToRow>(bytes)
                .map(|r| r.checked_at_secs > 0)
                .unwrap_or(false)
        })
        .count();
    assert!(examined <= 100, "examined {examined} rows");
    assert!(examined > 0);
    let feed_calls = host
        .call_log()
        .iter()
        .filter(|call| {
            call.calls.iter().any(|c| matches!(&c.target, CallTarget::Service(a) if a == "zAddr"))
        })
        .count();
    assert_eq!(feed_calls, 0, "run_until alone does not run feed");
    // The last drive is unnecessary: what matters is that the step itself
    // examined at most 100 rows and released the drive for feed work.
    let deadline = clock::now_ms() as u64 + 3_000;
    let _ = drive_until(&host, deadline).await.unwrap();
    let feed_after = host
        .call_log()
        .iter()
        .filter(|call| {
            call.calls.iter().any(|c| matches!(&c.target, CallTarget::Service(a) if a == "zAddr"))
        })
        .count();
    assert!(feed_after > 0, "the feed read still runs in the same drive");
}

#[tokio::test]
async fn every_row_is_examined_within_sixteen_drives_and_a_slow_intent_get_stops_at_one_second() {
    let host = TestHost::default();
    let now = 15_000u64;
    host.set_now(now);
    answer_withdrawn(&host);
    for i in 0..1_600 {
        put_row(&host, &row(&format!("int_active_rot_{i:04}"), &format!("did:key:zR{i}"), now))
            .await;
    }
    for _ in 0..16 {
        let deadline = now_ms(&host) + 3_000;
        let _ = run_until(&host, deadline, &|| now_ms(&host)).await.unwrap();
    }
    let examined = host
        .stored_rows(crate::app::PUBLISHED_TO)
        .iter()
        .filter(|(_, bytes)| {
            serde_json::from_slice::<PublishedToRow>(bytes)
                .map(|r| r.checked_at_secs > 0)
                .unwrap_or(false)
        })
        .count();
    assert_eq!(examined, 1_600, "every row is examined within 16 drives");

    let slow_host = TestHost::default();
    slow_host.set_now(16_000);
    let clock = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(16_000_000));
    let call_clock = clock.clone();
    slow_host.on_call("catalog", "intent.get", move |_params: String| {
        call_clock.fetch_add(1_500, std::sync::atomic::Ordering::SeqCst);
        Ok(serde_json::to_string(&active_intent("int_slow")).unwrap())
    });
    put_row(&slow_host, &row("int_slow", "did:key:zSlow", 16_000)).await;
    let deadline = clock.load(std::sync::atomic::Ordering::SeqCst) + 3_000;
    let again =
        run_until(&slow_host, deadline, &|| clock.load(std::sync::atomic::Ordering::SeqCst))
            .await
            .unwrap();
    assert!(again);
    let checked = slow_host
        .stored_rows(crate::app::PUBLISHED_TO)
        .iter()
        .filter(|(_, bytes)| {
            serde_json::from_slice::<PublishedToRow>(bytes)
                .map(|r| r.checked_at_secs > 0)
                .unwrap_or(false)
        })
        .count();
    assert_eq!(checked, 1, "the slow intent.get stops examining after one row");
}

fn signed_withdrawn_want(slug: &str, now: u64) -> (String, String) {
    use syneroym_identity::{Identity, substrate};
    use syneroym_roym_core::{
        intent::{INTENT_VERSION, IntentStatus, derive_intent_id},
        record::RECORD_INTENT,
    };
    use syneroym_signed_record::{Envelope, RecordDraft};

    let key = Identity::generate().unwrap();
    let issuer = substrate::derive_did_key(&key.public_key());
    let intent_id = derive_intent_id(&issuer, IntentKind::Want, slug).unwrap();
    let mut payload = crate::app::search_ops::tests::sample_want_payload(&intent_id, now + 86_400);
    payload.intent_id = intent_id.clone();
    payload.slug = slug.to_string();
    payload.status = IntentStatus::Withdrawn;
    let draft = RecordDraft {
        version: INTENT_VERSION,
        record_type: RECORD_INTENT.to_string(),
        subject: intent_id.clone(),
        payload: serde_json::to_value(&payload).unwrap(),
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut env, bytes) = Envelope::unsigned(draft, issuer, None, now).unwrap();
    env.attach_signature(z32::encode(&key.sign(&bytes).to_bytes())).unwrap();
    (intent_id, env.to_json().unwrap())
}

#[tokio::test]
async fn own_exchange_success_marks_the_row_and_errors_stop_at_five_without_withdrawing() {
    let host = TestHost::default();
    let now = 17_000u64;
    host.set_now(now);
    host.set_service_id("did:key:zOwnExchange");
    let (intent_id, envelope) = signed_withdrawn_want("own-success", now);
    let current = IntentGetOutput {
        envelope,
        record_id: "rec_own_success".to_string(),
        intent_id: intent_id.clone(),
        kind: IntentKind::Want,
        status: IntentStatus::Withdrawn,
        updated_at_secs: now,
    };
    host.on_call("catalog", "intent.get", move |_params: String| {
        Ok(serde_json::to_string(&current).unwrap())
    });
    let settings: ExchangeSettings = serde_json::from_value(json!({
        "name": "Guild", "rules": "r", "area": [], "categories": ["gardening"],
        "support_contact": "s@example.org", "dispute_path": "d",
        "retention_secs": 2_592_000,
        "publication_limits": { "window_secs": 86400, "max_per_window": 20 },
        "policy": { "mode": "open" }, "status_cache_secs": 900
    }))
    .unwrap();
    ensure_coll(&host, SETTINGS, &[]).await.unwrap();
    put_json(&host, SETTINGS, SETTINGS_KEY, &settings).await.unwrap();
    put_row(&host, &row(&intent_id, "did:key:zOwnExchange", now)).await;
    let deadline = now_ms(&host) + 3_000;
    run_until(&host, deadline, &|| now_ms(&host)).await.unwrap();
    assert!(host.tracked_calls().is_empty());
    let stored = published_to::rows_for_intent(&host, &intent_id).await.unwrap();
    assert!(stored[0].withdrawn, "success marks the row withdrawn");
    assert_eq!(stored[0].record_id, "rec_own_success");
    assert!(stored[0].withdrawal.is_none());

    // Failure: no exchange settings, so the in-process publish errors.
    let fail_host = TestHost::default();
    fail_host.set_now(now);
    fail_host.set_service_id("did:key:zOwnExchange");
    let (fail_id, fail_env) = signed_withdrawn_want("own-failure", now);
    let fail_current = IntentGetOutput {
        envelope: fail_env,
        record_id: "rec_own_failure".to_string(),
        intent_id: fail_id.clone(),
        kind: IntentKind::Want,
        status: IntentStatus::Withdrawn,
        updated_at_secs: now,
    };
    fail_host.on_call("catalog", "intent.get", move |_params: String| {
        Ok(serde_json::to_string(&fail_current).unwrap())
    });
    put_row(&fail_host, &row(&fail_id, "did:key:zOwnExchange", now)).await;
    for _ in 0..5 {
        let deadline = now_ms(&fail_host) + 3_000;
        run_until(&fail_host, deadline, &|| now_ms(&fail_host)).await.unwrap();
    }
    let stored = published_to::rows_for_intent(&fail_host, &fail_id).await.unwrap();
    assert!(!stored[0].withdrawn, "a failed own publish never marks the want withdrawn");
    let w = stored[0].withdrawal.as_ref().unwrap();
    assert!(w.stopped);
    assert_eq!(w.tries, 5);
}
