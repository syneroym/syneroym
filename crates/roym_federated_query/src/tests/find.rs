use serde_json::json;
use syneroym_app_host::types::proxy::{CallTarget, CalleeError, ProxyError};
use syneroym_identity::{Identity, substrate};
use syneroym_roym_core::{
    browse::{
        BROWSE_CALL_CAP_BYTES, BrowseQuery, BrowseSort, PageRequest, PriceFilter, SourceError,
    },
    exchange, services,
};

use super::helpers::{
    FakeProxy, build_max_evidence, canned_browse_response, canned_browse_result, canned_pair,
    sign_max_payload_offering_with_issuer, sign_test_offering,
};
use crate::{FindError, Source, TrustedIssuer, find};

fn source(address: &str) -> Source {
    Source { address: address.to_string() }
}

fn query_with_text(text: &str) -> BrowseQuery {
    BrowseQuery { text: Some(text.to_string()), ..Default::default() }
}

#[tokio::test]
async fn each_call_is_built_like_a_browse_source() {
    let source = source("did:key:s1");
    let query = query_with_text("plumber");
    let resp = canned_browse_response(Vec::new(), Vec::new(), false);
    let proxy = FakeProxy::new(Ok(vec![Ok(resp)]));

    find(&proxy, None, &[source], &query, 0, &[], 1000).await.unwrap();

    let calls = proxy.calls();
    assert_eq!(calls.len(), 1);
    let req = &calls[0];
    match &req.target {
        CallTarget::Service(did) => assert_eq!(did, "did:key:s1"),
        other => panic!("expected Service target, got {other:?}"),
    }
    assert_eq!(req.interface, services::EXCHANGE.interface);
    assert_eq!(req.method, "invoke");

    let params_val: serde_json::Value = serde_json::from_str(&req.params).unwrap();
    let inner_str = params_val[0].as_str().unwrap();
    let inner: serde_json::Value = serde_json::from_str(inner_str).unwrap();
    assert_eq!(inner["method"], "exchange.search");
    assert_eq!(inner["params"]["query"]["text"], "plumber");
    assert_eq!(inner["params"]["query"]["thumbnails"], false);

    let opts = req.options.as_ref().unwrap();
    assert!(opts.idempotent);
    assert_eq!(opts.timeout_ms, Some(exchange::find_budget_ms(0)));
}

#[tokio::test]
async fn results_follow_the_source_order() {
    let s1 = source("did:key:s1");
    let s2 = source("did:key:s2");
    let resp1 = canned_browse_response(Vec::new(), Vec::new(), false);
    let resp2 = canned_browse_response(Vec::new(), Vec::new(), false);
    let proxy = FakeProxy::new(Ok(vec![Ok(resp1), Ok(resp2)]));

    let res = find(&proxy, None, &[s1, s2], &BrowseQuery::default(), 0, &[], 1000).await.unwrap();
    assert_eq!(res.page.outcomes.len(), 2);
    assert_eq!(res.page.outcomes[0].source, "did:key:s1");
    assert_eq!(res.page.outcomes[1].source, "did:key:s2");
}

#[tokio::test]
async fn a_missing_service_is_not_found() {
    let proxy = FakeProxy::new(Ok(vec![Err(ProxyError::ServiceNotFound("s1".to_string()))]));

    let res = find(&proxy, None, &[source("did:key:s1")], &BrowseQuery::default(), 0, &[], 1000)
        .await
        .unwrap();
    assert_eq!(res.page.outcomes[0].error, Some(SourceError::NotFound));
}

#[tokio::test]
async fn a_slow_call_is_timed_out() {
    let proxy = FakeProxy::new(Ok(vec![Err(ProxyError::TimedOut)]));

    let res = find(&proxy, None, &[source("did:key:s1")], &BrowseQuery::default(), 0, &[], 1000)
        .await
        .unwrap();
    assert_eq!(res.page.outcomes[0].error, Some(SourceError::TimedOut));
}

#[tokio::test]
async fn a_callee_error_is_refused_with_its_code() {
    let proxy = FakeProxy::new(Ok(vec![Err(ProxyError::Callee(CalleeError {
        code: -32602,
        message: "bad query".to_string(),
        data: None,
    }))]));

    let res = find(&proxy, None, &[source("did:key:s1")], &BrowseQuery::default(), 0, &[], 1000)
        .await
        .unwrap();
    assert_eq!(
        res.page.outcomes[0].error,
        Some(SourceError::Refused { code: -32602, message: "bad query".to_string() })
    );
}

#[tokio::test]
async fn another_proxy_error_is_refused_32603() {
    let proxy = FakeProxy::new(Ok(vec![Err(ProxyError::Internal("crash".to_string()))]));

    let res = find(&proxy, None, &[source("did:key:s1")], &BrowseQuery::default(), 0, &[], 1000)
        .await
        .unwrap();
    match &res.page.outcomes[0].error {
        Some(SourceError::Refused { code, .. }) => assert_eq!(*code, -32603),
        other => panic!("expected Refused with code -32603, got {other:?}"),
    }
}

#[tokio::test]
async fn a_reply_that_is_not_json_rpc_is_unreadable() {
    let proxy = FakeProxy::new(Ok(vec![Ok("plain html 404".to_string())]));

    let res = find(&proxy, None, &[source("did:key:s1")], &BrowseQuery::default(), 0, &[], 1000)
        .await
        .unwrap();
    match &res.page.outcomes[0].error {
        Some(SourceError::Unreadable { .. }) => {}
        other => panic!("expected Unreadable, got {other:?}"),
    }
}

#[tokio::test]
async fn a_json_rpc_error_is_refused() {
    let error_body = json!({
        "jsonrpc": "2.0",
        "error": { "code": -32000, "message": "denied by policy" },
        "id": null
    })
    .to_string();
    let proxy = FakeProxy::new(Ok(vec![Ok(error_body)]));

    let res = find(&proxy, None, &[source("did:key:s1")], &BrowseQuery::default(), 0, &[], 1000)
        .await
        .unwrap();
    assert_eq!(
        res.page.outcomes[0].error,
        Some(SourceError::Refused { code: -32000, message: "denied by policy".to_string() })
    );
}

#[tokio::test]
async fn results_that_do_not_parse_are_unreadable() {
    let bad_body = json!({
        "jsonrpc": "2.0",
        "result": { "results": "not an array", "truncated": false },
        "id": null
    })
    .to_string();
    let proxy = FakeProxy::new(Ok(vec![Ok(bad_body)]));

    let res = find(&proxy, None, &[source("did:key:s1")], &BrowseQuery::default(), 0, &[], 1000)
        .await
        .unwrap();
    match &res.page.outcomes[0].error {
        Some(SourceError::Unreadable { .. }) => {}
        other => panic!("expected Unreadable, got {other:?}"),
    }
}

#[tokio::test]
async fn a_reply_over_the_size_cap_is_unreadable_and_does_not_stop_the_others() {
    let s_huge = source("did:key:sHuge");
    let s_good = source("did:key:sGood");
    let huge_text = "x".repeat(BROWSE_CALL_CAP_BYTES + 1024);

    let (intent_id, record_id, envelope) = sign_test_offering("slug-good", "Good", 1000);
    let result = canned_browse_result(&intent_id, &record_id, &envelope, 1000);
    let good_text = canned_browse_response(vec![result], Vec::new(), false);

    let proxy = FakeProxy::new(Ok(vec![Ok(huge_text), Ok(good_text)]));

    let res =
        find(&proxy, None, &[s_huge, s_good], &BrowseQuery::default(), 0, &[], 1000).await.unwrap();
    assert_eq!(res.page.outcomes.len(), 2);
    assert_eq!(
        res.page.outcomes[0].error,
        Some(SourceError::Unreadable { reason: "reply too large".to_string() })
    );
    assert_eq!(res.page.outcomes[1].error, None);
    assert_eq!(res.page.outcomes[1].verified, 1);
    assert_eq!(res.page.hits.len(), 1);
}

#[tokio::test]
async fn a_fifty_result_maximum_evidence_reply_exceeds_size_cap_and_is_unreadable() {
    let issuer_key = Identity::generate().unwrap();
    let issuer_did = substrate::derive_did_key(&issuer_key.public_key());
    let member_did = issuer_did.clone();

    let mut results = Vec::new();
    for i in 0..50 {
        let (intent_id, record_id, envelope) = sign_max_payload_offering_with_issuer(
            &issuer_key,
            &issuer_did,
            &format!("max-slug-{i}"),
            &format!("Max Offering {i}"),
            1000,
        );
        results.push(canned_browse_result(&intent_id, &record_id, &envelope, 1000));
    }
    let evidence = build_max_evidence(&issuer_key, &issuer_did, &member_did, "int_x", 1000);
    let resp_text = canned_browse_response(
        results,
        vec![canned_pair(&member_did, &issuer_did, evidence)],
        true,
    );
    assert!(
        resp_text.len() > BROWSE_CALL_CAP_BYTES,
        "50-result response size {} should exceed 800 KiB",
        resp_text.len()
    );

    let proxy = FakeProxy::new(Ok(vec![Ok(resp_text)]));
    let res = find(
        &proxy,
        None,
        &[source("did:key:s1")],
        &BrowseQuery::default(),
        0,
        &[TrustedIssuer { issuer_did, label: "Guild".to_string() }],
        1000,
    )
    .await
    .unwrap();
    assert_eq!(
        res.page.outcomes[0].error,
        Some(SourceError::Unreadable { reason: "reply too large".to_string() })
    );
    assert_eq!(res.page.outcomes[0].verified, 0);
}

#[tokio::test]
async fn a_truncated_flag_that_is_not_a_boolean_is_unreadable() {
    let bad_trunc = json!({
        "jsonrpc": "2.0",
        "result": { "results": [], "truncated": { "results": "yes", "facets": false } },
        "id": null
    })
    .to_string();
    let proxy = FakeProxy::new(Ok(vec![Ok(bad_trunc)]));

    let res = find(&proxy, None, &[source("did:key:s1")], &BrowseQuery::default(), 0, &[], 1000)
        .await
        .unwrap();
    match &res.page.outcomes[0].error {
        Some(SourceError::Unreadable { .. }) => {}
        other => panic!("expected Unreadable, got {other:?}"),
    }
}

#[tokio::test]
async fn the_result_truncated_flag_is_reported_per_source() {
    let (l, r, env) = sign_test_offering("slug", "Title", 1000);
    let result = canned_browse_result(&l, &r, &env, 1000);
    let resp = canned_browse_response(vec![result], Vec::new(), true);
    let proxy = FakeProxy::new(Ok(vec![Ok(resp)]));

    let res = find(&proxy, None, &[source("did:key:s1")], &BrowseQuery::default(), 0, &[], 1000)
        .await
        .unwrap();
    assert!(res.page.outcomes[0].truncated);
}

#[tokio::test]
async fn a_source_with_no_results_still_reports_truncated() {
    let resp = canned_browse_response(Vec::new(), Vec::new(), true);
    let proxy = FakeProxy::new(Ok(vec![Ok(resp)]));

    let res = find(&proxy, None, &[source("did:key:s1")], &BrowseQuery::default(), 0, &[], 1000)
        .await
        .unwrap();
    assert_eq!(res.page.outcomes[0].verified, 0);
    assert!(res.page.outcomes[0].truncated);
}

#[tokio::test]
async fn a_refused_batch_marks_every_source_not_started() {
    let s1 = source("did:key:s1");
    let s2 = source("did:key:s2");

    let proxy1 = FakeProxy::new(Err(ProxyError::Internal("call-all busy".to_string())));
    let res1 =
        find(&proxy1, None, &[s1.clone(), s2.clone()], &BrowseQuery::default(), 0, &[], 1000)
            .await
            .unwrap();
    assert_eq!(res1.page.outcomes[0].error, Some(SourceError::NotStarted));
    assert_eq!(res1.page.outcomes[1].error, Some(SourceError::NotStarted));

    let proxy2 = FakeProxy::new(Err(ProxyError::UnsupportedTarget("too many calls".to_string())));
    let res2 = find(&proxy2, None, &[s1, s2], &BrowseQuery::default(), 0, &[], 1000).await.unwrap();
    assert_eq!(res2.page.outcomes[0].error, Some(SourceError::NotStarted));
    assert_eq!(res2.page.outcomes[1].error, Some(SourceError::NotStarted));
}

#[tokio::test]
async fn no_sources_makes_no_call() {
    let proxy = FakeProxy::new(Ok(Vec::new()));
    let res = find(&proxy, None, &[], &BrowseQuery::default(), 0, &[], 1000).await.unwrap();
    assert!(res.page.outcomes.is_empty());
    assert!(res.page.hits.is_empty());
    assert!(proxy.calls().is_empty());
}

#[tokio::test]
async fn more_than_max_sources_is_an_error_and_no_call_runs() {
    let sources: Vec<Source> = (0..9).map(|i| source(&format!("did:key:s{i}"))).collect();
    let proxy = FakeProxy::new(Ok(Vec::new()));

    let err =
        find(&proxy, None, &sources, &BrowseQuery::default(), 0, &[], 1000).await.unwrap_err();
    match err {
        FindError::TooManySources { count } => assert_eq!(count, 9),
        other => panic!("expected TooManySources, got {other:?}"),
    }
    assert!(proxy.calls().is_empty());
}

#[tokio::test]
async fn find_refuses_a_cursor_with_cursor_not_supported_and_clamps_page_size_and_keeps_sort() {
    let query = BrowseQuery {
        page: PageRequest { size: Some(99), cursor: Some("newest.1.int_a".to_string()) },
        ..Default::default()
    };
    let proxy = FakeProxy::new(Ok(Vec::new()));
    let err = find(&proxy, None, &[source("did:key:s1")], &query, 0, &[], 1000).await.unwrap_err();
    assert!(matches!(err, FindError::CursorNotSupported));

    let query = BrowseQuery {
        sort: BrowseSort::PriceDesc,
        price: Some(PriceFilter { currency: "EUR".to_string(), min_minor: None, max_minor: None }),
        page: PageRequest { size: Some(99), cursor: None },
        ..Default::default()
    };
    let resp = canned_browse_response(Vec::new(), Vec::new(), false);
    let proxy = FakeProxy::new(Ok(vec![Ok(resp)]));
    find(&proxy, None, &[source("did:key:s1")], &query, 0, &[], 1000).await.unwrap();
    let calls = proxy.calls();
    let params_val: serde_json::Value = serde_json::from_str(&calls[0].params).unwrap();
    let inner: serde_json::Value = serde_json::from_str(params_val[0].as_str().unwrap()).unwrap();
    assert_eq!(inner["params"]["query"]["page"]["size"], 50);
    assert_eq!(inner["params"]["query"]["sort"], "price-desc");
    assert_eq!(inner["params"]["query"]["thumbnails"], false);
}
