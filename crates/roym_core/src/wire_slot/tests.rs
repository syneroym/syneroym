use syneroym_app_host::{AppDataLayer, types::data_layer::RecordWriteValue};

use crate::{
    testing::TestHost,
    wire_slot::{
        self, CounterRow, HOUR_SECS, MINUTE_SECS, SLOT_COUNT, SlotStore, Window, counter_key,
        create_rows, delete_old_counters, get_row, put_row, row_bytes, slot, take_slot,
    },
};

const TEST_STORE: SlotStore =
    SlotStore { settings: "settings", salt_id: "salt", counters: "counters" };

fn host() -> TestHost {
    let host = TestHost::default();
    host.set_now(1_800_000_000);
    host
}

#[tokio::test]
async fn slot_is_stable_for_a_salt_and_bump_refuses_at_the_limit() {
    let host = host();
    let now = host.now();
    let salt = wire_slot::salt(&host, TEST_STORE).await.unwrap();
    let again = wire_slot::salt(&host, TEST_STORE).await.unwrap();
    assert_eq!(salt, again);
    assert_eq!(slot(&salt, "did:key:zA"), slot(&again, "did:key:zA"));
    assert!(u64::from(slot(&salt, "did:key:zA")) < SLOT_COUNT);

    for _ in 0..3 {
        take_slot(&host, TEST_STORE, "did:key:zA", 3, now).await.unwrap();
    }
    let refused = take_slot(&host, TEST_STORE, "did:key:zA", 3, now).await.unwrap_err();
    let err = refused.error.unwrap();
    assert_eq!(err.code, -32602);
    assert_eq!(err.message, "rate-limited");
    assert!(err.data.is_none());
    take_slot(&host, TEST_STORE, "did:key:zA", 3, now + HOUR_SECS).await.unwrap();
}

#[tokio::test]
async fn day_counter_refusal_uses_the_shared_shape() {
    let host = host();
    let now = host.now();
    bump_day(&host, now, 2).await;
    let refused =
        wire_slot::bump(&host, TEST_STORE, "day:x", now, 1, Window::Day).await.unwrap_err();
    let err = refused.error.unwrap();
    assert_eq!(err.code, -32602);
    assert_eq!(err.message, "rate-limited");
    assert!(err.data.is_none());
}

async fn bump_day(host: &TestHost, now: u64, limit: u64) {
    wire_slot::bump(host, TEST_STORE, "day:x", now, limit, Window::Day).await.unwrap();
}

#[tokio::test]
async fn the_minute_window_counts_and_starts_again_in_the_next_minute() {
    let host = host();
    let now = host.now();
    for _ in 0..2 {
        wire_slot::bump(&host, TEST_STORE, "min:x", now, 2, Window::Minute).await.unwrap();
    }
    let refused =
        wire_slot::bump(&host, TEST_STORE, "min:x", now, 2, Window::Minute).await.unwrap_err();
    assert!(wire_slot::is_rate_limited(&refused));
    wire_slot::bump(&host, TEST_STORE, "min:x", now + MINUTE_SECS, 2, Window::Minute)
        .await
        .unwrap();
}

#[tokio::test]
async fn prune_deletes_old_minute_rows_and_keeps_the_current_one() {
    let host = host();
    let now = host.now();
    let current = now / MINUTE_SECS;
    let old_id = counter_key("min:x", current - 1);
    let current_id = counter_key("min:x", current);
    for id in [&old_id, &current_id] {
        put_row(&host, TEST_STORE.counters, id, &CounterRow { n: 1 }).await.unwrap();
    }
    assert_eq!(delete_old_counters(&host, TEST_STORE, now, 10).await.unwrap(), 1);
    let rows = host.stored_rows(TEST_STORE.counters);
    assert!(rows.iter().any(|(id, _)| id == &current_id));
    assert!(!rows.iter().any(|(id, _)| id == &old_id));
}

#[tokio::test]
async fn old_buckets_are_deleted_in_bounded_pages() {
    let host = host();
    let now = host.now();
    let old = now / HOUR_SECS - 5;
    for n in 0..5 {
        let id = counter_key(&format!("slot:{n}"), old);
        put_row(&host, TEST_STORE.counters, &id, &CounterRow { n: 1 }).await.unwrap();
    }
    let deleted = delete_old_counters(&host, TEST_STORE, now, 3).await.unwrap();
    assert_eq!(deleted, 3);
    let left = host
        .stored_rows(TEST_STORE.counters)
        .into_iter()
        .filter(|(id, _)| id.ends_with(&old.to_string()))
        .count();
    assert_eq!(left, 2);
    let deleted = delete_old_counters(&host, TEST_STORE, now, 10).await.unwrap();
    assert_eq!(deleted, 2);
}

#[tokio::test]
async fn a_racing_salt_write_keeps_one_salt() {
    let host = host();
    let store = TEST_STORE;
    wire_slot::salt(&host, store).await.unwrap();
    let row: Option<SaltRowView> = get_row(&host, store.settings, store.salt_id).await.unwrap();
    let row = row.expect("salt row exists");

    let candidate = row_bytes(&SaltRowView { salt_hex: "00".repeat(32) }).unwrap();
    let clash = create_rows(&host, store.settings, vec![(store.salt_id.to_string(), candidate)])
        .await
        .unwrap();
    assert_eq!(clash.as_deref(), Some(store.salt_id));
    let kept: Option<SaltRowView> = get_row(&host, store.settings, store.salt_id).await.unwrap();
    assert_eq!(kept.unwrap().salt_hex, row.salt_hex);
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct SaltRowView {
    salt_hex: String,
}

#[tokio::test]
async fn prune_resumes_after_the_last_examined_row() {
    let host = host();
    let now = host.now();
    let current = now / HOUR_SECS;
    for n in 0..3 {
        let id = counter_key(&format!("slot:a{n}"), current);
        put_row(&host, TEST_STORE.counters, &id, &CounterRow { n: 1 }).await.unwrap();
    }
    let old_id = counter_key("slot:b0", current - 5);
    put_row(&host, TEST_STORE.counters, &old_id, &CounterRow { n: 1 }).await.unwrap();

    assert_eq!(delete_old_counters(&host, TEST_STORE, now, 3).await.unwrap(), 0);
    let rows = host.stored_rows(TEST_STORE.counters);
    assert!(rows.iter().any(|(id, _)| id == &old_id), "the first run stops at the current rows");
    assert!(rows.iter().any(|(id, _)| id == "prune_after"), "the cursor row is kept with counters");
    assert_eq!(delete_old_counters(&host, TEST_STORE, now, 3).await.unwrap(), 1);
    let rows = host.stored_rows(TEST_STORE.counters);
    assert!(
        !rows.iter().any(|(id, _)| id == &old_id),
        "the next run continues after the saved cursor and deletes the old row"
    );
    assert!(
        !rows.iter().any(|(id, _)| id == "prune_after"),
        "the resume row is removed at the end of the collection"
    );
}

#[tokio::test]
async fn a_lost_salt_create_race_returns_the_winner_salt() {
    let host = host();
    let store = TEST_STORE;
    let winner = SaltRowView { salt_hex: "aa".repeat(32) };
    let payload = row_bytes(&winner).unwrap();
    let clash = create_rows(&host, store.settings, vec![(store.salt_id.to_string(), payload)])
        .await
        .unwrap();
    assert!(clash.is_none());
    let kept =
        super::resolve_salt_create(&host, store, vec![0xbb; 32], Some(store.salt_id.to_string()))
            .await
            .unwrap();
    assert_eq!(kept, vec![0xaa; 32]);
    let fresh = super::resolve_salt_create(&host, store, vec![0xcc; 32], None).await.unwrap();
    assert_eq!(fresh, vec![0xcc; 32]);
}

#[tokio::test]
async fn delete_stops_after_examining_max_rows() {
    let host = host();
    let now = host.now();
    let current = now / HOUR_SECS;
    for n in 0..10 {
        let id = counter_key(&format!("slot:{n}"), current);
        put_row(&host, TEST_STORE.counters, &id, &CounterRow { n: 1 }).await.unwrap();
    }
    let deleted = delete_old_counters(&host, TEST_STORE, now, 3).await.unwrap();
    assert_eq!(deleted, 0);
    assert_eq!(host.queries().len(), 1, "one page examines at most max rows");
    assert_eq!(host.queries()[0].1.limit, Some(3));
}

#[tokio::test]
async fn bounded_delete_skips_current_buckets() {
    let host = host();
    let now = host.now();
    let current = now / HOUR_SECS;
    let id = counter_key("slot:1", current);
    put_row(&host, TEST_STORE.counters, &id, &CounterRow { n: 4 }).await.unwrap();
    AppDataLayer::put(
        &host,
        TEST_STORE.counters.to_string(),
        RecordWriteValue { id: id.clone(), payload: br#"{"n":4}"#.to_vec() },
    )
    .await
    .unwrap();
    assert_eq!(delete_old_counters(&host, TEST_STORE, now, 10).await.unwrap(), 0);
    let kept: Option<CounterRow> = get_row(&host, TEST_STORE.counters, &id).await.unwrap();
    assert_eq!(kept.unwrap().n, 4);
}
