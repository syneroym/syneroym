use serde_json::{Value, json};
use syneroym_identity::{Identity, substrate};
use syneroym_roym_core::{
    area::Area,
    browse::{AreaMatch, BrowseQuery},
    intent::IntentKind,
};

use super::helpers::{
    FakeProxy, canned_browse_response, canned_browse_result, sign_offering_with_image,
    sign_offering_with_version, sign_offering_without_money, sign_ready_offering,
    sign_test_offering, sign_test_offering_with_issuer, sign_test_offering_with_translation,
    sign_test_want,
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

    let res = find(&proxy, None, &[source("did:key:s1")], &BrowseQuery::default(), 0, &[], 1000)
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
        let mut val: Value = serde_json::from_str(&envelope).unwrap();
        val["payload"]["title"] = json!("Tampered");
        results.push(canned_browse_result(&intent_id, &record_id, &val.to_string(), 2000));
    }
    for i in 0..good {
        let (intent_id, record_id, envelope) =
            sign_test_offering(&format!("good-{i}"), &format!("Good {i}"), 1000);
        results.push(canned_browse_result(&intent_id, &record_id, &envelope, 1000));
    }
    let resp = canned_browse_response(results, Vec::new(), false);
    let proxy = FakeProxy::new(Ok(vec![Ok(resp)]));

    let res = find(&proxy, None, &[source("did:key:s1")], &BrowseQuery::default(), 0, &[], 1000)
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
        let issued_at_secs = 1000 + i as u64;
        let (intent_id, record_id, envelope) =
            sign_test_offering(&format!("slug-{i}"), &format!("Title {i}"), issued_at_secs);
        results.push(canned_browse_result(&intent_id, &record_id, &envelope, issued_at_secs));
    }
    let resp = canned_browse_response(results, Vec::new(), false);
    let proxy = FakeProxy::new(Ok(vec![Ok(resp)]));

    let res =
        find(&proxy, None, &[source("did:key:s1")], &BrowseQuery::default(), 0, &[], 1000 + 100)
            .await
            .unwrap();
    assert_eq!(res.page.outcomes[0].verified, 50);
    assert_eq!(res.page.hits.len(), 50);
    assert!(res.page.hits_truncated);
}

#[tokio::test]
async fn a_tampered_envelope_is_refused_evidence_not_a_hit() {
    let (intent_id, record_id, envelope) = sign_test_offering("slug-tamper", "Title", 1000);
    let mut val: Value = serde_json::from_str(&envelope).unwrap();
    val["payload"]["title"] = json!("Tampered Title");
    let result = canned_browse_result(&intent_id, &record_id, &val.to_string(), 1000);
    let resp = canned_browse_response(vec![result], Vec::new(), false);
    let proxy = FakeProxy::new(Ok(vec![Ok(resp)]));

    let res = find(&proxy, None, &[source("did:key:s1")], &BrowseQuery::default(), 0, &[], 1000)
        .await
        .unwrap();
    assert_eq!(res.page.outcomes[0].verified, 0);
    assert_eq!(res.page.outcomes[0].refused, 1);
    assert!(res.page.hits.is_empty());
    assert_eq!(res.page.refused.len(), 1);
}

#[tokio::test]
async fn a_want_hit_is_checked_against_the_query_kind() {
    let (want_id, want_record, want_env) = sign_test_want("want-hit", "Rice", 1000);
    let want = canned_browse_result(&want_id, &want_record, &want_env, 1000);
    let want_query = BrowseQuery { kind: Some(IntentKind::Want), ..BrowseQuery::default() };
    let proxy =
        FakeProxy::new(Ok(vec![Ok(canned_browse_response(vec![want.clone()], Vec::new(), false))]));
    let res = find(&proxy, None, &[source("did:key:s1")], &want_query, 0, &[], 1000).await.unwrap();
    assert_eq!(res.page.outcomes[0].verified, 1);
    assert_eq!(res.page.hits.len(), 1);
    assert_eq!(res.page.hits[0].kind, IntentKind::Want);
    let view = res.page.hits[0].want.as_ref().expect("want fields");
    assert_eq!(view.closes_at_secs, 1000 + 86_400);
    assert_eq!(
        view.area,
        syneroym_roym_core::area::Area::Named { label: "Market".to_string(), code: None }
    );
    assert_eq!(view.gives.len(), 1);
    assert_eq!(view.budget.as_ref().map(|b| b.max_minor), Some(50_000));

    let proxy = FakeProxy::new(Ok(vec![Ok(canned_browse_response(vec![want], Vec::new(), false))]));
    let res = find(&proxy, None, &[source("did:key:s1")], &BrowseQuery::default(), 0, &[], 1000)
        .await
        .unwrap();
    assert!(res.page.hits.is_empty());
    assert_eq!(res.page.refused[0].reason, "not-an-offering");

    let (offer_id, offer_record, offer_env) = sign_test_offering("offer-hit", "Hedge", 1000);
    let offer = canned_browse_result(&offer_id, &offer_record, &offer_env, 1000);
    let proxy =
        FakeProxy::new(Ok(vec![Ok(canned_browse_response(vec![offer], Vec::new(), false))]));
    let res = find(&proxy, None, &[source("did:key:s1")], &want_query, 0, &[], 1000).await.unwrap();
    assert!(res.page.hits.is_empty());
    assert_eq!(res.page.refused[0].reason, "not-a-want");
}

#[tokio::test]
async fn verified_hit_preserves_lang_and_translations() {
    let (intent_id, record_id, envelope) =
        sign_test_offering_with_translation("slug-lang", "Title", "hi", "शीर्षक", 1000);
    let result = canned_browse_result(&intent_id, &record_id, &envelope, 1000);
    let resp = canned_browse_response(vec![result], Vec::new(), false);
    let proxy = FakeProxy::new(Ok(vec![Ok(resp)]));

    let res = find(&proxy, None, &[source("did:key:s1")], &BrowseQuery::default(), 0, &[], 1000)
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

    let res = find(&proxy, None, &[source("did:key:s1")], &BrowseQuery::default(), 0, &[], 1000)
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

    let res = find(&proxy, None, &[source("did:key:s1")], &BrowseQuery::default(), 0, &[], 1000)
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

    let res = find(&proxy, None, &[source("did:key:s1")], &BrowseQuery::default(), 0, &[], 1000)
        .await
        .unwrap();
    let hit = &res.page.hits[0];
    assert_eq!(hit.shop_address.as_deref(), Some("did:key:sShop"));
    assert_eq!(hit.thumb_hash.as_deref(), Some("b".repeat(64).as_str()));
}

#[tokio::test]
async fn page_envelopes_carry_the_verified_record_on_the_page() {
    let key = Identity::generate().unwrap();
    let issuer = substrate::derive_did_key(&key.public_key());
    let (intent_id, record_id, envelope) =
        sign_test_offering_with_issuer(&key, &issuer, "shared-slug", "Version", 1000);
    let result = canned_browse_result(&intent_id, &record_id, &envelope, 1000);
    let resp = canned_browse_response(vec![result], Vec::new(), false);
    let proxy = FakeProxy::new(Ok(vec![Ok(resp)]));

    let res = find(&proxy, None, &[source("did:key:s1")], &BrowseQuery::default(), 0, &[], 3000)
        .await
        .unwrap();
    assert_eq!(res.page.hits.len(), 1);
    assert_eq!(res.page_envelopes.len(), 1);
    assert_eq!(res.page_envelopes[0].0, record_id);
    assert_eq!(res.page_envelopes[0].1, envelope);
}

#[tokio::test]
async fn duplicate_versions_from_two_sources_verify_once_and_stay_one_hit() {
    let key = Identity::generate().unwrap();
    let issuer = substrate::derive_did_key(&key.public_key());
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
        0,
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

#[tokio::test]
async fn a_failed_copy_is_refused_for_its_own_source_and_the_next_copy_is_tried() {
    let key = Identity::generate().unwrap();
    let issuer = substrate::derive_did_key(&key.public_key());
    let (intent_id, honest_record, honest_env) =
        sign_test_offering_with_issuer(&key, &issuer, "shared-slug", "Honest Title", 1000);
    let honest = canned_browse_result(&intent_id, &honest_record, &honest_env, 1000);
    let forged = canned_browse_result(&intent_id, "rec_forged", "garbage", 2000);
    let resp_a = canned_browse_response(vec![honest], Vec::new(), false);
    let resp_h = canned_browse_response(vec![forged], Vec::new(), false);
    let proxy = FakeProxy::new(Ok(vec![Ok(resp_a), Ok(resp_h)]));

    let res = find(
        &proxy,
        None,
        &[source("did:key:sA"), source("did:key:sH")],
        &BrowseQuery::default(),
        0,
        &[],
        3000,
    )
    .await
    .unwrap();
    assert_eq!(res.page.hits.len(), 1, "{:?}", res.page);
    let hit = &res.page.hits[0];
    assert_eq!(hit.intent_id, intent_id);
    assert_eq!(hit.record_id, honest_record);
    assert_eq!(hit.title, "Honest Title");
    assert_eq!(
        hit.sources.len(),
        1,
        "the failed copy is not listed as a source: {:?}",
        hit.sources
    );
    assert_eq!(hit.sources[0].source, "did:key:sA");
    assert!(!hit.versions_differ, "the failed copy does not create a version difference");
    assert_eq!(res.page.refused.len(), 1, "{:?}", res.page.refused);
    assert_eq!(res.page.refused[0].intent_id, intent_id);
    assert_eq!(res.page.refused[0].sources, vec!["did:key:sH".to_string()]);

    let report =
        |name: &str| res.page.outcomes.iter().find(|r| r.source == name).expect("source report");
    assert_eq!(report("did:key:sA").verified, 1);
    assert_eq!(report("did:key:sA").refused, 0);
    assert_eq!(report("did:key:sH").verified, 0);
    assert_eq!(report("did:key:sH").refused, 1);
}

#[tokio::test]
async fn a_valid_envelope_for_another_offering_cannot_replace_the_claimed_one() {
    let key = Identity::generate().unwrap();
    let issuer = substrate::derive_did_key(&key.public_key());
    let (intent_id, honest_record, honest_env) =
        sign_test_offering_with_issuer(&key, &issuer, "shared-slug", "Honest Title", 1000);
    let (other_intent, other_record, other_env) =
        sign_test_offering_with_issuer(&key, &issuer, "other-slug", "Other Title", 2000);
    assert_ne!(intent_id, other_intent);
    let honest = canned_browse_result(&intent_id, &honest_record, &honest_env, 1000);
    let claimed = canned_browse_result(&intent_id, &other_record, &other_env, 2000);
    let resp_a = canned_browse_response(vec![honest], Vec::new(), false);
    let resp_h = canned_browse_response(vec![claimed], Vec::new(), false);
    let proxy = FakeProxy::new(Ok(vec![Ok(resp_a), Ok(resp_h)]));

    let res = find(
        &proxy,
        None,
        &[source("did:key:sA"), source("did:key:sH")],
        &BrowseQuery::default(),
        0,
        &[],
        3000,
    )
    .await
    .unwrap();
    assert_eq!(res.page.hits.len(), 1, "{:?}", res.page);
    let hit = &res.page.hits[0];
    assert_eq!(hit.intent_id, intent_id);
    assert_eq!(hit.record_id, honest_record);
    assert_eq!(hit.title, "Honest Title");
    assert_eq!(hit.sources.len(), 1, "the mismatched copy is not a source: {:?}", hit.sources);
    assert_eq!(hit.sources[0].source, "did:key:sA");
    assert!(!hit.versions_differ);
    assert_eq!(res.page.refused.len(), 1, "{:?}", res.page.refused);
    assert_eq!(res.page.refused[0].sources, vec!["did:key:sH".to_string()]);
    assert_eq!(res.page.refused[0].reason, "envelope-claims-mismatch");
}

#[tokio::test]
async fn a_matching_envelope_with_wrong_record_or_time_claims_is_refused() {
    let (intent_a, _record_a, envelope_a) = sign_test_offering("slug-claims-a", "Title A", 1000);
    let (intent_b, record_b, envelope_b) = sign_test_offering("slug-claims-b", "Title B", 1000);
    let bad_record = canned_browse_result(&intent_a, "rec_other", &envelope_a, 1000);
    let bad_time = canned_browse_result(&intent_b, &record_b, &envelope_b, 2000);
    let resp_a = canned_browse_response(vec![bad_record], Vec::new(), false);
    let resp_b = canned_browse_response(vec![bad_time], Vec::new(), false);
    let proxy = FakeProxy::new(Ok(vec![Ok(resp_a), Ok(resp_b)]));

    let res = find(
        &proxy,
        None,
        &[source("did:key:s1"), source("did:key:s2")],
        &BrowseQuery::default(),
        0,
        &[],
        3000,
    )
    .await
    .unwrap();
    assert!(res.page.hits.is_empty(), "{:?}", res.page.hits);
    assert_eq!(res.page.refused.len(), 2);
    for refused in &res.page.refused {
        assert_eq!(refused.reason, "envelope-claims-mismatch");
    }
}

#[tokio::test]
async fn a_later_unverified_copy_is_not_listed_as_a_source() {
    let key = Identity::generate().unwrap();
    let issuer = substrate::derive_did_key(&key.public_key());
    let (intent_id, honest_record, honest_env) =
        sign_test_offering_with_issuer(&key, &issuer, "shared-slug", "Honest Title", 1000);
    let honest = canned_browse_result(&intent_id, &honest_record, &honest_env, 1000);
    let older_forged = canned_browse_result(&intent_id, "rec_forged", "garbage", 500);
    let resp_a = canned_browse_response(vec![honest], Vec::new(), false);
    let resp_h = canned_browse_response(vec![older_forged], Vec::new(), false);
    let proxy = FakeProxy::new(Ok(vec![Ok(resp_a), Ok(resp_h)]));

    let res = find(
        &proxy,
        None,
        &[source("did:key:sA"), source("did:key:sH")],
        &BrowseQuery::default(),
        0,
        &[],
        3000,
    )
    .await
    .unwrap();
    assert_eq!(res.page.hits.len(), 1, "{:?}", res.page);
    let hit = &res.page.hits[0];
    assert_eq!(hit.intent_id, intent_id);
    assert_eq!(hit.record_id, honest_record);
    assert_eq!(hit.title, "Honest Title");
    assert_eq!(hit.sources.len(), 1, "the later forged copy is not a source: {:?}", hit.sources);
    assert_eq!(hit.sources[0].source, "did:key:sA");
    assert!(!hit.versions_differ, "a forged copy cannot claim another version");
    assert_eq!(res.page.refused.len(), 1, "{:?}", res.page.refused);
    assert_eq!(res.page.refused[0].sources, vec!["did:key:sH".to_string()]);
    let h_report = res.page.outcomes.iter().find(|r| r.source == "did:key:sH").unwrap();
    assert_eq!(h_report.refused, 1);
}

#[tokio::test]
async fn an_identical_later_copy_is_listed_as_a_source() {
    let key = Identity::generate().unwrap();
    let issuer = substrate::derive_did_key(&key.public_key());
    let (intent_id, record_id, envelope) =
        sign_test_offering_with_issuer(&key, &issuer, "same-version", "Same Version", 1000);
    let resp_a = canned_browse_response(
        vec![canned_browse_result(&intent_id, &record_id, &envelope, 1000)],
        Vec::new(),
        false,
    );
    let resp_b = canned_browse_response(
        vec![canned_browse_result(&intent_id, &record_id, &envelope, 1000)],
        Vec::new(),
        false,
    );
    let proxy = FakeProxy::new(Ok(vec![Ok(resp_a), Ok(resp_b)]));

    let res = find(
        &proxy,
        None,
        &[source("did:key:sA"), source("did:key:sB")],
        &BrowseQuery::default(),
        0,
        &[],
        3000,
    )
    .await
    .unwrap();
    assert_eq!(res.page.hits.len(), 1);
    let sources: Vec<&str> = res.page.hits[0].sources.iter().map(|s| s.source.as_str()).collect();
    assert_eq!(sources, vec!["did:key:sA", "did:key:sB"]);
    assert!(!res.page.hits[0].versions_differ);
    assert!(res.page.refused.is_empty());
}

#[tokio::test]
async fn a_failing_query_copy_is_refused_and_the_next_good_copy_kept_with_area_and_distance() {
    let key = Identity::generate().unwrap();
    let issuer = substrate::derive_did_key(&key.public_key());
    let area = Area::Circle { lat_e6: 52_000_000, lon_e6: 13_000_000, radius_m: 5_000 };
    let (intent_id, stale_record, stale_env) = sign_offering_with_version(
        &key,
        &issuer,
        "shared-slug",
        "Stale",
        vec!["footwear".to_string()],
        &area,
        2_000,
    );
    let (_, good_record, good_env) = sign_offering_with_version(
        &key,
        &issuer,
        "shared-slug",
        "Good",
        vec!["clothing".to_string()],
        &area,
        1_000,
    );
    let stale = canned_browse_result(&intent_id, &stale_record, &stale_env, 2_000);
    let good = canned_browse_result(&intent_id, &good_record, &good_env, 1_000);
    let resp_a = canned_browse_response(vec![stale], Vec::new(), false);
    let resp_b = canned_browse_response(vec![good], Vec::new(), false);
    let proxy = FakeProxy::new(Ok(vec![Ok(resp_a), Ok(resp_b)]));
    let query = BrowseQuery {
        category: Some("clothing".to_string()),
        area: Some(area),
        ..BrowseQuery::default()
    };
    let res =
        find(&proxy, None, &[source("did:key:sA"), source("did:key:sB")], &query, 0, &[], 3_000)
            .await
            .unwrap();
    assert_eq!(res.page.hits.len(), 1, "{:?}", res.page);
    let hit = &res.page.hits[0];
    assert_eq!(hit.record_id, good_record);
    assert_eq!(hit.title, "Good");
    assert_eq!(hit.sources.len(), 1);
    assert_eq!(hit.sources[0].source, "did:key:sB");
    assert_eq!(hit.area_match, AreaMatch::Geometric { area_index: 0 });
    assert_eq!(hit.distance_m, Some(0));
    assert_eq!(res.page.refused[0].reason, "fails-query");
    let a = res.page.outcomes.iter().find(|r| r.source == "did:key:sA").unwrap();
    assert_eq!(a.refused, 1);
    let b = res.page.outcomes.iter().find(|r| r.source == "did:key:sB").unwrap();
    assert_eq!(b.verified, 1);
    assert_eq!(b.refused, 0);
}
