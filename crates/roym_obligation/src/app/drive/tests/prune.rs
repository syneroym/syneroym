use syneroym_roym_core::{method::NoParams, testing::TestHost};

use super::{now, put};
use crate::app::{
    drive,
    store::{COUNTERS, CounterRow},
    tests::stored_rows_of,
};

#[tokio::test]
async fn the_drive_deletes_old_counter_rows_and_stops_at_five_hundred() {
    let host = TestHost::default();
    host.set_now(now());
    let old_bucket = now() / 3_600 - 1;
    for n in 0..520 {
        put(&host, COUNTERS, &format!("count:slot:{n}:{old_bucket}"), &CounterRow { n: 1 });
    }
    let current =
        put(&host, COUNTERS, &format!("count:slot:1:{}", now() / 3_600), &CounterRow { n: 2 });

    // The current-bucket row is examined and uses one of the 500 slots.
    let first = drive::drive(&host, NoParams {}).await.unwrap();
    assert_eq!(first.deleted, 499);
    let left = stored_rows_of(&host, COUNTERS);
    assert_eq!(left.len(), 23);
    assert!(left.contains(&current));
    assert!(left.iter().any(|id| id == "prune_after"), "the resume row waits with counters");

    let second = drive::drive(&host, NoParams {}).await.unwrap();
    assert_eq!(second.deleted, 21);
    assert_eq!(stored_rows_of(&host, COUNTERS), vec![current]);
}

#[tokio::test]
async fn the_drive_reaches_old_rows_past_more_than_five_hundred_current_rows() {
    let host = TestHost::default();
    let now = now();
    host.set_now(now);
    let current = now / 3_600;
    for n in 0..501 {
        put(&host, COUNTERS, &format!("count:slot:a{n:04}:{current}"), &CounterRow { n: 1 });
    }
    let old_id = format!("count:slot:z:{}", current - 5);
    put(&host, COUNTERS, &old_id, &CounterRow { n: 1 });

    let first = drive::drive_at(&host, now).await.unwrap();
    assert_eq!(first.deleted, 0, "the first drive stops inside the current rows");
    assert!(stored_rows_of(&host, COUNTERS).iter().any(|id| id == &old_id));
    let second = drive::drive_at(&host, now).await.unwrap();
    assert_eq!(second.deleted, 1, "the next drive continues from the saved cursor");
    assert!(!stored_rows_of(&host, COUNTERS).iter().any(|id| id == &old_id));
}
