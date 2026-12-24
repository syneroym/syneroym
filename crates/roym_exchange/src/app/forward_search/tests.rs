use serde_json::{Value, json};
use syneroym_app_host::types::invocation::CallerOrigin;
use syneroym_roym_core::{clock, envelope::Request, store, testing::TestHost};

mod asking;

use super::{delete_old_permits, take_forward_permit};
use crate::app::{NODE_STATE, WIRE_SLOTS, drive, invoke};

const FRIEND: &str = "did:key:zFriend";

fn host_called_by(caller: &str) -> TestHost {
    let host = TestHost::default();
    host.set_now(clock::now_secs());
    host.set_service_id("did:key:zOwnExchange");
    host.set_caller_origin(CallerOrigin::Verified(caller.to_string()));
    host
}

fn search(extra: Value) -> Request {
    let mut params = json!({ "query": {} });
    for (key, value) in extra.as_object().unwrap() {
        params[key] = value.clone();
    }
    Request { method: "exchange.search".to_string(), params }
}

fn counter_ids(host: &TestHost, prefix: &str) -> usize {
    host.stored_rows(WIRE_SLOTS).iter().filter(|(id, _)| id.starts_with(prefix)).count()
}

#[tokio::test]
async fn a_forwarded_search_is_limited_by_the_minute_and_not_by_the_hour() {
    let host = host_called_by(FRIEND);
    let forwarded = || search(json!({ "visited": [FRIEND], "hops": 0 }));
    for _ in 0..60 {
        let resp = invoke(&host, forwarded()).await;
        assert!(resp.error.is_none(), "{resp:?}");
    }
    let refused = invoke(&host, forwarded()).await.error.expect("the 61st is refused");
    assert_eq!(refused.message, "rate-limited");
    assert_eq!(counter_ids(&host, "count:slot:"), 0);
    assert_eq!(counter_ids(&host, "count:min:fwd:"), 1);
}

#[tokio::test]
async fn only_a_search_the_caller_passed_on_gets_the_minute_limit() {
    for extra in [
        json!({}),
        json!({ "visited": ["did:key:zSomeoneElse"] }),
        json!({ "visited": [FRIEND], "hops": 1 }),
        json!({ "visited": [FRIEND], "hops": "none" }),
    ] {
        let host = host_called_by(FRIEND);
        let _ = invoke(&host, search(extra.clone())).await;
        assert_eq!(counter_ids(&host, "count:slot:"), 1, "{extra}");
        assert_eq!(counter_ids(&host, "count:min:"), 0, "{extra}");
    }
}

#[tokio::test]
async fn one_forwarded_search_starts_in_each_time_step() {
    let host = TestHost::default();
    let now = 1_800_000_000;
    assert!(take_forward_permit(&host, now).await);
    assert!(!take_forward_permit(&host, now + 1).await);
    assert!(take_forward_permit(&host, now + 2).await);
    delete_old_permits(&host, now + 2).await.unwrap();
    let ids: Vec<String> = host.stored_rows(NODE_STATE).into_iter().map(|(id, _)| id).collect();
    assert_eq!(ids, vec![format!("forward-start:{}", (now + 2) / 2)]);
}

#[tokio::test]
async fn the_drive_deletes_old_permits_and_keeps_the_other_node_rows() {
    let host = TestHost::default();
    let now = clock::now_secs();
    host.set_now(now);
    assert!(take_forward_permit(&host, now - 100).await);
    store::put_json(&host, NODE_STATE, "marker", &json!({ "at_secs": now })).await.unwrap();
    let _ = drive::drive_until(&host, clock::now_ms() as u64 + 5_000).await;
    let ids: Vec<String> = host.stored_rows(NODE_STATE).into_iter().map(|(id, _)| id).collect();
    assert!(ids.iter().any(|id| id == "marker"), "{ids:?}");
    assert!(!ids.iter().any(|id| id.starts_with("forward-start:")), "{ids:?}");
}
