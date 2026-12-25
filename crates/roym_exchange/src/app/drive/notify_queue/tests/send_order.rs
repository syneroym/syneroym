use syneroym_roym_core::{
    clock, store,
    testing::TestHost,
    wire_slot::{self, Window},
};

use super::{QueueRow, QueueState, ensure_queue, register_local_inbox, run_queue, sent_row};
use crate::app::{
    NOTIFY_QUEUE,
    matching_jobs::tests::{open_settings, seed_intent, want},
};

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
        wire_slot::bump(&host, super::super::NOTIFY_STORE, day_key, now, 20, Window::Day)
            .await
            .unwrap();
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
