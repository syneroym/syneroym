use syneroym_roym_core::{
    method::inbox::{ListInput, MarkSeenInput, Notification, NotifyKey, NotifyRole},
    store,
};

use super::{MAX_LIST_BYTES, list, mark_seen};
use crate::app::{
    NOTIFICATIONS, ensure_notifications,
    tests::{actor, current_time, owner_host},
};

fn notification(
    id: &str,
    received_at_secs: u64,
    matched: String,
    valid_until_secs: u64,
) -> Notification {
    Notification {
        id: id.to_string(),
        key: NotifyKey {
            want_id: "int_w".to_string(),
            offering_id: "int_o".to_string(),
            offering_record_id: "rec_o".to_string(),
        },
        role: NotifyRole::Wanter,
        own_intent_id: "int_w".to_string(),
        own_issuer: "did:key:zOwner".to_string(),
        matched,
        source_exchange: "did:key:zEx".to_string(),
        caller: "internal".to_string(),
        received_at_secs,
        valid_until_secs,
        seen: false,
    }
}

#[tokio::test]
async fn list_is_newest_first_reports_unseen_and_marks_seen() {
    let host = owner_host(&actor(1));
    ensure_notifications(&host).await.unwrap();
    let now = current_time();
    for (id, at) in [("a", now - 30), ("b", now - 10), ("c", now - 20)] {
        let row = notification(id, at, "{}".to_string(), now + 86_400);
        store::put_json(&host, NOTIFICATIONS, id, &row).await.unwrap();
    }
    let expired = notification("expired", now, "{}".to_string(), now - 1);
    store::put_json(&host, NOTIFICATIONS, "expired", &expired).await.unwrap();

    let out = list(&host, ListInput::default()).await.unwrap();
    let ids: Vec<&str> = out.items.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, ["b", "c", "a"]);
    assert_eq!(out.unseen, 3);

    mark_seen(&host, MarkSeenInput { ids: vec!["b".to_string(), "a".to_string()] }).await.unwrap();
    let after = list(&host, ListInput::default()).await.unwrap();
    assert_eq!(after.unseen, 1);
    assert!(after.items.iter().find(|row| row.id == "b").unwrap().seen);
    assert!(!after.items.iter().find(|row| row.id == "c").unwrap().seen);
}

#[tokio::test]
async fn large_rows_stop_at_the_byte_cap_and_page_with_next_after() {
    let host = owner_host(&actor(1));
    ensure_notifications(&host).await.unwrap();
    let now = current_time();
    let big = "a".repeat(40 * 1024);
    for i in 0..100u64 {
        let id = format!("id_{i:03}");
        let row = notification(&id, now + i, big.clone(), now + 86_400);
        store::put_json(&host, NOTIFICATIONS, &id, &row).await.unwrap();
    }
    let mut seen: Vec<String> = Vec::new();
    let mut after: Option<String> = None;
    let mut pages = 0;
    loop {
        pages += 1;
        let out = list(&host, ListInput { after: after.clone(), limit: Some(100) }).await.unwrap();
        let size = serde_json::to_string(&out).unwrap().len();
        assert!(size <= MAX_LIST_BYTES, "page was {size} bytes");
        seen.extend(out.items.iter().map(|row| row.id.clone()));
        match out.next_after {
            Some(cursor) => after = Some(cursor),
            None => break,
        }
        assert!(pages < 20, "paging did not finish");
    }
    assert_eq!(seen.len(), 100);
    assert_eq!(seen.first().map(String::as_str), Some("id_099"));
    assert_eq!(seen.last().map(String::as_str), Some("id_000"));
}

#[tokio::test]
async fn mark_seen_refuses_more_than_its_bound() {
    let host = owner_host(&actor(1));
    ensure_notifications(&host).await.unwrap();
    let ids: Vec<String> = (0..101).map(|i| format!("id_{i}")).collect();
    let err = mark_seen(&host, MarkSeenInput { ids }).await.unwrap_err();
    assert!(err.error.is_some());
}

#[tokio::test]
async fn a_removed_cursor_row_still_gives_the_next_position_and_zero_limit_is_refused() {
    let host = owner_host(&actor(1));
    ensure_notifications(&host).await.unwrap();
    let now = current_time();
    for (id, at) in [("newest", now - 1), ("middle", now - 2), ("oldest", now - 3)] {
        let row = notification(id, at, "{}".to_string(), now + 86_400);
        store::put_json(&host, NOTIFICATIONS, id, &row).await.unwrap();
    }
    let refused = list(&host, ListInput { after: None, limit: Some(0) }).await.unwrap_err();
    assert!(refused.error.is_some());

    let first = list(&host, ListInput { after: None, limit: Some(2) }).await.unwrap();
    let cursor = first.next_after.expect("a cursor for the rest");
    assert_eq!(first.items[0].id, "newest");
    assert_eq!(first.items[1].id, "middle");
    host.remove_storage_row(NOTIFICATIONS, "middle");
    let next = list(&host, ListInput { after: Some(cursor), limit: Some(1) }).await.unwrap();
    assert_eq!(next.items[0].id, "oldest");
}

#[tokio::test]
async fn an_unreadable_cursor_is_refused() {
    let host = owner_host(&actor(1));
    ensure_notifications(&host).await.unwrap();
    let now = current_time();
    let row = notification("row", now, "{}".to_string(), now + 86_400);
    store::put_json(&host, NOTIFICATIONS, "row", &row).await.unwrap();
    let refused =
        list(&host, ListInput { after: Some("row".to_string()), limit: None }).await.unwrap_err();
    assert_eq!(
        refused.error.unwrap().message,
        "invalid cursor: use next_after from the previous answer"
    );
}
