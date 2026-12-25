use serde_json::Value;
use syneroym_roym_core::{
    area::Area,
    clock,
    intent::{
        AddressDisclosure, AttributeScalar, AttributeValue, IntentKind, IntentPayload,
        LocationTerms, ServiceLocation,
    },
    matching,
    method::{
        exchange::{ExchangeSettings, MatchingCounts},
        inbox::{NotifyKey, NotifyRole, notify_digest},
    },
    paging, store, taxonomy,
    testing::TestHost,
};

use super::{
    MATCH_JOBS, MAX_NOTIFICATIONS_PER_JOB, MatchJob, PublishedVersion, after_publish, ensure_jobs,
    forget, forwarded, has_work, run,
};
use crate::app::{
    FORWARDED_WANTS, FRIEND_SENDS, NOTIFY_QUEUE, PUBLICATIONS, SEARCH_INDEX, counts,
    drive::notify_queue::{
        self, EnqueueOutcome, QueueRequest, QueueRow, QueueState, enqueue_with_caps, prune_old,
    },
    ensure_coll,
    friends::{
        forwarded_key,
        tests::{FRIEND_B, FRIEND_C, host_with_friends},
        wants::{ForwardedWant, WantStatus},
    },
    publication_ops::PublicationRow,
    search_ops::{
        BrowseIndexRow, build_index_rows, search_index_key,
        tests::{sample_payload, sample_want_payload},
    },
    status_cache, synorg,
};

pub(in crate::app) fn open_settings() -> ExchangeSettings {
    serde_json::from_value(serde_json::json!({
        "name": "Guild", "rules": "r", "area": [], "categories": [],
        "support_contact": "s@example.org", "dispute_path": "d",
        "retention_secs": 2_592_000,
        "publication_limits": { "window_secs": 86400, "max_per_window": 20 },
        "policy": { "mode": "open" },
        "status_cache_secs": 900
    }))
    .unwrap()
}

pub(in crate::app) fn offering(
    slug: &str,
    categories: &[&str],
    inbox: Option<&str>,
) -> IntentPayload {
    let mut payload = sample_payload();
    payload.intent_id = format!("int_offer_{slug}");
    payload.slug = slug.to_string();
    payload.categories = categories.iter().map(|c| (*c).to_string()).collect();
    payload.inbox_address = inbox.map(str::to_string);
    payload.location = Some(LocationTerms {
        where_: ServiceLocation::AtGiver,
        service_area: vec![Area::Named { label: "Kothrud".to_string(), code: None }],
        address_disclosure: AddressDisclosure::OnAgreement,
    });
    payload
}

pub(in crate::app) fn want(
    slug: &str,
    categories: &[&str],
    inbox: Option<&str>,
    closes_at_secs: u64,
) -> IntentPayload {
    let mut payload = sample_want_payload(&format!("int_want_{slug}"), closes_at_secs);
    payload.slug = slug.to_string();
    payload.categories = categories.iter().map(|c| (*c).to_string()).collect();
    payload.inbox_address = inbox.map(str::to_string);
    payload
}

pub(in crate::app) async fn seed_intent(
    host: &TestHost,
    payload: &IntentPayload,
    record_id: &str,
    issuer: &str,
    issued_at: u64,
    mut mutate: impl FnMut(&mut BrowseIndexRow),
) {
    let mut rows = build_index_rows(
        payload,
        record_id,
        issuer,
        issued_at,
        issued_at,
        None,
        (0, status_cache::OPEN_LISTED_UNTIL_SECS, None),
    );
    for row in &mut rows {
        mutate(row);
        let key = search_index_key(&row.intent_id, row.area_index);
        host.set_storage_row(SEARCH_INDEX, &key, row);
    }
    host.set_storage_row(
        PUBLICATIONS,
        record_id,
        &PublicationRow {
            envelope: format!("{{\"record\":\"{record_id}\"}}"),
            record_id: record_id.to_string(),
            intent_id: payload.intent_id.clone(),
            issuer: issuer.to_string(),
            published_by: issuer.to_string(),
            issued_at_secs: issued_at,
            received_at_secs: issued_at,
            shop_name: None,
            storefront_issued_at_secs: None,
        },
    );
}

pub(in crate::app) async fn put_job(
    host: &TestHost,
    payload: &IntentPayload,
    record_id: &str,
    at: u64,
) {
    ensure_jobs(host).await.unwrap();
    let job = MatchJob {
        intent_id: payload.intent_id.clone(),
        record_id: record_id.to_string(),
        kind: payload.kind,
        queued_at_secs: at,
        tries: 0,
        not_before_secs: 0,
        forwarder: None,
    };
    store::put_json(host, MATCH_JOBS, &payload.intent_id, &job).await.unwrap();
}

pub(in crate::app) async fn run_one(
    host: &TestHost,
    settings: &ExchangeSettings,
    now: u64,
) -> bool {
    let views = status_cache::load_views(host, settings, now).await.unwrap();
    let mut warnings = Vec::new();
    run(host, settings, &views, now, clock::now_ms().max(0) as u64 + 60_000, &mut warnings)
        .await
        .unwrap()
}

pub(in crate::app) async fn queue_rows(host: &TestHost) -> Vec<QueueRow> {
    paging::query_all(host, NOTIFY_QUEUE, None).await.unwrap()
}

pub(in crate::app) async fn load_counts(host: &TestHost) -> MatchingCounts {
    counts::load(host).await.unwrap()
}

#[tokio::test]
async fn offering_job_queues_only_matching_notified_wants() {
    let host = TestHost::default();
    let settings = open_settings();
    let now = clock::now_secs();
    let issuer = "did:key:zSeller";
    let mut offer = offering("kurta", &["carpentry"], None);
    offer.attributes = vec![AttributeValue {
        code: "fabric".to_string(),
        value: AttributeScalar::Text("cotton".to_string()),
    }];
    seed_intent(&host, &offer, "rec_offer", issuer, now, |_| {}).await;
    put_job(&host, &offer, "rec_offer", now).await;

    let good = want("good", &["home-repair"], Some("did:key:zInbox1"), now + 3_600);
    seed_intent(&host, &good, "rec_w1", "did:key:zW1", now, |_| {}).await;
    let mut cotton = want("cotton", &["carpentry"], Some("did:key:zInbox9"), now + 3_600);
    cotton.want.as_mut().unwrap().required_attributes = vec![AttributeValue {
        code: "fabric".to_string(),
        value: AttributeScalar::Text("cotton".to_string()),
    }];
    seed_intent(&host, &cotton, "rec_w9", "did:key:zW9", now, |_| {}).await;
    let child = want("child", &["carpentry"], Some("did:key:zInbox2"), now + 3_600);
    seed_intent(&host, &child, "rec_w2", "did:key:zW2", now, |_| {}).await;
    let other_cat = want("other", &["cleaning"], Some("did:key:zInbox3"), now + 3_600);
    seed_intent(&host, &other_cat, "rec_w3", "did:key:zW3", now, |_| {}).await;
    let no_inbox = want("noinbox", &["carpentry"], None, now + 3_600);
    seed_intent(&host, &no_inbox, "rec_w4", "did:key:zW4", now, |_| {}).await;
    let closed = want("closed", &["carpentry"], Some("did:key:zInbox5"), now - 1);
    seed_intent(&host, &closed, "rec_w5", "did:key:zW5", now, |_| {}).await;
    let own = want("own", &["carpentry"], Some("did:key:zInbox6"), now + 3_600);
    seed_intent(&host, &own, "rec_w6", issuer, now, |_| {}).await;
    let mut wrong_area = want("area", &["carpentry"], Some("did:key:zInbox7"), now + 3_600);
    wrong_area.want.as_mut().unwrap().area = Area::Named { label: "Baner".to_string(), code: None };
    seed_intent(&host, &wrong_area, "rec_w7", "did:key:zW7", now, |_| {}).await;
    let mut wrong_attribute = want("attr", &["carpentry"], Some("did:key:zInbox8"), now + 3_600);
    wrong_attribute.want.as_mut().unwrap().required_attributes = vec![AttributeValue {
        code: "fabric".to_string(),
        value: AttributeScalar::Text("silk".to_string()),
    }];
    seed_intent(&host, &wrong_attribute, "rec_w8", "did:key:zW8", now, |_| {}).await;

    run_one(&host, &settings, now).await;
    let rows = queue_rows(&host).await;
    let mut own_ids: Vec<&str> = rows.iter().map(|row| row.own_intent_id.as_str()).collect();
    own_ids.sort();
    assert_eq!(own_ids, ["int_want_child", "int_want_cotton", "int_want_good"]);
    for row in &rows {
        assert_eq!(row.role, NotifyRole::Wanter);
        assert_eq!(row.match_intent_id, offer.intent_id);
        assert_eq!(row.matched_record_id, "rec_offer");
        assert!(row.inbox_address.starts_with("did:key:"));
        assert_eq!(row.state, QueueState::Queued);
    }
    assert_eq!(load_counts(&host).await.wants_cut, 0);
}

#[tokio::test]
async fn want_job_queues_only_opted_in_matching_offerings_as_offerer() {
    let host = TestHost::default();
    let settings = open_settings();
    let now = clock::now_secs();
    let wanter_issuer = "did:key:zWanter";
    let want_payload = want("job", &["home-repair"], Some("did:key:zWInbox"), now + 3_600);
    seed_intent(&host, &want_payload, "rec_want", wanter_issuer, now, |_| {}).await;
    put_job(&host, &want_payload, "rec_want", now).await;

    let good = offering("good", &["carpentry"], Some("did:key:zOInbox1"));
    seed_intent(&host, &good, "rec_o1", "did:key:zO1", now, |_| {}).await;
    let no_notify = offering("off", &["carpentry"], None);
    seed_intent(&host, &no_notify, "rec_o2", "did:key:zO2", now, |_| {}).await;
    let same_issuer = offering("same", &["carpentry"], Some("did:key:zOInbox3"));
    seed_intent(&host, &same_issuer, "rec_o3", wanter_issuer, now, |_| {}).await;
    let mut missing_inbox = offering("missing", &["carpentry"], None);
    missing_inbox.inbox_address = None;
    seed_intent(&host, &missing_inbox, "rec_o4", "did:key:zO4", now, |row| {
        row.notify = true;
    })
    .await;

    run_one(&host, &settings, now).await;
    let rows = queue_rows(&host).await;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].role, NotifyRole::Offerer);
    assert_eq!(rows[0].own_intent_id, good.intent_id);
    assert_eq!(rows[0].match_intent_id, want_payload.intent_id);
    assert_eq!(rows[0].own_record_id, "rec_o1");
    assert_eq!(rows[0].matched_record_id, "rec_want");
    assert_eq!(rows[0].inbox_address, "did:key:zOInbox1");
    assert_eq!(rows[0].own_issuer, "did:key:zO1");
}

#[tokio::test]
async fn offering_job_pairs_equal_matching_pair_for_a_fixture() {
    let now = clock::now_secs();
    let taxonomy = taxonomy::base().unwrap();
    let offers = [
        offering("a", &["carpentry"], None),
        offering("b", &["cleaning"], None),
        offering("c", &["home-repair"], None),
        offering("d", &["electrical"], None),
        offering("e", &["gardening"], None),
    ];
    let categories =
        ["carpentry", "home-repair", "cleaning", "electrical", "gardening", "plumbing"];
    let wants: Vec<IntentPayload> = (0..30)
        .map(|index| {
            let category = categories[index % categories.len()];
            let inbox = format!("did:key:zI{index}");
            want(&format!("w{index}"), &[category], Some(&inbox), now + 3_600)
        })
        .collect();
    for offer in &offers {
        let host = TestHost::default();
        let settings = open_settings();
        seed_intent(&host, offer, "rec_o", "did:key:zSeller", now, |_| {}).await;
        put_job(&host, offer, "rec_o", now).await;
        for (index, w) in wants.iter().enumerate() {
            let issuer = format!("did:key:zW{index}");
            seed_intent(&host, w, &format!("rec_w{index}"), &issuer, now, |_| {}).await;
        }
        run_one(&host, &settings, now).await;
        let mut got: Vec<String> =
            queue_rows(&host).await.into_iter().map(|row| row.own_intent_id).collect();
        got.sort();
        let mut expected: Vec<String> = wants
            .iter()
            .filter(|w| matching::pair(taxonomy, w, offer, now, now))
            .map(|w| w.intent_id.clone())
            .collect();
        expected.sort();
        assert_eq!(got, expected, "offering {}", offer.slug);
    }
}

#[tokio::test]
async fn offering_job_cuts_at_five_hundred_wants_and_fifty_notifications() {
    let host = TestHost::default();
    let settings = open_settings();
    let now = clock::now_secs();
    let offer = offering("many", &["carpentry"], None);
    seed_intent(&host, &offer, "rec_many", "did:key:zSeller", now, |_| {}).await;
    put_job(&host, &offer, "rec_many", now).await;
    for i in 0..600 {
        let w = want(&format!("w{i}"), &["carpentry"], Some("did:key:zInbox"), now + 3_600);
        let id = w.intent_id.clone();
        store::put_json(
            &host,
            SEARCH_INDEX,
            &search_index_key(&id, 0),
            &build_index_rows(
                &w,
                &format!("rec_{i}"),
                &format!("did:key:zW{i}"),
                now,
                now,
                None,
                (0, status_cache::OPEN_LISTED_UNTIL_SECS, None),
            )
            .remove(0),
        )
        .await
        .unwrap();
    }
    run_one(&host, &settings, now).await;
    let rows = queue_rows(&host).await;
    assert_eq!(rows.len(), MAX_NOTIFICATIONS_PER_JOB);
    let counts = load_counts(&host).await;
    assert_eq!(counts.wants_cut, 1);
    assert_eq!(counts.notifications_cut, 1);
}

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

#[tokio::test]
async fn match_job_cap_drops_the_oldest_and_old_jobs_expire() {
    let host = TestHost::default();
    let settings = open_settings();
    let now = clock::now_secs();
    ensure_coll(&host, MATCH_JOBS, &[]).await.unwrap();
    for i in 0..5_000u64 {
        let job = MatchJob {
            intent_id: format!("int_job_{i}"),
            record_id: format!("rec_{i}"),
            kind: IntentKind::Offer,
            queued_at_secs: i,
            tries: 0,
            not_before_secs: 0,
            forwarder: None,
        };
        store::put_json(&host, MATCH_JOBS, &job.intent_id, &job).await.unwrap();
    }
    let version = PublishedVersion {
        intent_id: "int_new".to_string(),
        record_id: "rec_new".to_string(),
        kind: IntentKind::Offer,
        inbox_address: None,
    };
    after_publish(&host, &version, false, now).await.unwrap();
    let jobs: Vec<MatchJob> = paging::query_all(&host, MATCH_JOBS, None).await.unwrap();
    assert_eq!(jobs.len(), 5_000);
    assert!(jobs.iter().any(|job| job.intent_id == "int_new"));
    assert!(!jobs.iter().any(|job| job.intent_id == "int_job_0"));
    assert_eq!(load_counts(&host).await.jobs_dropped, 1);

    let host2 = TestHost::default();
    let old = now.saturating_sub(super::JOB_MAX_AGE_SECS + 100);
    let offer = offering("old", &["carpentry"], None);
    seed_intent(&host2, &offer, "rec_old", "did:key:zSeller", old, |_| {}).await;
    put_job(&host2, &offer, "rec_old", old).await;
    run_one(&host2, &settings, now).await;
    assert!(queue_rows(&host2).await.is_empty());
    assert!(!has_work(&host2, now).await.unwrap());
}

fn finished_row(id: &str, keep_until: u64, queued_at: u64) -> QueueRow {
    QueueRow {
        key: id.to_string(),
        role: NotifyRole::Wanter,
        own_intent_id: "int_w".to_string(),
        own_record_id: "rec_w".to_string(),
        own_issuer: "did:key:zOwner".to_string(),
        match_intent_id: "int_o".to_string(),
        matched_record_id: "rec_o".to_string(),
        inbox_address: "did:key:zInbox".to_string(),
        source_exchange: "did:key:zExchange".to_string(),
        matched_envelope: None,
        retry_until_secs: keep_until,
        keep_until_secs: keep_until,
        state: QueueState::Done,
        stopped: false,
        tries: 1,
        queued_at_secs: queued_at,
        not_before_secs: 0,
        daily_limited_day: None,
        last_polled_secs: 0,
    }
}

fn sample_request<'a>(inbox: &'a str) -> QueueRequest<'a> {
    QueueRequest {
        role: NotifyRole::Wanter,
        own_intent_id: "int_w2",
        own_record_id: "rec_w2",
        own_issuer: "did:key:zOwner",
        inbox_address: inbox,
        match_intent_id: "int_o2",
        matched_record_id: "rec_o2",
        matched_envelope: "{}",
        keep_envelope: false,
        want_closes_at_secs: 5_000,
        source_exchange: "did:key:zExchange",
    }
}

#[tokio::test]
async fn queue_caps_use_small_test_bounds() {
    let host = TestHost::default();
    ensure_coll(&host, NOTIFY_QUEUE, &[]).await.unwrap();
    for i in 0..8u64 {
        let row = finished_row(&format!("done_{i}"), 1_000 + i, 100);
        store::put_json(&host, NOTIFY_QUEUE, &row.key, &row).await.unwrap();
    }
    let mut counts = MatchingCounts::default();
    let now = clock::now_secs();
    let outcome =
        enqueue_with_caps(&host, &sample_request("did:key:zInbox2"), &mut counts, now, 5, 8)
            .await
            .unwrap();
    assert_eq!(outcome, EnqueueOutcome::Queued);
    assert_eq!(counts.notifications_evicted, 1);
    assert_eq!(queue_rows(&host).await.len(), 8);

    let host2 = TestHost::default();
    ensure_coll(&host2, NOTIFY_QUEUE, &[]).await.unwrap();
    for i in 0..5u64 {
        let mut row = finished_row(&format!("pending_{i}"), now + 86_400, 10 + i);
        row.state = QueueState::Queued;
        store::put_json(&host2, NOTIFY_QUEUE, &row.key, &row).await.unwrap();
    }
    for i in 0..2u64 {
        let row = finished_row(&format!("fin_{i}"), now + 86_400, 10 + i);
        store::put_json(&host2, NOTIFY_QUEUE, &row.key, &row).await.unwrap();
    }
    let mut counts2 = MatchingCounts::default();
    let outcome =
        enqueue_with_caps(&host2, &sample_request("did:key:zInbox3"), &mut counts2, now, 5, 8)
            .await
            .unwrap();
    assert_eq!(outcome, EnqueueOutcome::Cut);
    assert_eq!(counts2.notifications_cut, 1);
    assert_eq!(counts2.notifications_evicted, 0);
    assert_eq!(queue_rows(&host2).await.len(), 7);
}

#[tokio::test]
async fn queue_run_prunes_finished_rows_past_keep_until() {
    let host = TestHost::default();
    let now = clock::now_secs();
    ensure_coll(&host, NOTIFY_QUEUE, &[]).await.unwrap();
    let old = finished_row("old_done", now - 1, 1);
    let kept = finished_row("kept_done", now + 100, 1);
    store::put_json(&host, NOTIFY_QUEUE, &old.key, &old).await.unwrap();
    store::put_json(&host, NOTIFY_QUEUE, &kept.key, &kept).await.unwrap();
    prune_old(&host, now).await.unwrap();
    let rows = queue_rows(&host).await;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].key, "kept_done");
}

#[tokio::test]
async fn withdrawal_forgets_job_and_rows_on_both_sides() {
    let host = TestHost::default();
    let now = clock::now_secs();
    ensure_coll(&host, MATCH_JOBS, &[]).await.unwrap();
    ensure_coll(&host, NOTIFY_QUEUE, &[]).await.unwrap();
    for (id, state, own, matched) in [
        ("q_queued_own", QueueState::Queued, "int_1", "int_other"),
        ("q_sent_own", QueueState::Sent, "int_1", "int_other"),
        ("q_done_match", QueueState::Done, "int_other", "int_1"),
    ] {
        let mut row = finished_row(id, now + 100, now);
        row.state = state;
        row.own_intent_id = own.to_string();
        row.match_intent_id = matched.to_string();
        store::put_json(&host, NOTIFY_QUEUE, id, &row).await.unwrap();
    }
    let job = MatchJob {
        intent_id: "int_1".to_string(),
        record_id: "rec_1".to_string(),
        kind: IntentKind::Offer,
        queued_at_secs: now,
        tries: 0,
        not_before_secs: 0,
        forwarder: None,
    };
    store::put_json(&host, MATCH_JOBS, "int_1", &job).await.unwrap();
    forget(&host, "int_1").await.unwrap();
    assert!(store::get_json::<_, Value>(&host, MATCH_JOBS, "int_1").await.unwrap().is_none());
    assert!(queue_rows(&host).await.is_empty());
}

#[tokio::test]
async fn after_publish_replay_does_nothing_and_new_versions_clean_stale_rows() {
    let host = TestHost::default();
    let now = clock::now_secs();
    ensure_coll(&host, MATCH_JOBS, &[]).await.unwrap();
    let version = PublishedVersion {
        intent_id: "int_v".to_string(),
        record_id: "rec_v1".to_string(),
        kind: IntentKind::Offer,
        inbox_address: Some("did:key:zInbox".to_string()),
    };
    after_publish(&host, &version, true, now).await.unwrap();
    assert!(store::get_json::<_, Value>(&host, MATCH_JOBS, "int_v").await.unwrap().is_none());
    assert!(host.events().is_empty());

    after_publish(&host, &version, false, now).await.unwrap();
    assert!(store::get_json::<_, Value>(&host, MATCH_JOBS, "int_v").await.unwrap().is_some());
    assert_eq!(host.events().len(), 1);
    assert_eq!(host.events()[0].kind, "exchange.job");

    ensure_coll(&host, NOTIFY_QUEUE, &[]).await.unwrap();
    let mut queued = finished_row("queued_old", now + 10_000, now);
    queued.state = QueueState::Queued;
    queued.own_intent_id = "int_v".to_string();
    queued.own_record_id = "rec_v1".to_string();
    queued.inbox_address = "did:key:zInbox".to_string();
    let mut done = finished_row("done_old", now + 10_000, now);
    done.own_intent_id = "int_v".to_string();
    done.own_record_id = "rec_v1".to_string();
    done.inbox_address = "did:key:zInbox".to_string();
    store::put_json(&host, NOTIFY_QUEUE, &queued.key, &queued).await.unwrap();
    store::put_json(&host, NOTIFY_QUEUE, &done.key, &done).await.unwrap();

    let version2 = PublishedVersion {
        intent_id: "int_v".to_string(),
        record_id: "rec_v2".to_string(),
        kind: IntentKind::Offer,
        inbox_address: Some("did:key:zInbox".to_string()),
    };
    after_publish(&host, &version2, false, now + 10).await.unwrap();
    let rows = queue_rows(&host).await;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].key, "done_old", "a new version clears queued rows but keeps done rows");

    let version3 = PublishedVersion {
        intent_id: "int_v".to_string(),
        record_id: "rec_v3".to_string(),
        kind: IntentKind::Offer,
        inbox_address: Some("did:key:zNewInbox".to_string()),
    };
    after_publish(&host, &version3, false, now + 20).await.unwrap();
    assert!(queue_rows(&host).await.is_empty(), "a new address clears finished rows");
}

#[tokio::test]
async fn done_rows_keep_blocking_repeats_until_keep_until() {
    let host = TestHost::default();
    let now = clock::now_secs();
    ensure_coll(&host, NOTIFY_QUEUE, &[]).await.unwrap();
    let req = sample_request("did:key:zInbox");
    let key = NotifyKey {
        want_id: "int_w2".to_string(),
        offering_id: "int_o2".to_string(),
        offering_record_id: "rec_o2".to_string(),
    };
    let id = notify_queue::queue_id(NotifyRole::Wanter, &key);
    let digest = notify_digest(&key, NotifyRole::Wanter);
    assert!(id.ends_with(&digest));
    let mut done = finished_row(&id, now + 30 * 86_400, now - 8 * 86_400);
    done.own_intent_id = req.own_intent_id.to_string();
    done.own_record_id = req.own_record_id.to_string();
    done.inbox_address = req.inbox_address.to_string();
    store::put_json(&host, NOTIFY_QUEUE, &id, &done).await.unwrap();
    let mut counts = MatchingCounts::default();
    let outcome = notify_queue::enqueue(&host, &req, &mut counts, now).await.unwrap();
    assert_eq!(outcome, EnqueueOutcome::Skipped);
    let mut new_want_version = sample_request("did:key:zInbox");
    new_want_version.own_record_id = "rec_w2_next";
    new_want_version.matched_record_id = "rec_o2";
    let outcome =
        notify_queue::enqueue(&host, &new_want_version, &mut counts, now + 10).await.unwrap();
    assert_eq!(outcome, EnqueueOutcome::Skipped, "a new want version does not resend an old match");
    let new_offering_version = QueueRequest {
        matched_record_id: "rec_o2_next",
        want_closes_at_secs: now + 3_600,
        ..sample_request("did:key:zInbox")
    };
    let outcome =
        notify_queue::enqueue(&host, &new_offering_version, &mut counts, now + 11).await.unwrap();
    assert_eq!(outcome, EnqueueOutcome::Queued, "a new offering version gets its own key");
    assert_eq!(queue_rows(&host).await.len(), 2);
    prune_old(&host, done.keep_until_secs).await.unwrap();
    let rows = queue_rows(&host).await;
    assert!(!rows.iter().any(|row| row.key == id), "the finished row is removed at keep_until");
}

#[tokio::test]
async fn an_oversized_notification_is_never_queued_or_sent() {
    let host = TestHost::default();
    let now = clock::now_secs();
    ensure_coll(&host, NOTIFY_QUEUE, &[]).await.unwrap();
    let big = "x".repeat(60 * 1024);
    let req = QueueRequest {
        role: NotifyRole::Wanter,
        own_intent_id: "int_w",
        own_record_id: "rec_w",
        own_issuer: "did:key:zOwner",
        inbox_address: "did:key:zInbox",
        match_intent_id: "int_o",
        matched_record_id: "rec_o",
        matched_envelope: &big,
        keep_envelope: false,
        want_closes_at_secs: now + 3_600,
        source_exchange: "did:key:zExchange",
    };
    let mut counts = MatchingCounts::default();
    let outcome = notify_queue::enqueue(&host, &req, &mut counts, now).await.unwrap();
    assert_eq!(outcome, EnqueueOutcome::Oversize);
    assert_eq!(counts.notifications_oversize, 1);
    assert!(queue_rows(&host).await.is_empty());
}

#[tokio::test]
async fn an_edited_want_still_queues_the_offerings_cut_by_the_first_job() {
    let host = TestHost::default();
    let settings = open_settings();
    let now = clock::now_secs();
    let wanter_issuer = "did:key:zWanter";
    let want_payload = want("cut", &["carpentry"], Some("did:key:zWInbox"), now + 3_600);
    seed_intent(&host, &want_payload, "rec_want_1", wanter_issuer, now, |_| {}).await;
    put_job(&host, &want_payload, "rec_want_1", now).await;
    for i in 0..60 {
        let offer = offering(&format!("many{i}"), &["carpentry"], Some(&format!("did:key:zOI{i}")));
        seed_intent(&host, &offer, &format!("rec_o{i}"), &format!("did:key:zO{i}"), now, |_| {})
            .await;
    }
    run_one(&host, &settings, now).await;
    let first = queue_rows(&host).await;
    assert_eq!(first.len(), 50);
    assert_eq!(load_counts(&host).await.notifications_cut, 1);
    for mut row in first {
        row.state = QueueState::Done;
        store::put_json(&host, NOTIFY_QUEUE, &row.key, &row).await.unwrap();
    }
    seed_intent(&host, &want_payload, "rec_want_2", wanter_issuer, now + 1, |_| {}).await;
    put_job(&host, &want_payload, "rec_want_2", now + 1).await;
    run_one(&host, &settings, now + 1).await;
    let rows = queue_rows(&host).await;
    assert_eq!(rows.len(), 60, "the other ten offerings are queued");
    let queued = rows.iter().filter(|row| row.state == QueueState::Queued).count();
    assert_eq!(queued, 10);
    assert_eq!(load_counts(&host).await.notifications_cut, 1);
}

#[tokio::test]
async fn a_failing_job_goes_behind_others_and_is_dropped_after_five_tries() {
    let host = TestHost::default();
    let settings = open_settings();
    let now = clock::now_secs();
    let bad = offering("bad-job", &["carpentry"], None);
    let good = offering("good-job", &["carpentry"], None);
    seed_intent(&host, &bad, "rec_bad", "did:key:zBad", now, |_| {}).await;
    seed_intent(&host, &good, "rec_good", "did:key:zGood", now, |_| {}).await;
    put_job(&host, &bad, "rec_bad", now - 2).await;
    put_job(&host, &good, "rec_good", now - 1).await;

    host.fail_read(PUBLICATIONS, "rec_bad");
    let more = run_one(&host, &settings, now).await;
    assert!(!more, "a failed job waits before it is due again");
    let bad_job: MatchJob =
        store::get_json(&host, MATCH_JOBS, &bad.intent_id).await.unwrap().expect("job stays");
    assert_eq!(bad_job.tries, 1);
    assert!(bad_job.not_before_secs >= now + 60);
    assert!(!has_work(&host, now).await.unwrap());
    assert!(
        store::get_json::<_, MatchJob>(&host, MATCH_JOBS, &good.intent_id).await.unwrap().is_none(),
        "the later job still ran"
    );
    let mut due = bad_job.not_before_secs;
    for expected_tries in 2..=5u32 {
        host.fail_read(PUBLICATIONS, "rec_bad");
        let more = run_one(&host, &settings, due).await;
        assert!(!more, "a failed job waits before its next try");
        if expected_tries < 5 {
            let job: MatchJob =
                store::get_json(&host, MATCH_JOBS, &bad.intent_id).await.unwrap().unwrap();
            assert_eq!(job.tries, expected_tries);
            assert!(job.not_before_secs > due);
            due = job.not_before_secs;
        }
    }
    assert!(
        store::get_json::<_, MatchJob>(&host, MATCH_JOBS, &bad.intent_id).await.unwrap().is_none()
    );
    assert_eq!(load_counts(&host).await.jobs_dropped, 1);
}
