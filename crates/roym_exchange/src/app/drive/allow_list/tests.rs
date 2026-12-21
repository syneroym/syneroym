use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};

use serde_json::{Value, json};
use syneroym_app_host::types::proxy::ProxyError;
use syneroym_roym_core::{
    intent::IntentKind,
    method::{
        catalog::IntentGetOutput,
        exchange::PublishOutput,
        inbox::{MAX_ALLOWED_EXCHANGES, SetAllowedInput},
    },
    store,
    testing::TestHost,
};

use super::{
    super::super::{
        PUBLISHED_TO, SOURCES,
        client_sources::{AddSourceInput, PublishToSourceInput, add_source, publish_to_source},
        published_to::{self, PublishedToRow},
    },
    build_list, push,
};
use crate::app::NODE_STATE;

async fn source(host: &TestHost, did: &str) {
    store::put_json(host, SOURCES, did, &json!({ "did": did })).await.unwrap();
}

async fn published(host: &TestHost, address: &str, withdrawn: bool) {
    published_to::ensure_collection(host).await.unwrap();
    let row = PublishedToRow {
        intent_id: "int_1".to_string(),
        address: address.to_string(),
        kind: IntentKind::Offer,
        closes_at_secs: None,
        record_id: "rec_1".to_string(),
        published_at_secs: 10,
        checked_at_secs: 10,
        withdrawn,
        done: false,
        withdrawal: None,
    };
    let key = published_to::row_key("int_1", address);
    store::put_json(host, PUBLISHED_TO, &key, &row).await.unwrap();
}

fn capture_push(host: &TestHost) -> Arc<Mutex<Vec<Vec<String>>>> {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink = seen.clone();
    host.on_call("inbox", "inbox.set-allowed", move |params: String| {
        let input: SetAllowedInput = serde_json::from_str(&params).unwrap();
        sink.lock().unwrap().push(input.exchanges);
        Ok("{}".to_string())
    });
    seen
}

#[tokio::test]
async fn build_list_puts_sources_first_then_live_published_and_caps() {
    let host = TestHost::default();
    source(&host, "did:key:hB").await;
    source(&host, "did:key:hA").await;
    published(&host, "did:key:hZ", false).await;
    published(&host, "did:key:hA", false).await;
    published(&host, "did:key:hGone", true).await;
    let list = build_list(&host, None).await.unwrap();
    assert_eq!(list, ["did:key:hA", "did:key:hB", "did:key:hZ"]);
    let with_extra = build_list(&host, Some("did:key:hNew")).await.unwrap();
    assert!(with_extra.contains(&"did:key:hNew".to_string()));

    let capped = TestHost::default();
    for i in 0..300 {
        source(&capped, &format!("did:key:h{i:03}")).await;
    }
    let list = build_list(&capped, None).await.unwrap();
    assert_eq!(list.len(), MAX_ALLOWED_EXCHANGES);
    assert_eq!(list[0], "did:key:h000");
}

#[tokio::test]
async fn push_skips_within_an_hour_and_retries_after_a_failure() {
    let host = TestHost::default();
    source(&host, "did:key:hA").await;
    let seen = capture_push(&host);
    push(&host, None, 1_000).await.unwrap();
    push(&host, None, 1_000).await.unwrap();
    push(&host, None, 4_599).await.unwrap();
    assert_eq!(seen.lock().unwrap().len(), 1);
    push(&host, None, 4_600).await.unwrap();
    assert_eq!(seen.lock().unwrap().len(), 2);

    let calls = Arc::new(AtomicUsize::new(0));
    let count = calls.clone();
    host.on_call("inbox", "inbox.set-allowed", move |_| {
        count.fetch_add(1, Ordering::SeqCst);
        Err(ProxyError::Internal("down".to_string()))
    });
    source(&host, "did:key:hNew").await;
    assert!(push(&host, None, 4_601).await.is_err());
    let seen2 = capture_push(&host);
    push(&host, None, 4_602).await.unwrap();
    assert_eq!(seen2.lock().unwrap().len(), 1);
    assert!(
        store::get_json::<_, Value>(&host, NODE_STATE, "inbox_allow_list").await.unwrap().is_some()
    );
}

#[tokio::test]
async fn publish_to_source_pushes_the_new_target_before_the_remote_call() {
    let host = TestHost::default();
    let seen = capture_push(&host);
    host.on_call("catalog", "intent.get", |_| {
        let out = IntentGetOutput {
            envelope: "{}".to_string(),
            record_id: "rec_1".to_string(),
            intent_id: "int_1".to_string(),
            kind: IntentKind::Offer,
            status: syneroym_roym_core::intent::IntentStatus::Active,
            updated_at_secs: 1,
        };
        Ok(serde_json::to_string(&out).unwrap())
    });
    host.on_call("catalog", "storefront.get", |_| Ok("null".to_string()));
    host.on_call("did:key:hTarget", "exchange.publish", |_| {
        let out = PublishOutput {
            intent_id: "int_1".to_string(),
            record_id: Some("rec_1".to_string()),
            withdrawn: None,
        };
        Ok(serde_json::to_string(&out).unwrap())
    });
    let reply = publish_to_source(
        &host,
        PublishToSourceInput {
            source: "did:key:hTarget".to_string(),
            intent_id: "int_1".to_string(),
        },
    )
    .await
    .unwrap();
    assert_eq!(reply.intent_id, "int_1");
    let lists = seen.lock().unwrap();
    assert_eq!(lists.len(), 1);
    assert_eq!(lists[0], ["did:key:hTarget"]);
    let log = host.call_log();
    let inbox_pos = log
        .iter()
        .position(|call| call.calls.iter().any(|c| c.params.contains("inbox.set-allowed")))
        .expect("set-allowed call");
    let publish_pos = log
        .iter()
        .position(|call| {
            call.calls.iter().any(|c| c.method == "invoke" && c.params.contains("exchange.publish"))
        })
        .expect("publish call");
    assert!(inbox_pos < publish_pos, "allow-list push must come first");
}

#[tokio::test]
async fn add_and_remove_source_push_the_allow_list() {
    let host = TestHost::default();
    let seen = capture_push(&host);
    host.on_call("did:key:hSource", "exchange.info", |_| Ok(json!({ "result": null }).to_string()));
    add_source(&host, AddSourceInput { did: "did:key:hSource".to_string(), label: None })
        .await
        .unwrap();
    assert_eq!(
        seen.lock().unwrap().first().map(Vec::as_slice),
        Some(&["did:key:hSource".to_string()][..])
    );
    let _ = crate::app::client_sources::remove_source(
        &host,
        crate::app::DidInput { did: "did:key:hSource".to_string() },
    )
    .await
    .unwrap();
    assert_eq!(seen.lock().unwrap().last().map(Vec::as_slice), Some(&[][..]));
}
