use syneroym_roym_core::browse::BrowseQuery;

use super::helpers::{
    FakeProxy, canned_browse_response, canned_browse_result, sign_offering_with_image,
    sign_offering_without_money, sign_ready_offering, sign_test_offering,
    sign_test_offering_with_issuer, sign_test_offering_with_translation, sign_test_want,
};
use crate::{Source, find};

fn source(address: &str) -> Source {
    Source { address: address.to_string() }
}

#[tokio::test]
async fn a_source_with_fifty_results_is_not_cut_to_ten() {
    let mut results = Vec::new();
    for i in 0..50 {
        let (intent_id, record_id, envelope) =
            sign_test_offering(&format!("slug-{i}"), &format!("Title {i}"), 1000);
        results.push(canned_browse_result(&intent_id, &record_id, &envelope, 1000));
    }
    let resp = canned_browse_response(results, Vec::new(), false);
    let proxy = FakeProxy::new(Ok(vec![Ok(resp)]));

    let res = find(&proxy, None, &[source("did:key:s1")], &BrowseQuery::default(), &[], 1000)
        .await
        .unwrap();
    assert_eq!(res.page.outcomes[0].verified, 50);
    assert_eq!(res.page.hits.len(), 50);
}

#[tokio::test]
async fn fifty_good_after_twenty_bad_stops_at_seventy_envelope_checks() {
    let forbidden = 20;
    let good = 50;
    let mut results = Vec::new();
    for i in 0..forbidden {
        let (intent_id, record_id, envelope) =
            sign_test_offering(&format!("bad-{i}"), &format!("Bad {i}"), 2000);
        let mut val: serde_json::Value = serde_json::from_str(&envelope).unwrap();
        val["payload"]["title"] = serde_json::json!("Tampered");
        results.push(canned_browse_result(&intent_id, &record_id, &val.to_string(), 2000));
    }
    for i in 0..good {
        let (intent_id, record_id, envelope) =
            sign_test_offering(&format!("good-{i}"), &format!("Good {i}"), 1000);
        results.push(canned_browse_result(&intent_id, &record_id, &envelope, 1000));
    }
    let resp = canned_browse_response(results, Vec::new(), false);
    let proxy = FakeProxy::new(Ok(vec![Ok(resp)]));

    let res = find(&proxy, None, &[source("did:key:s1")], &BrowseQuery::default(), &[], 1000)
        .await
        .unwrap();
    assert_eq!(res.page.outcomes[0].verified, 50);
    assert_eq!(res.page.outcomes[0].refused, 20);
    assert_eq!(res.page.hits.len(), 50);
    assert_eq!(res.page.refused.len(), 20);
}

#[tokio::test]
async fn fifty_good_stops_at_fifty_envelope_checks() {
    let mut results = Vec::new();
    for i in 0..60 {
        let (intent_id, record_id, envelope) =
            sign_test_offering(&format!("slug-{i}"), &format!("Title {i}"), 1000 + i as u64);
        results.push(canned_browse_result(&intent_id, &record_id, &envelope, 1000));
    }
    let resp = canned_browse_response(results, Vec::new(), false);
    let proxy = FakeProxy::new(Ok(vec![Ok(resp)]));

    let res = find(&proxy, None, &[source("did:key:s1")], &BrowseQuery::default(), &[], 1000 + 100)
        .await
        .unwrap();
    assert_eq!(res.page.outcomes[0].verified, 50);
    assert_eq!(res.page.hits.len(), 50);
    assert!(res.page.hits_truncated);
}

#[tokio::test]
async fn a_tampered_envelope_is_refused_evidence_not_a_hit() {
    let (intent_id, record_id, envelope) = sign_test_offering("slug-tamper", "Title", 1000);
    let mut val: serde_json::Value = serde_json::from_str(&envelope).unwrap();
    val["payload"]["title"] = serde_json::json!("Tampered Title");
    let result = canned_browse_result(&intent_id, &record_id, &val.to_string(), 1000);
    let resp = canned_browse_response(vec![result], Vec::new(), false);
    let proxy = FakeProxy::new(Ok(vec![Ok(resp)]));

    let res = find(&proxy, None, &[source("did:key:s1")], &BrowseQuery::default(), &[], 1000)
        .await
        .unwrap();
    assert_eq!(res.page.outcomes[0].verified, 0);
    assert_eq!(res.page.outcomes[0].refused, 1);
    assert!(res.page.hits.is_empty());
    assert_eq!(res.page.refused.len(), 1);
}

#[tokio::test]
async fn a_want_hit_is_refused() {
    let (intent_id, record_id, envelope) = sign_test_want("want-hit", "Rice", 1000);
    let result = canned_browse_result(&intent_id, &record_id, &envelope, 1000);
    let resp = canned_browse_response(vec![result], Vec::new(), false);
    let proxy = FakeProxy::new(Ok(vec![Ok(resp)]));

    let res = find(&proxy, None, &[source("did:key:s1")], &BrowseQuery::default(), &[], 1000)
        .await
        .unwrap();
    assert_eq!(res.page.outcomes[0].verified, 0);
    assert_eq!(res.page.outcomes[0].refused, 1);
    assert!(res.page.hits.is_empty());
    assert_eq!(res.page.refused[0].reason, "not-an-offering");
}

#[tokio::test]
async fn verified_hit_preserves_lang_and_translations() {
    let (intent_id, record_id, envelope) =
        sign_test_offering_with_translation("slug-lang", "Title", "hi", "शीर्षक", 1000);
    let result = canned_browse_result(&intent_id, &record_id, &envelope, 1000);
    let resp = canned_browse_response(vec![result], Vec::new(), false);
    let proxy = FakeProxy::new(Ok(vec![Ok(resp)]));

    let res = find(&proxy, None, &[source("did:key:s1")], &BrowseQuery::default(), &[], 1000)
        .await
        .unwrap();
    assert_eq!(res.page.hits.len(), 1);
    assert_eq!(res.page.hits[0].lang, "en");
    assert_eq!(res.page.hits[0].translations.len(), 1);
    assert_eq!(res.page.hits[0].translations[0].lang.as_str(), "hi");
    assert_eq!(res.page.hits[0].translations[0].title, "शीर्षक");
}

#[tokio::test]
async fn a_hit_says_whether_agree_as_listed_can_succeed() {
    let (ready_id, ready_rec, ready_env) = sign_ready_offering("ready", "Ready offer", 1000);
    let (plain_id, plain_rec, plain_env) = sign_test_offering("plain", "Plain offer", 1000);
    let results = vec![
        canned_browse_result(&ready_id, &ready_rec, &ready_env, 1000),
        canned_browse_result(&plain_id, &plain_rec, &plain_env, 1000),
    ];
    let resp = canned_browse_response(results, Vec::new(), false);
    let proxy = FakeProxy::new(Ok(vec![Ok(resp)]));

    let res = find(&proxy, None, &[source("did:key:s1")], &BrowseQuery::default(), &[], 1000)
        .await
        .unwrap();
    let ready = res.page.hits.iter().find(|h| h.intent_id == ready_id).expect("ready hit");
    let plain = res.page.hits.iter().find(|h| h.intent_id == plain_id).expect("plain hit");
    assert!(ready.can_agree_as_listed);
    assert!(!plain.can_agree_as_listed);
}

#[tokio::test]
async fn an_offering_without_money_cannot_be_agreed_as_listed() {
    let (intent_id, record_id, envelope) =
        sign_offering_without_money("no-money", "Free hedge trim", 1000);
    let result = canned_browse_result(&intent_id, &record_id, &envelope, 1000);
    let resp = canned_browse_response(vec![result], Vec::new(), false);
    let proxy = FakeProxy::new(Ok(vec![Ok(resp)]));

    let res = find(&proxy, None, &[source("did:key:s1")], &BrowseQuery::default(), &[], 1000)
        .await
        .unwrap();
    assert_eq!(res.page.outcomes[0].verified, 1);
    assert_eq!(res.page.hits.len(), 1);
    assert!(!res.page.hits[0].can_agree_as_listed);
}

#[tokio::test]
async fn a_merged_hit_carries_the_shop_address_and_first_thumbnail() {
    let (intent_id, record_id, envelope) =
        sign_offering_with_image("cotton-kurta", "Cotton kurta", 1000);
    let result = canned_browse_result(&intent_id, &record_id, &envelope, 1000);
    let resp = canned_browse_response(vec![result], Vec::new(), false);
    let proxy = FakeProxy::new(Ok(vec![Ok(resp)]));

    let res = find(&proxy, None, &[source("did:key:s1")], &BrowseQuery::default(), &[], 1000)
        .await
        .unwrap();
    let hit = &res.page.hits[0];
    assert_eq!(hit.shop_address.as_deref(), Some("did:key:sShop"));
    assert_eq!(hit.thumb_hash.as_deref(), Some("b".repeat(64).as_str()));
}

#[tokio::test]
async fn page_envelopes_carry_the_verified_record_on_the_page() {
    let key = syneroym_identity::Identity::generate().unwrap();
    let issuer = syneroym_identity::substrate::derive_did_key(&key.public_key());
    let (intent_id, record_id, envelope) =
        sign_test_offering_with_issuer(&key, &issuer, "shared-slug", "Version", 1000);
    let result = canned_browse_result(&intent_id, &record_id, &envelope, 1000);
    let resp = canned_browse_response(vec![result], Vec::new(), false);
    let proxy = FakeProxy::new(Ok(vec![Ok(resp)]));

    let res = find(&proxy, None, &[source("did:key:s1")], &BrowseQuery::default(), &[], 3000)
        .await
        .unwrap();
    assert_eq!(res.page.hits.len(), 1);
    assert_eq!(res.page_envelopes.len(), 1);
    assert_eq!(res.page_envelopes[0].0, record_id);
    assert_eq!(res.page_envelopes[0].1, envelope);
}

#[tokio::test]
async fn duplicate_versions_from_two_sources_verify_once_and_stay_one_hit() {
    let key = syneroym_identity::Identity::generate().unwrap();
    let issuer = syneroym_identity::substrate::derive_did_key(&key.public_key());
    let (intent_id, record_id_a, env_a) =
        sign_test_offering_with_issuer(&key, &issuer, "shared-slug", "Version A", 1000);
    let (_, record_id_b, env_b) =
        sign_test_offering_with_issuer(&key, &issuer, "shared-slug", "Version B", 2000);
    let resp_a = canned_browse_response(
        vec![canned_browse_result(&intent_id, &record_id_a, &env_a, 1000)],
        Vec::new(),
        false,
    );
    let resp_b = canned_browse_response(
        vec![canned_browse_result(&intent_id, &record_id_b, &env_b, 2000)],
        Vec::new(),
        false,
    );
    let proxy = FakeProxy::new(Ok(vec![Ok(resp_a), Ok(resp_b)]));

    let res = find(
        &proxy,
        None,
        &[source("did:key:sA"), source("did:key:sB")],
        &BrowseQuery::default(),
        &[],
        3000,
    )
    .await
    .unwrap();
    assert_eq!(res.page.hits.len(), 1);
    assert!(res.page.hits[0].versions_differ);
    assert_eq!(res.page.hits[0].sources.len(), 2);
    assert_eq!(res.page.hits[0].record_id, record_id_b);
    assert_eq!(res.page_envelopes.len(), 1);
    assert_eq!(res.page_envelopes[0].0, record_id_b);
}
