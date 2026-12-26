use std::collections::{BTreeSet, HashMap};

use serde_json::Value;
use syneroym_app_host::types::{
    invocation::CallerOrigin,
    proxy::CallTarget,
    queued::{CallStatus, QueuedState, ReceiverMailbox, Rejection},
};
use syneroym_roym_core::{
    clock,
    intent::{IntentPayload, IntentStatus},
    method::{
        catalog::IntentKeyInput,
        exchange::{ExchangeSettings, FriendRef, PublishInput},
    },
    paging, store,
    testing::{RecordedTrackedCall, TestHost},
};

use super::{OpenCall, Run, call_id, run};
use crate::app::{
    FRIEND_SENDS, NODE_STATE, PUBLICATIONS, SETTINGS, SETTINGS_KEY, counts,
    friends::{
        sends::{
            self, FriendSend, MAX_WANT_ROWS_PER_FRIEND, OpenWant, SendItem, SendState, SendWhat,
            want_row_id,
        },
        tests::{FRIEND_B, FRIEND_C, host_with_friends, settings_with, want},
    },
    matching_jobs,
    publication_ops::{publish, unpublish},
    status_cache::{self, CacheRowMap},
    synorg,
};

async fn settings(host: &TestHost) -> ExchangeSettings {
    synorg::load_settings(host).await.unwrap().unwrap()
}

async fn put_out(host: &TestHost, envelope: String) {
    host.set_caller_origin(CallerOrigin::Internal);
    publish(host, PublishInput { envelope, storefront: None, thumbnail: None }).await.unwrap();
    run_jobs(host).await;
}

async fn run_jobs(host: &TestHost) {
    let settings = settings(host).await;
    let mut warnings = Vec::new();
    let deadline = clock::now_ms() as u64 + 3_000;
    matching_jobs::run(host, &settings, &[], clock::now_secs(), deadline, &mut warnings)
        .await
        .unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
}

/// A published want of this exchange, with one waiting row for each friend.
async fn exchange_with_want(slug: &str) -> (TestHost, String) {
    let host = host_with_friends().await;
    let (envelope, intent_id) = want(slug, 3, |_| {});
    put_out(&host, envelope).await;
    (host, intent_id)
}

async fn drive(host: &TestHost) -> bool {
    let mut warnings = Vec::new();
    let settings = settings(host).await;
    run(host, &settings, clock::now_ms() as u64 + 3_000, &mut warnings).await.unwrap()
}

async fn row(host: &TestHost, friend: &str, intent_id: &str) -> FriendSend {
    sends::load(host, &want_row_id(friend, intent_id)).await.unwrap().unwrap()
}

async fn open_call(host: &TestHost, friend: &str) -> Option<OpenCall> {
    store::get_json(host, NODE_STATE, &call_id(friend)).await.unwrap()
}

fn keys(calls: &[RecordedTrackedCall]) -> Vec<String> {
    calls.iter().map(|c| c.options.as_ref().unwrap().idempotency_key.clone().unwrap()).collect()
}

fn calls_to(host: &TestHost, friend: &str) -> Vec<RecordedTrackedCall> {
    host.tracked_calls()
        .into_iter()
        .filter(|c| matches!(&c.target, CallTarget::Service(s) if s == friend))
        .collect()
}

fn answer(host: &TestHost, key: &str, state: QueuedState) {
    host.set_queued_status(
        key,
        Some(CallStatus {
            state,
            receiver_mailbox: ReceiverMailbox::NoMailbox,
            deposit_proofs: Vec::new(),
        }),
    );
}

fn refusal() -> QueuedState {
    QueuedState::Rejected(Rejection { code: "no".to_string(), signed: false })
}

/// Ends the wait of the friend's row and drives again.
async fn retry(host: &TestHost, friend: &str, intent_id: &str) {
    let mut waiting = row(host, friend, intent_id).await;
    waiting.not_before_secs = 0;
    sends::store(host, &waiting).await.unwrap();
    drive(host).await;
}

#[tokio::test]
async fn a_want_goes_to_every_friend_with_a_row_each_and_a_repeat_adds_none() {
    let (host, intent_id) = exchange_with_want("doors").await;
    for friend in [FRIEND_B, FRIEND_C] {
        let waiting = row(&host, friend, &intent_id).await;
        assert_eq!(waiting.state, SendState::Waiting);
    }
    let (again, _) = want("doors", 3, |_| {});
    put_out(&host, again).await;
    assert_eq!(row(&host, FRIEND_B, &intent_id).await.state, SendState::Waiting);
    let rows: Vec<FriendSend> = paging::query_all(&host, FRIEND_SENDS, None).await.unwrap();
    assert_eq!(rows.len(), 2);

    drive(&host).await;
    let sent = host.tracked_calls();
    assert_eq!(sent.len(), 2);
    let frame: Value =
        serde_json::from_str(&serde_json::from_str::<Vec<String>>(&sent[0].params).unwrap()[0])
            .unwrap();
    assert_eq!(frame["method"], "exchange.forward-want");
    assert!(!sent[0].queue.deposit_first);
    let until = sent[0].queue.retry_until_secs.unwrap();
    assert!(until <= clock::now_secs() + 30 * 86_400, "{until}");
}

#[tokio::test]
async fn a_want_without_the_notify_tick_goes_to_no_friend() {
    let host = host_with_friends().await;
    let (envelope, _) = want("doors", 3, |p| p.inbox_address = None);
    put_out(&host, envelope).await;
    drive(&host).await;
    assert!(host.tracked_calls().is_empty());
}

#[tokio::test]
async fn an_end_goes_only_to_the_friends_that_were_sent_the_want() {
    let paused = |p: &mut IntentPayload| p.inbox_address = None;
    let (host, intent_id) = exchange_with_want("doors").await;
    let mut unsent = row(&host, FRIEND_C, &intent_id).await;
    unsent.not_before_secs = clock::now_secs() + 3_600;
    sends::store(&host, &unsent).await.unwrap();
    drive(&host).await;
    assert_eq!(host.tracked_calls().len(), 1);

    let (envelope, _) = want("doors", 2, paused);
    put_out(&host, envelope).await;
    let told = row(&host, FRIEND_B, &intent_id).await;
    assert!(matches!(told.item, SendItem::Want { what: SendWhat::Paused, sent_before: true, .. }));
    assert!(sends::load(&host, &want_row_id(FRIEND_C, &intent_id)).await.unwrap().is_none());
}

#[tokio::test]
async fn an_answer_ends_the_call_and_a_waiting_one_keeps_it() {
    let (host, intent_id) = exchange_with_want("doors").await;
    drive(&host).await;
    let key = keys(&calls_to(&host, FRIEND_B))[0].clone();
    answer(&host, &key, QueuedState::Deposited);
    drive(&host).await;
    assert_eq!(row(&host, FRIEND_B, &intent_id).await.state, SendState::Sent);
    assert!(open_call(&host, FRIEND_B).await.is_some());

    answer(&host, &key, QueuedState::Delivered);
    drive(&host).await;
    assert_eq!(row(&host, FRIEND_B, &intent_id).await.state, SendState::Done);
    assert!(open_call(&host, FRIEND_B).await.is_none());
}

#[tokio::test]
async fn a_refused_call_waits_a_day_uses_a_new_key_and_stops_after_five() {
    let (host, intent_id) = exchange_with_want("doors").await;
    let mut seen = Vec::new();
    for tries in 1..=5 {
        retry(&host, FRIEND_B, &intent_id).await;
        let key = keys(&calls_to(&host, FRIEND_B)).pop().unwrap();
        assert!(!seen.contains(&key), "each try has its own key");
        seen.push(key.clone());
        answer(&host, &key, refusal());
        drive(&host).await;
        let after = row(&host, FRIEND_B, &intent_id).await;
        assert_eq!(after.tries, tries);
        if tries < 5 {
            assert_eq!(after.state, SendState::Waiting);
            assert!(after.not_before_secs >= clock::now_secs() + 86_000);
        } else {
            assert_eq!(after.state, SendState::Stopped);
        }
        assert!(open_call(&host, FRIEND_B).await.is_none());
    }
    assert_eq!(counts::load(&host).await.unwrap().forwards_refused, 1);
}

#[tokio::test]
async fn a_call_that_is_refused_at_once_is_a_failed_try() {
    let (host, intent_id) = exchange_with_want("doors").await;
    let next = row(&host, FRIEND_B, &intent_id).await.call_key();
    host.fail_enqueue(next);
    drive(&host).await;
    let after = row(&host, FRIEND_B, &intent_id).await;
    assert_eq!((after.state, after.tries), (SendState::Waiting, 1));
    assert!(open_call(&host, FRIEND_B).await.is_none());
}

#[tokio::test]
async fn a_given_up_call_stops_only_when_the_want_is_closed() {
    let (host, intent_id) = exchange_with_want("doors").await;
    drive(&host).await;
    let key = keys(&calls_to(&host, FRIEND_B))[0].clone();
    answer(&host, &key, QueuedState::GivenUp);
    drive(&host).await;
    assert_eq!(row(&host, FRIEND_B, &intent_id).await.tries, 1);

    retry(&host, FRIEND_B, &intent_id).await;
    let key = keys(&calls_to(&host, FRIEND_B)).pop().unwrap();
    let mut closing = row(&host, FRIEND_B, &intent_id).await;
    closing.keep_until_secs = clock::now_secs();
    sends::store(&host, &closing).await.unwrap();
    answer(&host, &key, QueuedState::GivenUp);
    drive(&host).await;
    assert_eq!(row(&host, FRIEND_B, &intent_id).await.state, SendState::Stopped);
}

#[tokio::test]
async fn a_call_with_no_status_is_sent_again_with_the_same_key() {
    let (host, intent_id) = exchange_with_want("doors").await;
    drive(&host).await;
    drive(&host).await;
    let sent = keys(&calls_to(&host, FRIEND_B));
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0], sent[1]);
    assert_eq!(row(&host, FRIEND_B, &intent_id).await.tries, 0);
}

#[tokio::test]
async fn a_stop_between_the_open_call_and_the_mark_only_deletes_the_call() {
    let (host, intent_id) = exchange_with_want("doors").await;
    let waiting = row(&host, FRIEND_B, &intent_id).await;
    let call = OpenCall {
        row_kind: "friend-call".to_string(),
        friend: FRIEND_B.to_string(),
        key: waiting.call_key(),
        row_id: waiting.id(),
    };
    store::ensure_coll(&host, NODE_STATE, &[]).await.unwrap();
    store::put_json(&host, NODE_STATE, &call_id(FRIEND_B), &call).await.unwrap();

    drive(&host).await;
    let sent = row(&host, FRIEND_B, &intent_id).await;
    assert!(matches!(sent.item, SendItem::Want { sent_before: true, .. }));
    assert_eq!(calls_to(&host, FRIEND_B).len(), 1);
}

#[tokio::test]
async fn a_new_version_is_sent_after_the_open_call_and_the_old_result_leaves_it() {
    let (host, intent_id) = exchange_with_want("doors").await;
    drive(&host).await;
    let first = keys(&calls_to(&host, FRIEND_B))[0].clone();
    answer(&host, &first, QueuedState::Pending);

    host.set_caller_origin(CallerOrigin::Internal);
    let (withdrawn, _) = want("doors", 2, |p| p.status = IntentStatus::Withdrawn);
    publish(&host, PublishInput { envelope: withdrawn, storefront: None, thumbnail: None })
        .await
        .unwrap();
    drive(&host).await;
    assert_eq!(calls_to(&host, FRIEND_B).len(), 1, "one open call at a time");

    answer(&host, &first, refusal());
    drive(&host).await;
    let next = row(&host, FRIEND_B, &intent_id).await;
    assert_eq!((next.state, next.tries), (SendState::Sent, 0));
    let sent = keys(&calls_to(&host, FRIEND_B));
    assert_eq!(sent.len(), 2);
    assert_ne!(sent[0], sent[1]);
}

#[tokio::test]
async fn a_done_or_stopped_row_is_sent_again_for_a_new_version() {
    for state in [SendState::Done, SendState::Stopped] {
        let (host, intent_id) = exchange_with_want("doors").await;
        let mut ended = row(&host, FRIEND_B, &intent_id).await;
        let old_key = ended.call_key();
        ended.state = state;
        ended.tries = 3;
        sends::store(&host, &ended).await.unwrap();
        let (newer, _) = want("doors", 1, |_| {});
        put_out(&host, newer).await;
        let again = row(&host, FRIEND_B, &intent_id).await;
        assert_eq!((again.state, again.tries), (SendState::Waiting, 0));
        assert_ne!(again.call_key(), old_key);
    }
}

#[tokio::test]
async fn an_error_on_one_row_waits_on_it_and_the_other_friend_still_gets_its_row() {
    let (host, bad_id) = exchange_with_want("doors").await;
    let (good_env, good_id) = want("plumbing", 3, |_| {});
    put_out(&host, good_env).await;
    let rows: Vec<(String, FriendSend)> =
        paging::query_all_with_ids(&host, FRIEND_SENDS, None).await.unwrap();
    for (id, stored) in rows {
        let keep = (stored.friend == FRIEND_B && stored.intent_id == bad_id)
            || (stored.friend == FRIEND_C && stored.intent_id == good_id);
        if !keep {
            sends::remove(&host, &id).await.unwrap();
        }
    }
    let bad = row(&host, FRIEND_B, &bad_id).await;
    host.fail_read(PUBLICATIONS, &bad.record_id);
    let again = drive(&host).await;
    assert!(!again, "the failed row waits and is not due again");
    let after = row(&host, FRIEND_B, &bad_id).await;
    assert!(after.not_before_secs > clock::now_secs());
    assert!(calls_to(&host, FRIEND_B).is_empty());
    assert_eq!(calls_to(&host, FRIEND_C).len(), 1);
}

#[tokio::test]
async fn a_repeat_send_obeys_the_floor_and_the_two_send_limit_and_turns() {
    let host = host_with_friends().await;
    let mut settings = settings(&host).await;
    let friends = [FRIEND_B, FRIEND_C, "did:key:zFriendD", "did:key:zFriendE"];
    settings.friends = friends
        .iter()
        .map(|address| FriendRef { address: (*address).to_string(), label: String::new() })
        .collect();
    store::put_json(&host, SETTINGS, SETTINGS_KEY, &settings).await.unwrap();
    store::ensure_coll(&host, NODE_STATE, &[]).await.unwrap();
    let now = clock::now_secs();
    for (i, friend) in friends.iter().enumerate() {
        let row = FriendSend {
            friend: (*friend).to_string(),
            intent_id: format!("int_repeat_{i}"),
            record_id: format!("rec_repeat_{i}"),
            item: SendItem::Want {
                what: SendWhat::Withdrawn,
                sent_before: true,
                envelope: Some("withdrawn".to_string()),
            },
            state: SendState::Sent,
            tries: 0,
            not_before_secs: 0,
            queued_at_secs: now,
            keep_until_secs: now + 3_600,
        };
        sends::store(&host, &row).await.unwrap();
        let call = OpenCall {
            row_kind: "friend-call".to_string(),
            friend: (*friend).to_string(),
            key: row.call_key(),
            row_id: row.id(),
        };
        store::put_json(&host, NODE_STATE, &call_id(friend), &call).await.unwrap();
    }

    let short = clock::now_ms().max(0) as u64 + 100;
    let mut warnings = Vec::new();
    run(&host, &settings, short, &mut warnings).await.unwrap();
    assert!(host.tracked_calls().is_empty(), "the floor stops a repeat");

    let again = drive(&host).await;
    assert!(!again);
    assert_eq!(host.tracked_calls().len(), 2, "a repeat counts as a send");
    drive(&host).await;
    assert_eq!(host.tracked_calls().len(), 4, "the next drive sends the others");
}

#[tokio::test]
async fn the_oldest_row_goes_first_even_when_it_has_the_highest_id() {
    let host = host_with_friends().await;
    sends::ensure_sends(&host).await.unwrap();
    let now = clock::now_secs();
    for i in 0..60u64 {
        let offering_record_id =
            if i == 0 { "zzzz-oldest".to_string() } else { format!("a{i:03}") };
        let row = FriendSend {
            friend: FRIEND_B.to_string(),
            intent_id: format!("int_offer_{i}"),
            record_id: "rec_want".to_string(),
            item: SendItem::Match {
                offering_intent_id: format!("int_offer_{i}"),
                offering_record_id: offering_record_id.clone(),
            },
            state: SendState::Waiting,
            tries: 0,
            not_before_secs: 0,
            queued_at_secs: if i == 0 { now - 1_000 } else { now - 100 + i },
            keep_until_secs: now + 3_600,
        };
        assert!(row.id().ends_with(&offering_record_id));
        sends::store(&host, &row).await.unwrap();
    }
    let settings = settings(&host).await;
    let views = status_cache::load_views(&host, &settings, now).await.unwrap();
    let mut tallies = counts::load(&host).await.unwrap();
    let mut warnings = Vec::new();
    let mut held = Run {
        host: &host,
        settings: &settings,
        views: &views,
        now,
        counts: &mut tallies,
        cache_rows: CacheRowMap::new(),
        due: HashMap::new(),
        warnings: &mut warnings,
    };
    let found = held.due_row(FRIEND_B).await.unwrap().unwrap();
    assert!(matches!(
        found.item,
        SendItem::Match { ref offering_intent_id, .. } if offering_intent_id == "int_offer_0"
    ));
}

#[tokio::test]
async fn a_drive_lists_each_friends_waiting_rows_once() {
    let host = host_with_friends().await;
    sends::ensure_sends(&host).await.unwrap();
    let now = clock::now_secs();
    for i in 0..60u64 {
        let row = FriendSend {
            friend: FRIEND_B.to_string(),
            intent_id: format!("int_gone_{i}"),
            record_id: format!("rec_gone_{i}"),
            item: SendItem::Match {
                offering_intent_id: format!("int_offer_{i}"),
                offering_record_id: format!("rec_offer_{i}"),
            },
            state: SendState::Waiting,
            tries: 0,
            not_before_secs: 0,
            queued_at_secs: now.saturating_sub(i),
            keep_until_secs: now + 3_600,
        };
        sends::store(&host, &row).await.unwrap();
    }
    let before = host.queries().len();
    let again = drive(&host).await;
    assert!(!again);
    let rows: Vec<FriendSend> = paging::query_all(&host, FRIEND_SENDS, None).await.unwrap();
    assert!(rows.is_empty(), "all match rows for a missing want were dropped");
    let waiting_reads = host.queries()[before..]
        .iter()
        .filter(|(collection, opts)| {
            collection == FRIEND_SENDS
                && opts.filter.as_deref().is_some_and(|filter| {
                    filter.contains("\"state\":\"waiting\"")
                        && filter.contains("\"friend\":\"did:key:zFriendB\"")
                })
        })
        .count();
    assert!(waiting_reads <= 1, "{waiting_reads} reads of waiting rows");
}

#[tokio::test]
async fn a_friend_that_is_off_has_one_call_and_does_not_hold_back_the_other() {
    let (host, intent_id) = exchange_with_want("doors").await;
    let one = row(&host, FRIEND_B, &intent_id).await;
    for i in 0..200 {
        let mut extra = one.clone();
        extra.intent_id = format!("int_extra_{i}");
        extra.record_id = format!("rec_extra_{i}");
        extra.item = SendItem::Want {
            what: SendWhat::Withdrawn,
            sent_before: true,
            envelope: Some("withdrawn".to_string()),
        };
        sends::store(&host, &extra).await.unwrap();
    }
    drive(&host).await;
    drive(&host).await;
    drive(&host).await;
    let open = open_call(&host, FRIEND_B).await.unwrap();
    assert_eq!(row(&host, FRIEND_C, &intent_id).await.state, SendState::Sent);
    let distinct: BTreeSet<String> = keys(&calls_to(&host, FRIEND_B)).into_iter().collect();
    assert_eq!(distinct.len(), 1, "only the open call is in the host's queue");

    answer(&host, &open.key, QueuedState::Delivered);
    drive(&host).await;
    let next = open_call(&host, FRIEND_B).await.unwrap();
    assert_ne!(next.row_id, open.row_id);
}

#[tokio::test]
async fn rows_past_their_time_are_deleted_in_every_state() {
    let (host, intent_id) = exchange_with_want("doors").await;
    let base = row(&host, FRIEND_B, &intent_id).await;
    let states = [SendState::Waiting, SendState::Sent, SendState::Done, SendState::Stopped];
    for (i, state) in states.into_iter().enumerate() {
        let mut old = base.clone();
        old.intent_id = format!("int_old_{i}");
        old.state = state;
        old.keep_until_secs = 1_000;
        sends::store(&host, &old).await.unwrap();
    }
    drive(&host).await;
    let left: Vec<FriendSend> = paging::query_all(&host, FRIEND_SENDS, None).await.unwrap();
    assert!(left.iter().all(|r| r.intent_id == intent_id), "{left:?}");
}

#[tokio::test]
async fn a_full_share_takes_no_new_want_but_still_takes_a_withdrawal() {
    let (host, intent_id) = exchange_with_want("doors").await;
    let mut one = row(&host, FRIEND_B, &intent_id).await;
    for i in 1..MAX_WANT_ROWS_PER_FRIEND {
        one.intent_id = format!("int_extra_{i}");
        sends::store(&host, &one).await.unwrap();
    }
    let friends = settings_with(&[FRIEND_B]).friends;
    let mut tallies = counts::load(&host).await.unwrap();
    let new = OpenWant { intent_id: "int_new", record_id: "rec", closes_at_secs: 1 };
    sends::queue_want(&host, &friends, new, clock::now_secs(), &mut tallies).await.unwrap();
    assert_eq!(tallies.forwards_cut, 1);
    assert!(sends::load(&host, &want_row_id(FRIEND_B, "int_new")).await.unwrap().is_none());

    let mut told = row(&host, FRIEND_B, &intent_id).await;
    told.item = SendItem::Want { what: SendWhat::Active, sent_before: true, envelope: None };
    sends::store(&host, &told).await.unwrap();
    host.set_caller_origin(CallerOrigin::Internal);
    let (withdrawn, _) = want("doors", 2, |p| p.status = IntentStatus::Withdrawn);
    publish(&host, PublishInput { envelope: withdrawn, storefront: None, thumbnail: None })
        .await
        .unwrap();
    let ended = row(&host, FRIEND_B, &intent_id).await;
    assert!(matches!(ended.item, SendItem::Want { what: SendWhat::Withdrawn, .. }));
}

#[tokio::test]
async fn a_friend_off_the_list_gets_a_withdrawal_but_no_want() {
    let (host, intent_id) = exchange_with_want("doors").await;
    store::put_json(&host, SETTINGS, SETTINGS_KEY, &settings_with(&[FRIEND_C])).await.unwrap();
    drive(&host).await;
    assert!(calls_to(&host, FRIEND_B).is_empty());
    assert_eq!(row(&host, FRIEND_B, &intent_id).await.state, SendState::Done);

    let mut told = row(&host, FRIEND_B, &intent_id).await;
    told.item = SendItem::Want { what: SendWhat::Active, sent_before: true, envelope: None };
    sends::store(&host, &told).await.unwrap();
    host.set_caller_origin(CallerOrigin::Internal);
    let (withdrawn, _) = want("doors", 2, |p| p.status = IntentStatus::Withdrawn);
    publish(&host, PublishInput { envelope: withdrawn, storefront: None, thumbnail: None })
        .await
        .unwrap();
    drive(&host).await;
    assert_eq!(calls_to(&host, FRIEND_B).len(), 1);
}

#[tokio::test]
async fn an_unpublished_want_waits_instead_of_going_out() {
    let (host, intent_id) = exchange_with_want("doors").await;
    host.set_caller_origin(CallerOrigin::Internal);
    unpublish(&host, IntentKeyInput { intent_id: intent_id.clone() }).await.unwrap();
    drive(&host).await;
    assert!(host.tracked_calls().is_empty());
    let held = row(&host, FRIEND_B, &intent_id).await;
    assert!(held.not_before_secs > clock::now_secs());
}

#[tokio::test]
async fn one_drive_reads_at_most_a_hundred_rows_and_none_is_left_behind() {
    let (host, intent_id) = exchange_with_want("doors").await;
    let one = row(&host, FRIEND_B, &intent_id).await;
    for i in 0..150 {
        let mut unlisted = one.clone();
        unlisted.intent_id = format!("int_extra_{i}");
        unlisted.record_id = format!("rec_extra_{i}");
        sends::store(&host, &unlisted).await.unwrap();
    }
    let waited = |rows: &[FriendSend]| rows.iter().filter(|r| r.not_before_secs > 0).count();

    drive(&host).await;
    let rows: Vec<FriendSend> = paging::query_all(&host, FRIEND_SENDS, None).await.unwrap();
    assert!(waited(&rows) <= 100, "{}", waited(&rows));
    drive(&host).await;
    drive(&host).await;
    let rows: Vec<FriendSend> = paging::query_all(&host, FRIEND_SENDS, None).await.unwrap();
    assert_eq!(waited(&rows), 150);
    assert_eq!(row(&host, FRIEND_B, &intent_id).await.state, SendState::Sent);
}
