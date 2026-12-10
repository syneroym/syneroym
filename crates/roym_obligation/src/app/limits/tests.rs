//! The slot table, the junk counter and the send pace.

use syneroym_roym_core::{clock, testing::TestHost};

use super::{self as limits, BUCKET_SECS, JUNK_LIMIT, SLOT_COUNT, SLOT_LIMIT};
use crate::app::store::COUNTERS;

fn host() -> TestHost {
    let host = TestHost::default();
    host.set_now(clock::now_secs());
    host
}

fn callers_in_one_slot(salt: &[u8]) -> (String, String) {
    let mut seen: std::collections::HashMap<u16, String> = std::collections::HashMap::new();
    for n in 0..100_000 {
        let did = format!("did:key:zCaller{n}");
        let slot = limits::slot(salt, &did);
        if let Some(first) = seen.get(&slot) {
            return (first.clone(), did);
        }
        seen.insert(slot, did);
    }
    unreachable!("two callers must share a slot inside 100,000 tries")
}

#[tokio::test]
async fn a_caller_is_refused_after_sixty_calls_in_its_slot() {
    let host = host();
    let now = clock::now_secs();
    for _ in 0..SLOT_LIMIT {
        assert!(limits::take_slot(&host, "did:key:zCaller", now).await.is_ok());
    }
    let refused = limits::take_slot(&host, "did:key:zCaller", now).await.unwrap_err();
    assert_eq!(refused.error.unwrap().message, "rate-limited");

    // The next hour bucket starts the count again.
    assert!(limits::take_slot(&host, "did:key:zCaller", now + BUCKET_SECS).await.is_ok());
}

#[tokio::test]
async fn two_callers_in_one_slot_share_the_sixty() {
    let host = host();
    let now = clock::now_secs();
    let salt = limits::salt(&host).await.unwrap();
    let (first, second) = callers_in_one_slot(&salt);

    for _ in 0..SLOT_LIMIT {
        assert!(limits::take_slot(&host, &first, now).await.is_ok());
    }
    assert!(limits::take_slot(&host, &second, now).await.is_err());
}

#[tokio::test]
async fn ten_thousand_callers_keep_at_most_one_slot_row_each_and_a_new_one_is_accepted() {
    let host = host();
    let now = clock::now_secs();
    for n in 0..10_000 {
        let did = format!("did:key:zCaller{n}");
        assert!(limits::take_slot(&host, &did, now).await.is_ok(), "caller {n}");
    }
    let slot_rows = host
        .stored_rows(COUNTERS)
        .into_iter()
        .filter(|(id, _)| id.starts_with("count:slot:"))
        .count();
    assert!(slot_rows <= SLOT_COUNT as usize, "{slot_rows} slot rows for {} slots", SLOT_COUNT);
    // Every row exists, but none is full, so a fresh caller in any slot is
    // still accepted.
    assert!(limits::take_slot(&host, "did:key:zNewCaller", now).await.is_ok());
}

#[tokio::test]
async fn the_junk_limit_is_one_hundred_for_the_whole_node() {
    let host = host();
    let now = clock::now_secs();
    for _ in 0..JUNK_LIMIT {
        assert!(limits::take_junk(&host, now).await.is_ok());
    }
    assert!(limits::take_junk(&host, now).await.is_err());
}

#[tokio::test]
async fn the_salt_is_made_once_and_the_same_caller_keeps_its_slot() {
    let host = host();
    let first = limits::salt(&host).await.unwrap();
    let second = limits::salt(&host).await.unwrap();
    assert_eq!(first, second);
    assert_eq!(first.len(), 32);
    assert_eq!(limits::slot(&first, "did:key:zCaller"), limits::slot(&second, "did:key:zCaller"));
    assert!(u64::from(limits::slot(&first, "did:key:zCaller")) < SLOT_COUNT);
}

#[tokio::test]
async fn sends_to_one_target_are_capped_at_thirty_an_hour() {
    let host = host();
    let now = clock::now_secs();
    for _ in 0..limits::SEND_LIMIT {
        assert!(limits::take_send(&host, "did:key:zIssuer", now).await.unwrap());
    }
    assert!(!limits::take_send(&host, "did:key:zIssuer", now).await.unwrap());
    // Another target has its own pace.
    assert!(limits::take_send(&host, "did:key:zOther", now).await.unwrap());
}
