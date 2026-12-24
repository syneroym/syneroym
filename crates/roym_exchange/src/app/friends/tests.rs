use serde_json::{Value, json};
use syneroym_app_host::types::invocation::CallerOrigin;
use syneroym_identity::{Identity, substrate};
use syneroym_roym_core::{
    clock,
    intent::{self, IntentKind, IntentPayload, IntentStatus},
    method::exchange::{ExchangeSettings, FriendRef, friends::ForwardWantInput},
    paging, store,
    testing::TestHost,
};

use super::{
    forwarded_key,
    wants::{self, ForwardedWant, MAX_WANTS_PER_FRIEND, WantStatus, forward_want},
};
use crate::app::{
    FORWARDED_WANTS, FRIEND_SENDS, MATCH_JOBS, PUBLICATIONS, SETTINGS, SETTINGS_KEY,
    matching_jobs::{self, MATCH_JOBS_CAP, MatchJob, PublishedVersion, tests::open_settings},
    search_ops::tests::{sample_payload, sample_want_payload, signed_envelope},
    synorg,
};

pub(in crate::app) const FRIEND_B: &str = "did:key:zFriendB";
pub(in crate::app) const FRIEND_C: &str = "did:key:zFriendC";
const INBOX: &str = "did:key:zInbox";

pub(in crate::app) fn settings_with(friends: &[&str]) -> ExchangeSettings {
    let mut settings = open_settings();
    settings.friends = friends
        .iter()
        .map(|a| FriendRef { address: (*a).to_string(), label: String::new() })
        .collect();
    settings
}

/// An exchange with `FRIEND_B` and `FRIEND_C`, called by `FRIEND_B`.
pub(in crate::app) async fn host_with_friends() -> TestHost {
    let host = TestHost::default();
    store::ensure_coll(&host, SETTINGS, &[]).await.unwrap();
    store::put_json(&host, SETTINGS, SETTINGS_KEY, &settings_with(&[FRIEND_B, FRIEND_C]))
        .await
        .unwrap();
    call_from(&host, FRIEND_B);
    host
}

fn call_from(host: &TestHost, caller: &str) {
    host.set_caller_origin(CallerOrigin::Verified(caller.to_string()));
}

fn owner() -> (Identity, String) {
    let key = Identity::from_bytes(&[5; 32]);
    let issuer = substrate::derive_did_key(&key.public_key());
    (key, issuer)
}

/// A want of one owner, signed `age_secs` ago. The same slug gives the same
/// intent id.
pub(in crate::app) fn want(
    slug: &str,
    age_secs: u64,
    change: impl Fn(&mut IntentPayload),
) -> (String, String) {
    let (key, issuer) = owner();
    let now = clock::now_secs();
    let mut payload = sample_want_payload("int_x", now + 86_400);
    payload.slug = slug.to_string();
    payload.intent_id = intent::derive_intent_id(&issuer, payload.kind, slug).unwrap();
    payload.inbox_address = Some(INBOX.to_string());
    change(&mut payload);
    (signed_envelope(&payload, &key, now - age_secs), payload.intent_id)
}

async fn send(host: &TestHost, envelope: &str) -> Result<(), String> {
    forward_want(host, ForwardWantInput { envelope: envelope.to_string() })
        .await
        .map(|_| ())
        .map_err(|resp| resp.error.unwrap().message)
}

async fn row(host: &TestHost, friend: &str, intent_id: &str) -> Option<ForwardedWant> {
    store::get_json(host, FORWARDED_WANTS, &forwarded_key(friend, intent_id)).await.unwrap()
}

async fn jobs(host: &TestHost) -> Vec<MatchJob> {
    paging::query_all(host, MATCH_JOBS, None).await.unwrap()
}

async fn put_match_row(host: &TestHost, id: &str, friend: &str, intent_id: &str, state: &str) {
    super::sends::ensure_sends(host).await.unwrap();
    let row = json!({ "friend": friend, "kind": "match", "state": state, "intent_id": intent_id });
    store::put_json(host, FRIEND_SENDS, id, &row).await.unwrap();
}

async fn match_rows(host: &TestHost) -> Vec<(String, Value)> {
    let mut rows: Vec<(String, Value)> =
        paging::query_all_with_ids(host, FRIEND_SENDS, None).await.unwrap();
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    rows
}

#[tokio::test]
async fn a_want_from_a_friend_is_stored_with_one_job_and_no_publication() {
    let host = host_with_friends().await;
    let (envelope, intent_id) = want("doors", 2, |_| {});
    send(&host, &envelope).await.unwrap();

    let stored = row(&host, FRIEND_B, &intent_id).await.unwrap();
    assert_eq!(stored.status, WantStatus::Active);
    assert_eq!(stored.categories, "|carpentry|");
    assert!(row(&host, FRIEND_C, &intent_id).await.is_none());
    let queued = jobs(&host).await;
    assert_eq!(queued.len(), 1);
    assert_eq!(queued[0].forwarder.as_deref(), Some(FRIEND_B));
    let published: Vec<Value> =
        paging::query_all(&host, PUBLICATIONS, None).await.unwrap_or_default();
    assert!(published.is_empty());

    matching_jobs::forget_forwarded(&host, FRIEND_B, &intent_id).await.unwrap();
    send(&host, &envelope).await.unwrap();
    assert!(jobs(&host).await.is_empty(), "a repeat of the same version does nothing");
}

#[tokio::test]
async fn each_refusal_of_forward_want_stores_nothing() {
    let host = host_with_friends().await;
    let (envelope, intent_id) = want("doors", 2, |_| {});

    host.set_caller_origin(CallerOrigin::Internal);
    assert_eq!(send(&host, &envelope).await.unwrap_err(), "not-a-friend");
    call_from(&host, "did:key:zStranger");
    assert_eq!(send(&host, &envelope).await.unwrap_err(), "not-a-friend");

    call_from(&host, FRIEND_B);
    assert!(send(&host, &envelope.replace("Fix two doors", "Fix two walls")).await.is_err());
    let (key, issuer) = owner();
    let mut offering = sample_payload();
    offering.intent_id = intent::derive_intent_id(&issuer, offering.kind, &offering.slug).unwrap();
    let offering = signed_envelope(&offering, &key, clock::now_secs());
    assert_eq!(send(&host, &offering).await.unwrap_err(), "not-a-want");
    let (closed, _) = want("doors", 1, |p| p.want.as_mut().unwrap().closes_at_secs = 1_000);
    assert!(send(&host, &closed).await.unwrap_err().contains("close time"));
    assert!(row(&host, FRIEND_B, &intent_id).await.is_none());
    assert!(jobs(&host).await.is_empty());

    let bare = TestHost::default();
    call_from(&bare, FRIEND_B);
    assert_eq!(send(&bare, &envelope).await.unwrap_err(), "no-exchange");
}

#[tokio::test]
async fn a_new_want_is_refused_when_the_friend_keeps_too_many() {
    let host = host_with_friends().await;
    let (envelope, first) = want("doors", 2, |_| {});
    send(&host, &envelope).await.unwrap();
    let mut filler = row(&host, FRIEND_B, &first).await.unwrap();
    for i in 1..MAX_WANTS_PER_FRIEND {
        filler.intent_id = format!("int_filler_{i}");
        store::put_json(
            &host,
            FORWARDED_WANTS,
            &forwarded_key(FRIEND_B, &filler.intent_id),
            &filler,
        )
        .await
        .unwrap();
    }

    let (one_more, _) = want("windows", 2, |_| {});
    assert_eq!(send(&host, &one_more).await.unwrap_err(), "too-many-wants");
    let (newer, _) = want("doors", 1, |_| {});
    send(&host, &newer).await.expect("a new version of a kept want needs no room");
    call_from(&host, FRIEND_C);
    send(&host, &one_more).await.expect("one friend does not use the room of another");
}

#[tokio::test]
async fn a_withdrawn_or_paused_version_removes_jobs_and_waiting_matches() {
    for paused in [false, true] {
        let host = host_with_friends().await;
        let (first, intent_id) = want("doors", 4, |_| {});
        send(&host, &first).await.unwrap();
        put_match_row(&host, "waiting", FRIEND_B, &intent_id, "waiting").await;
        put_match_row(&host, "sent", FRIEND_B, &intent_id, "sent").await;
        put_match_row(&host, "other", FRIEND_C, &intent_id, "waiting").await;

        let (ended, _) = want("doors", 3, |p| {
            if paused {
                p.inbox_address = None;
            } else {
                p.status = IntentStatus::Withdrawn;
            }
        });
        send(&host, &ended).await.unwrap();
        let expected = if paused { WantStatus::Paused } else { WantStatus::Withdrawn };
        assert_eq!(row(&host, FRIEND_B, &intent_id).await.unwrap().status, expected);
        assert!(jobs(&host).await.is_empty());
        let left: Vec<String> = match_rows(&host).await.into_iter().map(|(id, _)| id).collect();
        assert_eq!(left, ["other", "sent"]);

        assert!(send(&host, &first).await.unwrap_err().contains("newer or equal"));
        let (again, _) = want("doors", 1, |_| {});
        send(&host, &again).await.unwrap();
        assert_eq!(row(&host, FRIEND_B, &intent_id).await.unwrap().status, WantStatus::Active);
        assert_eq!(jobs(&host).await.len(), 1);
    }
}

#[tokio::test]
async fn a_want_past_its_close_time_is_pruned() {
    let host = host_with_friends().await;
    let (envelope, intent_id) = want("doors", 2, |_| {});
    send(&host, &envelope).await.unwrap();
    let closes = row(&host, FRIEND_B, &intent_id).await.unwrap().closes_at_secs;

    wants::prune_closed(&host, closes - 1).await.unwrap();
    assert!(row(&host, FRIEND_B, &intent_id).await.is_some());
    wants::prune_closed(&host, closes).await.unwrap();
    assert!(row(&host, FRIEND_B, &intent_id).await.is_none());
}

#[tokio::test]
async fn saving_settings_without_a_friend_drops_only_what_is_held_for_it() {
    let host = host_with_friends().await;
    let (envelope, intent_id) = want("doors", 2, |_| {});
    for friend in [FRIEND_B, FRIEND_C] {
        call_from(&host, friend);
        send(&host, &envelope).await.unwrap();
        put_match_row(&host, friend, friend, &intent_id, "sent").await;
    }

    let mut input = serde_json::to_value(settings_with(&[FRIEND_C])).unwrap();
    input.as_object_mut().unwrap().retain(|key, _| key != "policy_version");
    synorg::set_settings(&host, serde_json::from_value(input).unwrap()).await.unwrap();

    assert!(row(&host, FRIEND_B, &intent_id).await.is_none());
    assert!(row(&host, FRIEND_C, &intent_id).await.is_some());
    let left: Vec<Option<String>> = jobs(&host).await.into_iter().map(|j| j.forwarder).collect();
    assert_eq!(left, [Some(FRIEND_C.to_string())]);
    assert_eq!(match_rows(&host).await.len(), 1);
}

#[tokio::test]
async fn friends_jobs_neither_delay_an_own_job_nor_are_dropped_for_it() {
    let host = host_with_friends().await;
    let now = clock::now_secs();
    matching_jobs::ensure_jobs(&host).await.unwrap();
    let job = |id: String, forwarder: Option<&str>| MatchJob {
        intent_id: id,
        record_id: "rec".to_string(),
        kind: IntentKind::Want,
        queued_at_secs: now - 100,
        tries: 0,
        not_before_secs: 0,
        forwarder: forwarder.map(str::to_string),
    };
    for i in 0..1_000 {
        let friend = job(format!("int_friend_{i}"), Some(FRIEND_B));
        store::put_json(&host, MATCH_JOBS, &format!("fwd|{i}"), &friend).await.unwrap();
    }
    for i in 0..MATCH_JOBS_CAP {
        let own = job(format!("int_own_{i}"), None);
        store::put_json(&host, MATCH_JOBS, &own.intent_id, &own).await.unwrap();
    }

    let version = PublishedVersion {
        intent_id: "int_newest".to_string(),
        record_id: "rec".to_string(),
        kind: IntentKind::Want,
        inbox_address: None,
    };
    matching_jobs::after_publish(&host, &version, false, now).await.unwrap();
    let queued = jobs(&host).await;
    assert_eq!(queued.iter().filter(|j| j.forwarder.is_some()).count(), 1_000);
    assert_eq!(queued.iter().filter(|j| j.forwarder.is_none()).count(), MATCH_JOBS_CAP);

    let mut warnings = Vec::new();
    let deadline = clock::now_ms() as u64 + 3_000;
    matching_jobs::run(&host, &open_settings(), &[], now, deadline, &mut warnings).await.unwrap();
    let after = jobs(&host).await;
    assert_eq!(after.iter().filter(|j| j.forwarder.is_some()).count(), 1_000);
    assert_eq!(after.iter().filter(|j| j.forwarder.is_none()).count(), MATCH_JOBS_CAP - 2);
}
