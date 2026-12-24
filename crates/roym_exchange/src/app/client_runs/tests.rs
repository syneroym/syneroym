use serde_json::json;
use syneroym_roym_core::{
    browse::{BrowseOutput, SourceError},
    clock,
    method::exchange::BrowseSourceInput,
    paging, store,
    testing::TestHost,
};
use syneroym_roym_federated_query::SourceReport;

use super::{errors_to_record, persist_find_results};
use crate::app::{SOURCES, browse_ops, client_sources::SourceRow, ensure_coll};

#[test]
fn errors_to_record_skips_not_started() {
    let reports = vec![
        SourceReport {
            source: "did:key:sOk".to_string(),
            verified: 5,
            refused: 0,
            truncated: false,
            error: None,
            parts: Vec::new(),
            friends: Vec::new(),
        },
        SourceReport {
            source: "did:key:sNotStarted".to_string(),
            verified: 0,
            refused: 0,
            truncated: false,
            error: Some(SourceError::NotStarted),
            parts: Vec::new(),
            friends: Vec::new(),
        },
        SourceReport {
            source: "did:key:sNotFound".to_string(),
            verified: 0,
            refused: 0,
            truncated: false,
            error: Some(SourceError::NotFound),
            parts: Vec::new(),
            friends: Vec::new(),
        },
        SourceReport {
            source: "did:key:sTimedOut".to_string(),
            verified: 0,
            refused: 0,
            truncated: false,
            error: Some(SourceError::TimedOut),
            parts: Vec::new(),
            friends: Vec::new(),
        },
    ];

    let to_record = errors_to_record(&reports);
    assert_eq!(to_record.len(), 2);
    assert_eq!(to_record[0], ("did:key:sNotFound", &SourceError::NotFound));
    assert_eq!(to_record[1], ("did:key:sTimedOut", &SourceError::TimedOut));
}

fn report(source: &str, error: Option<SourceError>) -> SourceReport {
    SourceReport {
        source: source.to_string(),
        verified: 0,
        refused: 0,
        truncated: false,
        error,
        parts: Vec::new(),
        friends: Vec::new(),
    }
}

async fn listed(host: &TestHost) -> Vec<SourceRow> {
    ensure_coll(host, SOURCES, &[]).await.unwrap();
    paging::query_all(host, SOURCES, None).await.unwrap()
}

#[tokio::test]
async fn a_search_never_adds_an_exchange_to_the_list() {
    let host = TestHost::default();
    let now = clock::now_secs();
    let reports =
        [report("did:key:zListed", None), report("did:key:zRemoved", Some(SourceError::TimedOut))];
    persist_find_results(&host, "run_1", now, &reports, &[], &[]).await;
    assert!(listed(&host).await.is_empty());

    let row = SourceRow {
        did: "did:key:zListed".to_string(),
        label: "Guild".to_string(),
        added_at_secs: 1,
        last_ok_secs: None,
        last_error: Some(SourceError::TimedOut),
    };
    store::put_json(&host, SOURCES, &row.did, &row).await.unwrap();
    persist_find_results(&host, "run_2", now, &reports, &[], &[]).await;
    let rows = listed(&host).await;
    assert_eq!(rows.len(), 1);
    assert_eq!((rows[0].last_ok_secs, rows[0].last_error.clone()), (Some(now), None));
}

#[tokio::test]
async fn searching_a_friend_directly_adds_no_exchange_to_the_list() {
    let host = TestHost::default();
    let friend = "did:key:z6MkpTHR8VNsBxYAAWHut2Geadd9jSwuBV8xRoAnwWsdvktH";
    let output = serde_json::to_string(&BrowseOutput::default()).unwrap();
    host.on_call(friend, "exchange.search", move |_| Ok(output.clone()));
    let input: BrowseSourceInput =
        serde_json::from_value(json!({ "source": friend, "query": {} })).unwrap();
    let answer = browse_ops::browse_source(&host, input).await;
    assert!(answer.is_ok(), "{answer:?}");
    assert!(listed(&host).await.is_empty());
}
