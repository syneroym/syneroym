use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use syneroym_app_host::types::{
    proxy::{CalleeError, ProxyError},
    queued::{CallStatus, QueuedState, ReceiverMailbox, Rejection},
};
use syneroym_roym_core::{
    clock,
    method::{
        exchange::{ExchangeSettings, MatchingCounts},
        inbox::{NotifyKey, NotifyRole, notify_digest},
    },
    paging::{query_all, query_all_with_ids},
    store,
    testing::TestHost,
    wire_slot::{self, Window},
};

use super::{
    DAY_SECS, EnqueueOutcome, QueueRequest, QueueRow, QueueState, RETRY_MAX_SECS, enqueue,
    ensure_queue, prune_old, run, stop_is_active,
};
use crate::app::{
    NOTIFY_QUEUE, NOTIFY_STOPS, PUBLICATIONS, SEARCH_INDEX, STATUS_CACHE, WIRE_SLOT_STORE,
    WIRE_SLOTS,
    matching_jobs::tests::{load_counts, offering, open_settings, queue_rows, seed_intent, want},
    search_ops::search_index_key,
    status_cache::{self, CacheRow, cache_key},
};

const LOCAL_INBOX: &str = "did:key:zLocalInbox";

fn register_local_inbox(host: &TestHost) {
    host.on_call("inbox", "inbox.address", |_| Ok(json!({ "address": LOCAL_INBOX }).to_string()));
}

fn register_inbox_notify(host: &TestHost) -> Arc<Mutex<Vec<String>>> {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink = seen.clone();
    host.on_call("inbox", "inbox.notify", move |params: String| {
        sink.lock().unwrap().push(params);
        Ok("{}".to_string())
    });
    seen
}

fn member_settings() -> ExchangeSettings {
    serde_json::from_value(json!({
        "name": "Guild", "rules": "r", "area": [], "categories": [],
        "support_contact": "s@example.org", "dispute_path": "d",
        "retention_secs": 2_592_000,
        "publication_limits": { "window_secs": 86400, "max_per_window": 20 },
        "policy": {
            "mode": "members",
            "authorities": [{
                "address": "did:key:hAuthorityAddr",
                "issuer_did": "did:key:hAuthority",
                "label": "Guild"
            }]
        },
        "status_cache_secs": 900
    }))
    .unwrap()
}

fn member_row(issuer: &str, member: &str, from: u64, until: u64, now: u64) -> CacheRow {
    CacheRow {
        issuer_did: issuer.to_string(),
        member_did: member.to_string(),
        evidence: Default::default(),
        authority_updated_at_secs: now,
        read_at_secs: now,
        listed_windows_synced: true,
        valid_from_secs: from,
        valid_until_secs: until,
        intent_suspensions: Vec::new(),
    }
}

async fn run_queue(host: &TestHost, settings: &ExchangeSettings, now: u64) -> bool {
    let views = status_cache::load_views(host, settings, now).await.unwrap();
    let mut warnings = Vec::new();
    run(host, settings, &views, now, clock::now_ms().max(0) as u64 + 60_000, &mut warnings)
        .await
        .unwrap()
}

async fn seed_pair(
    host: &TestHost,
    now: u64,
    slug: &str,
    inbox: &str,
) -> (String, String, String, String) {
    let want_issuer = format!("did:key:zW{u}", u = slug.len());
    let offer = offering(&format!("o-{slug}"), &["carpentry"], None);
    let offer_rec = format!("rec_o_{slug}");
    seed_intent(host, &offer, &offer_rec, "did:key:zSeller", now, |_| {}).await;
    let wanted = want(slug, &["carpentry"], Some(inbox), now + 3_600);
    let want_rec = format!("rec_w_{slug}");
    seed_intent(host, &wanted, &want_rec, &want_issuer, now, |_| {}).await;
    (wanted.intent_id, want_rec, offer.intent_id, offer_rec)
}

fn pending() -> CallStatus {
    CallStatus {
        state: QueuedState::Pending,
        receiver_mailbox: ReceiverMailbox::Unknown,
        deposit_proofs: Vec::new(),
    }
}

fn request<'a>(
    want_id: &'a str,
    want_rec: &'a str,
    offer_id: &'a str,
    offer_rec: &'a str,
    inbox: &'a str,
    matching_envelope: &'a str,
    closes: u64,
) -> QueueRequest<'a> {
    QueueRequest {
        role: NotifyRole::Wanter,
        own_intent_id: want_id,
        own_record_id: want_rec,
        own_issuer: "did:key:zOwner",
        inbox_address: inbox,
        match_intent_id: offer_id,
        matched_record_id: offer_rec,
        matched_envelope: matching_envelope,
        keep_envelope: false,
        want_closes_at_secs: closes,
        source_exchange: "did:key:zExchange",
    }
}

fn notify_queue_key(want_id: &str, offer_id: &str, offer_rec: &str) -> String {
    let key = NotifyKey {
        want_id: want_id.to_string(),
        offering_id: offer_id.to_string(),
        offering_record_id: offer_rec.to_string(),
    };
    format!("nt:{}", notify_digest(&key, NotifyRole::Wanter))
}

#[tokio::test]
async fn remote_send_builds_the_expected_queued_call() {
    let host = TestHost::default();
    let settings = open_settings();
    let now = clock::now_secs();
    register_local_inbox(&host);
    let (wid, wrec, oid, orec) = seed_pair(&host, now, "remote", "did:key:zRemoteInbox").await;
    let closes = now + 36_000;
    let envelope = format!("{{\"record\":\"{orec}\"}}");
    let req = request(&wid, &wrec, &oid, &orec, "did:key:zRemoteInbox", &envelope, closes);
    let mut counts = MatchingCounts::default();
    enqueue(&host, &req, &mut counts, now).await.unwrap();
    host.set_queued_status(notify_queue_key(&wid, &oid, &orec), Some(pending()));
    run_queue(&host, &settings, now).await;
    let calls = host.tracked_calls();
    assert_eq!(calls.len(), 1);
    let call = &calls[0];
    assert_eq!(call.interface, "syneroym-roym:inbox/api@0.1.0");
    assert_eq!(call.method, "invoke");
    let params: Value = serde_json::from_str(&call.params).unwrap();
    let frame = params[0].as_str().expect("frame string");
    let frame: Value = serde_json::from_str(frame).unwrap();
    assert_eq!(frame["method"], "inbox.notify");
    assert_eq!(frame["params"]["own_issuer"], "did:key:zOwner");
    assert_eq!(frame["params"]["valid_until_secs"], json!(closes.min(now + RETRY_MAX_SECS)));
    let key = call.options.as_ref().unwrap().idempotency_key.as_deref().unwrap();
    assert!(key.starts_with("nt:"));
    let queue = &call.queue;
    assert!(queue.deposit_first);
    assert_eq!(queue.retry_until_secs, Some(closes.min(now + RETRY_MAX_SECS)));
    let rows = queue_rows(&host).await;
    assert_eq!(rows[0].state, QueueState::Sent);
}

#[tokio::test]
async fn same_node_receiver_uses_a_sibling_call() {
    let host = TestHost::default();
    let settings = open_settings();
    let now = clock::now_secs();
    register_local_inbox(&host);
    let seen = register_inbox_notify(&host);
    let (wid, wrec, oid, orec) = seed_pair(&host, now, "local", LOCAL_INBOX).await;
    let envelope = format!("{{\"record\":\"{orec}\"}}");
    let req = request(&wid, &wrec, &oid, &orec, LOCAL_INBOX, &envelope, now + 3_600);
    let mut counts = MatchingCounts::default();
    enqueue(&host, &req, &mut counts, now).await.unwrap();
    run_queue(&host, &settings, now).await;
    assert!(host.tracked_calls().is_empty(), "a same-node send must not queue");
    assert_eq!(seen.lock().unwrap().len(), 1);
    let rows = queue_rows(&host).await;
    assert_eq!(rows[0].state, QueueState::Done);
}

#[tokio::test]
async fn same_node_refusal_records_a_stop_and_stays_stopped() {
    let host = TestHost::default();
    let settings = open_settings();
    let now = clock::now_secs();
    register_local_inbox(&host);
    host.on_call("inbox", "inbox.notify", |_| {
        Err(ProxyError::Callee(CalleeError {
            code: -32603,
            message: "Internal error: {\"error\":{\"code\":-32602,\"message\":\"muted\"}}"
                .to_string(),
            data: None,
        }))
    });
    let (wid, wrec, oid, orec) = seed_pair(&host, now, "refuse", LOCAL_INBOX).await;
    let envelope = format!("{{\"record\":\"{orec}\"}}");
    let req = request(&wid, &wrec, &oid, &orec, LOCAL_INBOX, &envelope, now + 3_600);
    let mut counts = MatchingCounts::default();
    enqueue(&host, &req, &mut counts, now).await.unwrap();
    run_queue(&host, &settings, now).await;
    let rows = queue_rows(&host).await;
    assert_eq!(rows[0].state, QueueState::Sent);
    assert!(rows[0].stopped);
    assert!(stop_is_active(&host, LOCAL_INBOX, &wid, &wrec, now + 10).await.unwrap());
    assert_eq!(load_counts(&host).await.notifications_stopped, 1);
}

#[tokio::test]
async fn twenty_sends_a_day_persist_across_a_prune_and_block_the_twenty_first() {
    let host = TestHost::default();
    let settings = open_settings();
    let now = clock::now_secs();
    register_local_inbox(&host);
    let offer = offering("shared-day", &["carpentry"], None);
    let offer_rec = "rec_o_day";
    seed_intent(&host, &offer, offer_rec, "did:key:zSeller", now, |_| {}).await;
    let mut counts = MatchingCounts::default();
    for i in 0..21 {
        let wanted =
            want(&format!("d{i}"), &["carpentry"], Some("did:key:zRemoteInbox"), now + 36_000);
        let wrec = format!("rec_w_d{i}");
        seed_intent(&host, &wanted, &wrec, &format!("did:key:zW{i}"), now, |_| {}).await;
        let req = request(
            &wanted.intent_id,
            &wrec,
            &offer.intent_id,
            offer_rec,
            "did:key:zRemoteInbox",
            "{\"record\":\"rec_o_day\"}",
            now + 36_000,
        );
        enqueue(&host, &req, &mut counts, now).await.unwrap();
        host.set_queued_status(
            notify_queue_key(&wanted.intent_id, &offer.intent_id, offer_rec),
            Some(pending()),
        );
    }
    run_queue(&host, &settings, now).await;
    assert_eq!(host.tracked_calls().len(), 20);
    wire_slot::delete_old_counters(&host, WIRE_SLOT_STORE, now, 200).await.unwrap();
    run_queue(&host, &settings, now).await;
    assert_eq!(host.tracked_calls().len(), 20, "the twenty-first still waits");
    let rows = queue_rows(&host).await;
    let waiting: Vec<&QueueRow> = rows.iter().filter(|r| r.state == QueueState::Queued).collect();
    assert_eq!(waiting.len(), 1);
    assert_eq!(waiting[0].not_before_secs, (now / DAY_SECS + 1) * DAY_SECS);
    assert_eq!(load_counts(&host).await.daily_limited, 1);
}

#[tokio::test]
async fn two_receivers_do_not_block_each_other_and_daily_limited_counts_per_row() {
    let host = TestHost::default();
    let settings = open_settings();
    let now = clock::now_secs();
    register_local_inbox(&host);
    let offer = offering("shared-two", &["carpentry"], None);
    let offer_rec = "rec_o_two";
    seed_intent(&host, &offer, offer_rec, "did:key:zSeller", now, |_| {}).await;
    let mut counts = MatchingCounts::default();
    for i in 0..25 {
        let wanted = want(&format!("a{i}"), &["carpentry"], Some("did:key:zA"), now + 36_000);
        let wrec = format!("rec_wa{i}");
        seed_intent(&host, &wanted, &wrec, &format!("did:key:zWA{i}"), now, |_| {}).await;
        let req = request(
            &wanted.intent_id,
            &wrec,
            &offer.intent_id,
            offer_rec,
            "did:key:zA",
            "{\"record\":\"rec_o_two\"}",
            now + 36_000,
        );
        enqueue(&host, &req, &mut counts, now - 100).await.unwrap();
        host.set_queued_status(
            notify_queue_key(&wanted.intent_id, &offer.intent_id, offer_rec),
            Some(pending()),
        );
    }
    for i in 0..5 {
        let wanted = want(&format!("b{i}"), &["carpentry"], Some("did:key:zB"), now + 36_000);
        let wrec = format!("rec_wb{i}");
        seed_intent(&host, &wanted, &wrec, &format!("did:key:zWB{i}"), now, |_| {}).await;
        let req = request(
            &wanted.intent_id,
            &wrec,
            &offer.intent_id,
            offer_rec,
            "did:key:zB",
            "{\"record\":\"rec_o_two\"}",
            now + 36_000,
        );
        enqueue(&host, &req, &mut counts, now - 50).await.unwrap();
        host.set_queued_status(
            notify_queue_key(&wanted.intent_id, &offer.intent_id, offer_rec),
            Some(pending()),
        );
    }
    run_queue(&host, &settings, now).await;
    assert_eq!(host.tracked_calls().len(), 20);
    run_queue(&host, &settings, now).await;
    assert_eq!(host.tracked_calls().len(), 25, "the five for the second receiver go");
    let rows = queue_rows(&host).await;
    let sent_for_b = rows
        .iter()
        .filter(|r| r.inbox_address == "did:key:zB" && r.state == QueueState::Sent)
        .count();
    assert_eq!(sent_for_b, 5);
    let waiting_for_a = rows
        .iter()
        .filter(|r| r.inbox_address == "did:key:zA" && r.state == QueueState::Queued)
        .count();
    assert_eq!(waiting_for_a, 5);
    assert_eq!(load_counts(&host).await.daily_limited, 5);
}

#[tokio::test]
async fn a_failed_enqueue_gives_the_day_slot_back() {
    let host = TestHost::default();
    let settings = open_settings();
    let now = clock::now_secs();
    register_local_inbox(&host);
    let (wid, wrec, oid, orec) = seed_pair(&host, now, "failing", "did:key:zRemoteInbox").await;
    let envelope = format!("{{\"record\":\"{orec}\"}}");
    let req = request(&wid, &wrec, &oid, &orec, "did:key:zRemoteInbox", &envelope, now + 3_600);
    let mut counts = MatchingCounts::default();
    enqueue(&host, &req, &mut counts, now).await.unwrap();
    let key = notify_queue_key(&wid, &oid, &orec);
    host.fail_enqueue(&key);
    let more = run_queue(&host, &settings, now).await;
    assert!(!more, "a failed send waits before it is due again");
    assert!(host.tracked_calls().is_empty());
    let rows = queue_rows(&host).await;
    assert_eq!(rows[0].state, QueueState::Queued);
    assert_eq!(rows[0].tries, 1);
    assert!(rows[0].not_before_secs >= now + 60);
    let day_key = "day:notify:did:key:zRemoteInbox|did:key:zOwner";
    let counter_id = wire_slot::counter_key(day_key, now / DAY_SECS);
    let row: Option<Value> = store::get_json(&host, WIRE_SLOTS, &counter_id).await.unwrap();
    assert!(row.is_none_or(|value| value["n"].as_u64() == Some(0)));
    run_queue(&host, &settings, rows[0].not_before_secs).await;
    assert_eq!(host.tracked_calls().len(), 1);
}

#[tokio::test]
async fn old_queued_and_sent_rows_are_pruned_by_their_time_bounds() {
    let host = TestHost::default();
    let now = clock::now_secs();
    ensure_queue(&host).await.unwrap();
    let mut queued = sent_row("queued_past_retry", "did:key:zInbox", now - 1, now + 100, 0);
    queued.state = QueueState::Queued;
    queued.retry_until_secs = now - 1;
    let sent = sent_row("sent_old", "did:key:zInbox", now + 100, now + 100, 0);
    store::put_json(&host, NOTIFY_QUEUE, &queued.key, &queued).await.unwrap();
    store::put_json(&host, NOTIFY_QUEUE, &sent.key, &sent).await.unwrap();
    prune_old(&host, now + 2 * DAY_SECS).await.unwrap();
    assert!(queue_rows(&host).await.is_empty());
}

fn sent_row(key: &str, inbox: &str, retry_until: u64, keep_until: u64, queued_at: u64) -> QueueRow {
    QueueRow {
        key: key.to_string(),
        role: NotifyRole::Wanter,
        own_intent_id: "int_w".to_string(),
        own_record_id: "rec_w".to_string(),
        own_issuer: "did:key:zOwner".to_string(),
        match_intent_id: "int_o".to_string(),
        matched_record_id: "rec_o".to_string(),
        inbox_address: inbox.to_string(),
        source_exchange: "did:key:zExchange".to_string(),
        matched_envelope: None,
        retry_until_secs: retry_until,
        keep_until_secs: keep_until,
        state: QueueState::Sent,
        stopped: false,
        tries: 1,
        queued_at_secs: queued_at,
        not_before_secs: 0,
        daily_limited_day: None,
        last_polled_secs: 0,
    }
}

fn status(state: QueuedState, mailbox: ReceiverMailbox) -> CallStatus {
    CallStatus { state, receiver_mailbox: mailbox, deposit_proofs: Vec::new() }
}

async fn poll_with(host: &TestHost, settings: &ExchangeSettings, now: u64, rows: &[QueueRow]) {
    ensure_queue(host).await.unwrap();
    for row in rows {
        store::put_json(host, NOTIFY_QUEUE, &row.key, row).await.unwrap();
    }
    run_queue(host, settings, now).await;
}

#[tokio::test]
async fn poll_statuses_handle_delivered_rejected_and_stopped_rows() {
    let host = TestHost::default();
    let settings = open_settings();
    let now = clock::now_secs();
    let delivered = sent_row("delivered", "did:key:zI1", now + 3_600, now + 3_600, now);
    let rejected = sent_row("rejected", "did:key:zI2", now + 3_600, now + 3_600, now);
    host.set_queued_status(
        &delivered.key,
        Some(status(QueuedState::Delivered, ReceiverMailbox::NoMailbox)),
    );
    host.set_queued_status(
        &rejected.key,
        Some(status(
            QueuedState::Rejected(Rejection { code: "call_failed".to_string(), signed: false }),
            ReceiverMailbox::NoMailbox,
        )),
    );
    poll_with(&host, &settings, now, &[delivered.clone(), rejected.clone()]).await;
    let rows = queue_rows(&host).await;
    let delivered = rows.iter().find(|r| r.key == "delivered").unwrap();
    assert_eq!(delivered.state, QueueState::Done);
    let rejected = rows.iter().find(|r| r.key == "rejected").unwrap();
    assert_eq!(rejected.state, QueueState::Sent);
    assert!(rejected.stopped);
    let stops: Vec<(String, Value)> = query_all_with_ids(&host, NOTIFY_STOPS, None).await.unwrap();
    assert_eq!(stops.len(), 1);
    assert!(stop_is_active(&host, "did:key:zI2", "int_w", "rec_w", now + 10).await.unwrap());
    assert!(!stop_is_active(&host, "did:key:zI2", "int_w", "rec_new", now + 10).await.unwrap());
    assert!(!stop_is_active(&host, "did:key:zI2", "int_w", "rec_w", now + 86_401).await.unwrap());
    let next = request("int_w", "rec_new", "int_o", "rec_o2", "did:key:zI2", "{}", now + 3_600);
    let outcome = enqueue(&host, &next, &mut MatchingCounts::default(), now + 10).await.unwrap();
    assert_eq!(outcome, EnqueueOutcome::Queued, "a new version sends again");
}

#[tokio::test]
async fn given_up_deletes_only_the_row_and_writes_no_stop() {
    let host = TestHost::default();
    let settings = open_settings();
    let now = clock::now_secs();
    let row = sent_row("offline", "did:key:zOffline", now + 3_600, now + 3_600, now);
    host.set_queued_status(
        &row.key,
        Some(status(
            QueuedState::GivenUp,
            ReceiverMailbox::Mailbox("did:key:zMailbox".to_string()),
        )),
    );
    poll_with(&host, &settings, now, &[row]).await;
    assert!(queue_rows(&host).await.is_empty());
    let stops: Vec<Value> = query_all(&host, NOTIFY_STOPS, None).await.unwrap();
    assert!(stops.is_empty());
}

#[tokio::test]
async fn ok_none_marks_done_and_is_not_enqueued_again() {
    let host = TestHost::default();
    let settings = open_settings();
    let now = clock::now_secs();
    let mut row = sent_row(
        &notify_queue_key("int_w", "int_o", "rec_o"),
        "did:key:zMissing",
        now + 3_600,
        now + 3_600,
        now,
    );
    row.own_intent_id = "int_w".to_string();
    row.own_record_id = "rec_w".to_string();
    row.match_intent_id = "int_o".to_string();
    row.matched_record_id = "rec_o".to_string();
    poll_with(&host, &settings, now, &[row]).await;
    let rows = queue_rows(&host).await;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].state, QueueState::Done);
    let mut counts = MatchingCounts::default();
    let req = request("int_w", "rec_w", "int_o", "rec_o", "did:key:zMissing", "{}", now + 3_600);
    let outcome = enqueue(&host, &req, &mut counts, now).await.unwrap();
    assert_eq!(outcome, EnqueueOutcome::Skipped);
}

#[tokio::test]
async fn send_time_recheck_drops_stale_rows() {
    let host = TestHost::default();
    let settings = open_settings();
    let now = clock::now_secs();
    register_local_inbox(&host);
    let (wid, wrec, oid, orec) = seed_pair(&host, now, "stale", "did:key:zRemoteInbox").await;
    let envelope = format!("{{\"record\":\"{orec}\"}}");
    let req = request(&wid, &wrec, &oid, &orec, "did:key:zRemoteInbox", &envelope, now + 3_600);
    let mut counts = MatchingCounts::default();
    enqueue(&host, &req, &mut counts, now).await.unwrap();
    let key = search_index_key(&wid, 0);
    let row: Option<Value> = store::get_json(&host, SEARCH_INDEX, &key).await.unwrap();
    let mut row = row.unwrap();
    row["inbox_address"] = json!("did:key:zNewInbox");
    store::put_json(&host, SEARCH_INDEX, &key, &row).await.unwrap();
    run_queue(&host, &settings, now).await;
    assert!(host.tracked_calls().is_empty());
    assert!(queue_rows(&host).await.is_empty());
    assert_eq!(load_counts(&host).await.dropped_stale, 1);
}

#[tokio::test]
async fn delivered_row_blocks_a_repeat_until_its_keep_until() {
    let host = TestHost::default();
    let settings = open_settings();
    let now = clock::now_secs();
    let mut row = sent_row(
        &notify_queue_key("int_w", "int_o", "rec_o"),
        "did:key:zI",
        now + 3_600,
        now + 3_600,
        now,
    );
    row.own_intent_id = "int_w".to_string();
    row.own_record_id = "rec_w".to_string();
    row.match_intent_id = "int_o".to_string();
    row.matched_record_id = "rec_o".to_string();
    host.set_queued_status(
        &row.key,
        Some(status(QueuedState::Delivered, ReceiverMailbox::NoMailbox)),
    );
    poll_with(&host, &settings, now, &[row]).await;
    assert_eq!(queue_rows(&host).await[0].state, QueueState::Done);
    let mut counts = MatchingCounts::default();
    let req = request("int_w", "rec_w", "int_o", "rec_o", "did:key:zI", "{}", now + 3_600);
    let outcome = enqueue(&host, &req, &mut counts, now + 10).await.unwrap();
    assert_eq!(outcome, EnqueueOutcome::Skipped);
}

#[tokio::test]
async fn polls_rotate_by_last_polled_secs() {
    let host = TestHost::default();
    let settings = open_settings();
    let now = clock::now_secs();
    ensure_queue(&host).await.unwrap();
    for i in 0..51u64 {
        let mut row = sent_row(&format!("rot_{i}"), "did:key:zI", now + 3_600, now + 3_600, now);
        row.last_polled_secs = i;
        store::put_json(&host, NOTIFY_QUEUE, &row.key, &row).await.unwrap();
        host.set_queued_status(&row.key, Some(pending()));
    }
    run_queue(&host, &settings, now).await;
    let rows = queue_rows(&host).await;
    assert!(rows.iter().any(|r| r.key == "rot_50" && r.last_polled_secs == 50));
    assert!(rows.iter().any(|r| r.key == "rot_0" && r.last_polled_secs == now));
    run_queue(&host, &settings, now).await;
    let rows = queue_rows(&host).await;
    assert!(rows.iter().all(|r| r.last_polled_secs == now), "the last row turns next");
}

#[tokio::test]
async fn run_reports_more_only_for_due_queued_rows() {
    let host = TestHost::default();
    let settings = open_settings();
    let now = clock::now_secs();
    register_local_inbox(&host);
    let offer = offering("again-offer", &["carpentry"], None);
    let offer_rec = "rec_o_again";
    seed_intent(&host, &offer, offer_rec, "did:key:zSeller", now, |_| {}).await;
    let mut counts = MatchingCounts::default();
    for i in 0..21 {
        let wanted =
            want(&format!("again{i}"), &["carpentry"], Some("did:key:zRemote"), now + 36_000);
        let wrec = format!("rec_w_again{i}");
        seed_intent(&host, &wanted, &wrec, &format!("did:key:zWA{i}"), now, |_| {}).await;
        let req = request(
            &wanted.intent_id,
            &wrec,
            &offer.intent_id,
            offer_rec,
            "did:key:zRemote",
            "{\"record\":\"rec_o_again\"}",
            now + 36_000,
        );
        enqueue(&host, &req, &mut counts, now).await.unwrap();
        host.set_queued_status(
            notify_queue_key(&wanted.intent_id, &offer.intent_id, offer_rec),
            Some(pending()),
        );
    }
    let views = status_cache::load_views(&host, &settings, now).await.unwrap();
    let mut warnings = Vec::new();
    let more =
        run(&host, &settings, &views, now, clock::now_ms().max(0) as u64 + 60_000, &mut warnings)
            .await
            .unwrap();
    assert!(more, "one due row remains after twenty sends");
    let more =
        run(&host, &settings, &views, now, clock::now_ms().max(0) as u64 + 60_000, &mut warnings)
            .await
            .unwrap();
    assert!(!more, "a row waiting for tomorrow never sets again");
}

fn queued_row(
    key: &str,
    own_intent_id: &str,
    own_record_id: &str,
    inbox: &str,
    queued_at: u64,
    now: u64,
) -> QueueRow {
    let mut row = sent_row(key, inbox, now + 3_600, now + 3_600, queued_at);
    row.state = QueueState::Queued;
    row.own_intent_id = own_intent_id.to_string();
    row.own_record_id = own_record_id.to_string();
    row.own_issuer = "did:key:zOwner".to_string();
    row.matched_envelope = Some("{}".to_string());
    row.match_intent_id = format!("int_m_{key}");
    row.matched_record_id = format!("rec_m_{key}");
    row
}

#[tokio::test]
async fn due_rows_are_sent_oldest_first_even_when_the_oldest_has_the_highest_id() {
    let host = TestHost::default();
    let settings = open_settings();
    let now = clock::now_secs();
    register_local_inbox(&host);
    let wanted = want("order", &["carpentry"], Some("did:key:zRemoteInbox"), now + 3_600);
    seed_intent(&host, &wanted, "rec_w", "did:key:zOwner", now, |_| {}).await;
    ensure_queue(&host).await.unwrap();
    for i in 0..60u64 {
        let key = if i == 0 { "zzz-oldest".to_string() } else { format!("a{i:03}") };
        let queued_at = if i == 0 { now - 1_000 } else { now - 500 + i };
        let row =
            queued_row(&key, &wanted.intent_id, "rec_w", "did:key:zRemoteInbox", queued_at, now);
        store::put_json(&host, NOTIFY_QUEUE, &key, &row).await.unwrap();
    }
    run_queue(&host, &settings, now).await;
    let keys: Vec<String> = host
        .tracked_calls()
        .iter()
        .map(|call| call.options.as_ref().unwrap().idempotency_key.clone().unwrap())
        .collect();
    assert_eq!(keys.first().map(String::as_str), Some("zzz-oldest"));
}

#[tokio::test]
async fn a_day_limited_row_does_not_block_the_row_behind_it() {
    let host = TestHost::default();
    let settings = open_settings();
    let now = clock::now_secs();
    register_local_inbox(&host);
    let first = want("day-a", &["carpentry"], Some("did:key:zInboxA"), now + 3_600);
    let second = want("day-b", &["carpentry"], Some("did:key:zInboxB"), now + 3_600);
    seed_intent(&host, &first, "rec_wa", "did:key:zOwner", now, |_| {}).await;
    seed_intent(&host, &second, "rec_wb", "did:key:zOwner", now, |_| {}).await;
    ensure_queue(&host).await.unwrap();
    let day_key = "day:notify:did:key:zInboxA|did:key:zOwner";
    for _ in 0..20 {
        wire_slot::bump(&host, super::NOTIFY_STORE, day_key, now, 20, Window::Day).await.unwrap();
    }
    let limited = queued_row(
        "zzz-day-limited",
        &first.intent_id,
        "rec_wa",
        "did:key:zInboxA",
        now - 1_000,
        now,
    );
    let good = queued_row("a-good", &second.intent_id, "rec_wb", "did:key:zInboxB", now - 500, now);
    store::put_json(&host, NOTIFY_QUEUE, &limited.key, &limited).await.unwrap();
    store::put_json(&host, NOTIFY_QUEUE, &good.key, &good).await.unwrap();
    run_queue(&host, &settings, now).await;
    let keys: Vec<String> = host
        .tracked_calls()
        .iter()
        .map(|call| call.options.as_ref().unwrap().idempotency_key.clone().unwrap())
        .collect();
    assert_eq!(keys, vec!["a-good".to_string()]);
}

#[tokio::test]
async fn hidden_matched_offer_is_dropped_at_send() {
    let host = TestHost::default();
    let settings = open_settings();
    let now = clock::now_secs();
    register_local_inbox(&host);
    let (wid, wrec, oid, orec) = seed_pair(&host, now, "hidden", "did:key:zRemoteInbox").await;
    let envelope = format!("{{\"record\":\"{orec}\"}}");
    let req = request(&wid, &wrec, &oid, &orec, "did:key:zRemoteInbox", &envelope, now + 3_600);
    let mut counts = MatchingCounts::default();
    enqueue(&host, &req, &mut counts, now).await.unwrap();
    let key = search_index_key(&oid, 0);
    let row: Option<Value> = store::get_json(&host, SEARCH_INDEX, &key).await.unwrap();
    let mut row = row.unwrap();
    row["listed_until_secs"] = json!(now.saturating_sub(1));
    store::put_json(&host, SEARCH_INDEX, &key, &row).await.unwrap();
    run_queue(&host, &settings, now).await;
    assert!(host.tracked_calls().is_empty());
    assert!(queue_rows(&host).await.is_empty());
    assert_eq!(load_counts(&host).await.dropped_stale, 1);
}

#[tokio::test]
async fn hidden_matched_offer_for_a_member_is_dropped_at_send() {
    let host = TestHost::default();
    let settings = member_settings();
    let now = clock::now_secs();
    register_local_inbox(&host);
    let (wid, wrec, oid, orec) = seed_pair(&host, now, "hiddenmem", "did:key:zRemoteInbox").await;
    let authority = "did:key:hAuthority";
    let wanter = "did:key:zW9";
    let valid = member_row(authority, wanter, now - 10, now + 3_600, now);
    let seller = member_row(authority, "did:key:zSeller", now - 10, now + 3_600, now);
    store::put_json(&host, STATUS_CACHE, &cache_key(authority, wanter), &valid).await.unwrap();
    store::put_json(&host, STATUS_CACHE, &cache_key(authority, "did:key:zSeller"), &seller)
        .await
        .unwrap();
    let envelope = format!("{{\"record\":\"{orec}\"}}");
    let req = request(&wid, &wrec, &oid, &orec, "did:key:zRemoteInbox", &envelope, now + 3_600);
    let mut counts = MatchingCounts::default();
    enqueue(&host, &req, &mut counts, now).await.unwrap();
    let key = search_index_key(&oid, 0);
    let row: Option<Value> = store::get_json(&host, SEARCH_INDEX, &key).await.unwrap();
    let mut row = row.unwrap();
    row["listed_until_secs"] = json!(now.saturating_sub(1));
    store::put_json(&host, SEARCH_INDEX, &key, &row).await.unwrap();
    run_queue(&host, &settings, now).await;
    assert!(host.tracked_calls().is_empty());
    assert!(queue_rows(&host).await.is_empty());
    assert_eq!(load_counts(&host).await.dropped_stale, 1);
}

#[tokio::test]
async fn suspended_member_is_dropped_at_send() {
    let host = TestHost::default();
    let settings = member_settings();
    let now = clock::now_secs();
    register_local_inbox(&host);
    let (wid, wrec, oid, orec) = seed_pair(&host, now, "susp", "did:key:zRemoteInbox").await;
    let authority = "did:key:hAuthority";
    let wanter = "did:key:zW4";
    let seller = "did:key:zSeller";
    let valid = member_row(authority, wanter, now - 10, now + 3_600, now);
    let suspended = member_row(authority, seller, 0, 0, now);
    store::put_json(&host, STATUS_CACHE, &cache_key(authority, wanter), &valid).await.unwrap();
    store::put_json(&host, STATUS_CACHE, &cache_key(authority, seller), &suspended).await.unwrap();
    let envelope = format!("{{\"record\":\"{orec}\"}}");
    let req = request(&wid, &wrec, &oid, &orec, "did:key:zRemoteInbox", &envelope, now + 3_600);
    let mut counts = MatchingCounts::default();
    enqueue(&host, &req, &mut counts, now).await.unwrap();
    run_queue(&host, &settings, now).await;
    assert!(host.tracked_calls().is_empty());
    assert!(queue_rows(&host).await.is_empty());
    assert_eq!(load_counts(&host).await.dropped_stale, 1);
}

#[tokio::test]
async fn same_node_rate_limited_waits_for_tomorrow_without_a_stop() {
    let host = TestHost::default();
    let settings = open_settings();
    let now = clock::now_secs();
    register_local_inbox(&host);
    host.on_call("inbox", "inbox.notify", |_| {
        Err(ProxyError::Callee(CalleeError {
            code: -32089,
            message: "{\"error\":{\"code\":-32089,\"message\":\"rate-limited\"}}".to_string(),
            data: None,
        }))
    });
    let (wid, wrec, oid, orec) = seed_pair(&host, now, "ratelimit", LOCAL_INBOX).await;
    let envelope = format!("{{\"record\":\"{orec}\"}}");
    let req = request(&wid, &wrec, &oid, &orec, LOCAL_INBOX, &envelope, now + 3_600);
    enqueue(&host, &req, &mut MatchingCounts::default(), now).await.unwrap();
    let more = run_queue(&host, &settings, now).await;
    assert!(!more, "a row waiting for tomorrow does not set again");
    let rows = queue_rows(&host).await;
    assert_eq!(rows[0].state, QueueState::Queued);
    assert!(!rows[0].stopped);
    assert_eq!(rows[0].not_before_secs, (now / DAY_SECS + 1) * DAY_SECS);
    assert!(!stop_is_active(&host, LOCAL_INBOX, &wid, &wrec, now + 10).await.unwrap());
}

#[tokio::test]
async fn a_failed_send_recheck_waits_before_it_is_due_again() {
    let host = TestHost::default();
    let settings = open_settings();
    let now = clock::now_secs();
    register_local_inbox(&host);
    let (wid, wrec, oid, orec) =
        seed_pair(&host, now, "recheck-fail", "did:key:zRemoteInbox").await;
    let envelope = format!("{{\"record\":\"{orec}\"}}");
    let req = request(&wid, &wrec, &oid, &orec, "did:key:zRemoteInbox", &envelope, now + 3_600);
    let mut counts = MatchingCounts::default();
    enqueue(&host, &req, &mut counts, now).await.unwrap();
    host.fail_read(PUBLICATIONS, &orec);
    let more = run_queue(&host, &settings, now).await;
    assert!(!more, "a failed send waits before it is due again");
    assert!(host.tracked_calls().is_empty());
    let rows = queue_rows(&host).await;
    assert_eq!(rows[0].state, QueueState::Queued);
    assert_eq!(rows[0].tries, 1);
    assert!(rows[0].not_before_secs >= now + 60);
    run_queue(&host, &settings, rows[0].not_before_secs).await;
    assert_eq!(host.tracked_calls().len(), 1);
}
