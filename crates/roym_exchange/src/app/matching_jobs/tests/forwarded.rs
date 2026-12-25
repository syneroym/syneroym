use serde_json::Value;
use syneroym_roym_core::{clock, intent::IntentKind, matching, paging, store};

use super::{
    super::forwarded, MATCH_JOBS, MatchJob, ensure_jobs, load_counts, offering, put_job, run_one,
    seed_intent, want,
};
use crate::app::{
    FORWARDED_WANTS, FRIEND_SENDS,
    friends::{
        forwarded_key,
        tests::{FRIEND_B, FRIEND_C, host_with_friends},
        wants::{ForwardedWant, WantStatus},
    },
    synorg,
};

#[tokio::test]
async fn forwarded_wants_are_shared_between_friends_and_counted_when_cut() {
    let host = host_with_friends().await;
    let settings = synorg::load_settings(&host).await.unwrap().unwrap();
    let now = clock::now_secs();
    let sample = want("sample", &["carpentry"], Some("did:key:zInbox"), now + 3_600);
    let query = matching::query_for_want(&sample);
    for i in 0..501 {
        let intent_id = format!("int_fwd_{i}");
        let row = ForwardedWant {
            forwarder: FRIEND_B.to_string(),
            intent_id: intent_id.clone(),
            record_id: format!("rec_fwd_{i}"),
            issued_at_secs: now,
            issuer: format!("did:key:zFwd{i}"),
            status: WantStatus::Active,
            closes_at_secs: now + 3_600,
            categories: "|carpentry|".to_string(),
            query: query.clone(),
            received_at_secs: now,
        };
        store::put_json(&host, FORWARDED_WANTS, &forwarded_key(FRIEND_B, &intent_id), &row)
            .await
            .unwrap();
    }
    let other = ForwardedWant {
        forwarder: FRIEND_C.to_string(),
        intent_id: "int_fwd_other".to_string(),
        record_id: "rec_fwd_other".to_string(),
        issued_at_secs: now,
        issuer: "did:key:zFwdOther".to_string(),
        status: WantStatus::Active,
        closes_at_secs: now + 3_600,
        categories: "|carpentry|".to_string(),
        query,
        received_at_secs: now,
    };
    store::put_json(&host, FORWARDED_WANTS, &forwarded_key(FRIEND_C, "int_fwd_other"), &other)
        .await
        .unwrap();
    let offer = offering("many-forwarded", &["carpentry"], None);
    seed_intent(&host, &offer, "rec_many_forwarded", "did:key:zSeller", now, |_| {}).await;
    put_job(&host, &offer, "rec_many_forwarded", now).await;
    run_one(&host, &settings, now).await;
    let rows: Vec<Value> = paging::query_all(&host, FRIEND_SENDS, None).await.unwrap();
    assert_eq!(rows.len(), 251, "each friend has its own share of 500");
    assert!(rows.iter().any(|row| row["friend"] == FRIEND_C), "{rows:?}");
    assert_eq!(load_counts(&host).await.wants_cut, 1);
}

#[tokio::test]
async fn a_forwarded_want_job_stops_at_fifty_matches_and_counts_the_cut() {
    let host = host_with_friends().await;
    let settings = synorg::load_settings(&host).await.unwrap().unwrap();
    let now = clock::now_secs();
    let sample = want("sample-cut", &["carpentry"], Some("did:key:zInbox"), now + 3_600);
    let query = matching::query_for_want(&sample);
    let intent_id = "int_fwd_cut".to_string();
    let row = ForwardedWant {
        forwarder: FRIEND_B.to_string(),
        intent_id: intent_id.clone(),
        record_id: "rec_fwd_cut".to_string(),
        issued_at_secs: now,
        issuer: "did:key:zFwdCut".to_string(),
        status: WantStatus::Active,
        closes_at_secs: now + 3_600,
        categories: "|carpentry|".to_string(),
        query,
        received_at_secs: now,
    };
    store::put_json(&host, FORWARDED_WANTS, &forwarded_key(FRIEND_B, &intent_id), &row)
        .await
        .unwrap();
    ensure_jobs(&host).await.unwrap();
    let job = MatchJob {
        intent_id: intent_id.clone(),
        record_id: "rec_fwd_cut".to_string(),
        kind: IntentKind::Want,
        queued_at_secs: now,
        tries: 0,
        not_before_secs: 0,
        forwarder: Some(FRIEND_B.to_string()),
    };
    store::put_json(
        &host,
        MATCH_JOBS,
        &format!("fwd|{}", forwarded_key(FRIEND_B, &intent_id)),
        &job,
    )
    .await
    .unwrap();
    for i in 0..60 {
        let offer = offering(&format!("cut-offer-{i}"), &["carpentry"], None);
        seed_intent(
            &host,
            &offer,
            &format!("rec_cut_{i}"),
            &format!("did:key:zSeller{i}"),
            now,
            |_| {},
        )
        .await;
    }
    run_one(&host, &settings, now).await;
    let rows: Vec<Value> = paging::query_all(&host, FRIEND_SENDS, None).await.unwrap();
    assert_eq!(rows.len(), forwarded::MAX_MATCHES_PER_WANT_JOB);
    assert_eq!(load_counts(&host).await.notifications_cut, 1);
}

#[tokio::test]
async fn a_new_version_job_waits_for_the_new_want_row() {
    let host = host_with_friends().await;
    let settings = synorg::load_settings(&host).await.unwrap().unwrap();
    let now = clock::now_secs();
    let sample = want("v2-want", &["carpentry"], Some("did:key:zInbox"), now + 3_600);
    let query = matching::query_for_want(&sample);
    let intent_id = "int_fwd_v2".to_string();
    let key = forwarded_key(FRIEND_B, &intent_id);
    let v1 = ForwardedWant {
        forwarder: FRIEND_B.to_string(),
        intent_id: intent_id.clone(),
        record_id: "rec_v1".to_string(),
        issued_at_secs: now - 10,
        issuer: "did:key:zFwdV2".to_string(),
        status: WantStatus::Active,
        closes_at_secs: now + 3_600,
        categories: "|carpentry|".to_string(),
        query: query.clone(),
        received_at_secs: now - 10,
    };
    store::put_json(&host, FORWARDED_WANTS, &key, &v1).await.unwrap();
    ensure_jobs(&host).await.unwrap();
    let job = MatchJob {
        intent_id: intent_id.clone(),
        record_id: "rec_v2".to_string(),
        kind: IntentKind::Want,
        queued_at_secs: now,
        tries: 0,
        not_before_secs: 0,
        forwarder: Some(FRIEND_B.to_string()),
    };
    let job_key = format!("fwd|{key}");
    store::put_json(&host, MATCH_JOBS, &job_key, &job).await.unwrap();
    let offer = offering("v2-offer", &["carpentry"], None);
    seed_intent(&host, &offer, "rec_v2_offer", "did:key:zSeller", now, |_| {}).await;
    run_one(&host, &settings, now).await;
    let held: MatchJob =
        store::get_json(&host, MATCH_JOBS, &job_key).await.unwrap().expect("job retries");
    assert_eq!(held.tries, 1);
    let v2 = ForwardedWant {
        record_id: "rec_v2".to_string(),
        issued_at_secs: now,
        query,
        received_at_secs: now,
        ..v1
    };
    store::put_json(&host, FORWARDED_WANTS, &key, &v2).await.unwrap();
    run_one(&host, &settings, held.not_before_secs).await;
    assert!(store::get_json::<_, MatchJob>(&host, MATCH_JOBS, &job_key).await.unwrap().is_none());
    let rows: Vec<Value> = paging::query_all(&host, FRIEND_SENDS, None).await.unwrap();
    assert_eq!(rows.len(), 1);
}

#[tokio::test]
async fn a_forwarded_job_waits_for_its_want_row() {
    let host = host_with_friends().await;
    let settings = synorg::load_settings(&host).await.unwrap().unwrap();
    let now = clock::now_secs();
    ensure_jobs(&host).await.unwrap();
    let job = MatchJob {
        intent_id: "int_missing_want".to_string(),
        record_id: "rec_missing_want".to_string(),
        kind: IntentKind::Want,
        queued_at_secs: now,
        tries: 0,
        not_before_secs: 0,
        forwarder: Some(FRIEND_B.to_string()),
    };
    store::put_json(&host, MATCH_JOBS, "fwd|missing-want", &job).await.unwrap();
    run_one(&host, &settings, now).await;
    let held: MatchJob =
        store::get_json(&host, MATCH_JOBS, "fwd|missing-want").await.unwrap().unwrap();
    assert_eq!(held.tries, 1);
    assert!(held.not_before_secs >= now + 60);
}
