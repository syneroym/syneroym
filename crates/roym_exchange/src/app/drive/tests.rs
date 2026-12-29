mod withdrawals;
use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::Duration,
};

use serde_json::{Value, json};
use syneroym_app_host::types::{
    proxy::{CallTarget, ProxyError},
    signing::SigningIdentity,
};
use syneroym_roym_core::{
    clock,
    deal::CommitmentKind,
    exchange::FAILED_AUTHORITY_RETRY_SECS,
    membership::MembershipEvidence,
    method::{
        exchange::{ExchangeSettings, FriendRef, reputation::SendReputationInput},
        inbox::NotifyRole,
        membership::{MemberStatusRow, MembershipChangesNext, MembershipChangesOutput},
    },
    reputation::records::WithdrawalLabel,
    testing::{HostCallKind, LoggedHostCall, TestHost, deal::DealFixture},
    transaction::DealRole,
};

use super::{
    drive_until,
    notify_queue::{self, QueueRow, QueueState},
    record_calls, reputation_sends, rounds,
    work_queues::feed_deadline,
};
use crate::app::{
    AUTHORITY_STATE, NODE_STATE, NOTIFY_QUEUE, SETTINGS, SETTINGS_KEY, SOURCES, STATUS_CACHE,
    counts, ensure_coll, get_json,
    matching_jobs::has_work,
    put_json,
    status_cache::{AuthorityState, CacheRow, cache_key, ensure_status_cache, load_state},
};

const OWNER: &str = "did:key:zOwner";

fn settings_for(authorities: &[(&str, &str)]) -> ExchangeSettings {
    let authorities: Vec<Value> = authorities
        .iter()
        .map(|(address, issuer)| {
            json!({ "address": address, "issuer_did": issuer, "label": "Guild" })
        })
        .collect();
    serde_json::from_value(json!({
        "name": "Guild", "rules": "r", "area": [], "categories": ["gardening"],
        "support_contact": "s@example.org", "dispute_path": "d",
        "retention_secs": 2_592_000,
        "publication_limits": { "window_secs": 86400, "max_per_window": 20 },
        "policy": { "mode": "members", "authorities": authorities },
        "status_cache_secs": 900,
    }))
    .unwrap()
}

async fn host_with(settings: &ExchangeSettings) -> TestHost {
    let host = TestHost::default();
    ensure_coll(&host, SETTINGS, &[]).await.unwrap();
    put_json(&host, SETTINGS, SETTINGS_KEY, settings).await.unwrap();
    ensure_status_cache(&host).await.unwrap();
    host
}

fn answering(host: &TestHost, service: &str, issuer: &str, members: Vec<MemberStatusRow>) {
    let issuer = issuer.to_string();
    host.on_call(service, "membership.changes", move |_params: String| {
        let out = MembershipChangesOutput {
            issuer_did: issuer.clone(),
            members: members.clone(),
            next: None,
            reload: false,
            answered_at_secs: clock::now_secs(),
        };
        Ok(serde_json::to_string(&out).unwrap())
    });
}

fn failing(host: &TestHost, service: &str) {
    host.on_call(service, "membership.changes", |_params: String| {
        Err(ProxyError::Internal("unreachable".to_string()))
    });
}

fn deadline() -> u64 {
    clock::now_ms() as u64 + 60_000
}

async fn rotation_of(host: &TestHost) -> u32 {
    let row: Option<Value> = get_json(host, NODE_STATE, "feed_rotation").await.unwrap();
    row.map(|row| row["rotation"].as_u64().unwrap() as u32).unwrap_or(0)
}

/// The addresses of the calls of one host call, in the order they were sent.
fn addresses(call: &LoggedHostCall) -> Vec<String> {
    call.calls
        .iter()
        .map(|c| match &c.target {
            CallTarget::Service(address) | CallTarget::Dependency(address) => address.clone(),
        })
        .collect()
}

#[tokio::test]
async fn a_failing_authority_does_not_stop_the_next_and_the_rotation_advances() {
    let settings = settings_for(&[("zAddrA", "zIssuerA"), ("zAddrB", "zIssuerB")]);
    let host = host_with(&settings).await;
    failing(&host, "zAddrA");
    answering(&host, "zAddrB", "zIssuerB", Vec::new());

    let out = drive_until(&host, deadline()).await.unwrap();
    assert!(!out.again, "a failed authority never sets again");
    let failed = load_state(&host, "zIssuerA").await.unwrap().unwrap();
    assert!(failed.last_error.is_some());
    assert_eq!(failed.last_ok_secs, None);
    let stored = load_state(&host, "zIssuerB").await.unwrap().unwrap();
    assert!(stored.last_ok_secs.is_some(), "the second authority was still read");
    assert_eq!(rotation_of(&host).await, 1);
}

#[tokio::test]
async fn the_first_authority_changes_with_each_drive() {
    let settings =
        settings_for(&[("zAddrA", "zIssuerA"), ("zAddrB", "zIssuerB"), ("zAddrC", "zIssuerC")]);
    let host = host_with(&settings).await;
    for (address, issuer) in
        [("zAddrA", "zIssuerA"), ("zAddrB", "zIssuerB"), ("zAddrC", "zIssuerC")]
    {
        answering(&host, address, issuer, Vec::new());
    }
    let mut firsts = Vec::new();
    for _ in 0..3 {
        for issuer in ["zIssuerA", "zIssuerB", "zIssuerC"] {
            host.remove_storage_row(AUTHORITY_STATE, issuer);
        }
        let seen = host.call_log().len();
        drive_until(&host, deadline()).await.unwrap();
        let log = host.call_log();
        let batch = log[seen..].iter().find(|c| c.kind == HostCallKind::Batch(3)).unwrap();
        firsts.push(addresses(batch)[0].clone());
    }
    assert_eq!(firsts, vec!["zAddrA", "zAddrB", "zAddrC"]);
}

#[tokio::test]
async fn a_whole_batch_busy_answer_falls_back_to_plain_calls() {
    let settings = settings_for(&[("zAddrA", "zIssuerA"), ("zAddrB", "zIssuerB")]);
    let host = host_with(&settings).await;
    answering(&host, "zAddrA", "zIssuerA", Vec::new());
    answering(&host, "zAddrB", "zIssuerB", Vec::new());
    host.fail_call_all(ProxyError::Internal("call-all busy: try again".to_string()));

    drive_until(&host, deadline()).await.unwrap();
    let kinds: Vec<HostCallKind> = host.call_log().iter().map(|c| c.kind).collect();
    assert_eq!(kinds, vec![HostCallKind::Batch(2), HostCallKind::Single, HostCallKind::Single]);
    for issuer in ["zIssuerA", "zIssuerB"] {
        let state = load_state(&host, issuer).await.unwrap().unwrap();
        assert!(state.last_ok_secs.is_some(), "{issuer} was read by a plain call");
    }
}

#[tokio::test]
async fn the_own_authority_is_called_alone_before_the_remote_batch() {
    let settings =
        settings_for(&[("zAddrOwn", OWNER), ("zAddrA", "zIssuerA"), ("zAddrB", "zIssuerB")]);
    let host = host_with(&settings).await;
    host.set_signing_id(SigningIdentity {
        signing_did: "did:key:zSigning".to_string(),
        pubkey_hex: String::new(),
        owner_did: Some(OWNER.to_string()),
    });
    answering(&host, "membership", OWNER, Vec::new());
    answering(&host, "zAddrA", "zIssuerA", Vec::new());
    answering(&host, "zAddrB", "zIssuerB", Vec::new());

    drive_until(&host, deadline()).await.unwrap();
    let log = host.call_log();
    let batch_at = log.iter().position(|c| c.kind == HostCallKind::Batch(2)).unwrap();
    assert!(batch_at > 0, "the own authority is read before the batch");
    for call in &log[..batch_at] {
        assert_eq!(call.kind, HostCallKind::Single);
        assert_eq!(addresses(call), vec!["membership"]);
    }
    assert_eq!(log.len(), batch_at + 1, "the own authority is not in the remote batch");
}

#[tokio::test]
async fn a_failed_authority_is_not_called_again_in_the_same_or_the_next_drive() {
    let settings = settings_for(&[("zAddrA", "zIssuerA"), ("zAddrB", "zIssuerB")]);
    let host = host_with(&settings).await;
    failing(&host, "zAddrA");
    let b_calls = Arc::new(AtomicUsize::new(0));
    let b_counter = b_calls.clone();
    host.on_call("zAddrB", "membership.changes", move |_params: String| {
        let call = b_counter.fetch_add(1, Ordering::SeqCst);
        let now = clock::now_secs();
        let out = if call == 0 {
            MembershipChangesOutput {
                issuer_did: "zIssuerB".to_string(),
                members: vec![MemberStatusRow {
                    member_did: "did:key:zMember".to_string(),
                    evidence: MembershipEvidence::default(),
                    updated_at_secs: now,
                }],
                next: Some(MembershipChangesNext {
                    since_secs: now,
                    after_member: Some("did:key:zMember".to_string()),
                }),
                reload: false,
                answered_at_secs: now,
            }
        } else {
            MembershipChangesOutput {
                issuer_did: "zIssuerB".to_string(),
                members: Vec::new(),
                next: None,
                reload: false,
                answered_at_secs: now,
            }
        };
        Ok(serde_json::to_string(&out).unwrap())
    });

    let out = drive_until(&host, deadline()).await.unwrap();
    assert!(!out.again, "{out:?}");
    let calls_to = |service: &str| {
        host.call_log()
            .iter()
            .flat_map(|call| call.calls.iter())
            .filter(|call| match &call.target {
                CallTarget::Service(address) | CallTarget::Dependency(address) => {
                    address == service
                }
            })
            .count()
    };
    assert_eq!(calls_to("zAddrA"), 1, "the failed authority is tried once in the drive");
    assert_eq!(b_calls.load(Ordering::SeqCst), 2, "the working authority still made progress");

    drive_until(&host, deadline()).await.unwrap();
    assert_eq!(calls_to("zAddrA"), 1, "the next drive right away leaves it alone");

    let mut state = load_state(&host, "zIssuerA").await.unwrap().unwrap();
    let now = clock::now_secs();
    state.last_ok_secs = Some(now);
    state.last_full_secs = Some(now);
    state.full_read_started_secs = Some(now);
    state.last_error_secs = Some(now.saturating_sub(FAILED_AUTHORITY_RETRY_SECS + 1));
    put_json(&host, AUTHORITY_STATE, "zIssuerA", &state).await.unwrap();
    drive_until(&host, deadline()).await.unwrap();
    assert_eq!(calls_to("zAddrA"), 2, "after the retry wait it is tried again");
}

#[tokio::test]
async fn an_authority_that_left_the_policy_loses_its_rows_and_state() {
    let settings = settings_for(&[("zAddrA", "zIssuerA")]);
    let host = host_with(&settings).await;
    answering(&host, "zAddrA", "zIssuerA", Vec::new());
    let now = clock::now_secs();
    put_json(&host, AUTHORITY_STATE, "zGone", &AuthorityState::new("zAddrGone", now))
        .await
        .unwrap();
    let row = CacheRow {
        issuer_did: "zGone".to_string(),
        member_did: "did:key:zM".to_string(),
        evidence: MembershipEvidence::default(),
        authority_updated_at_secs: now,
        read_at_secs: now,
        listed_windows_synced: true,
        valid_from_secs: 0,
        valid_until_secs: 0,
        intent_suspensions: Vec::new(),
    };
    put_json(&host, STATUS_CACHE, &cache_key("zGone", "did:key:zM"), &row).await.unwrap();

    rounds::remove_dropped_authorities(&host, &settings).await.unwrap();
    assert!(load_state(&host, "zGone").await.unwrap().is_none());
    assert!(host.stored_rows(STATUS_CACHE).is_empty());
}

#[tokio::test]
async fn allow_list_push_runs_on_a_node_with_no_exchange_settings() {
    use std::sync::{Arc, Mutex};

    let host = TestHost::default();
    let seen = Arc::new(Mutex::new(Vec::<Vec<String>>::new()));
    let sink = seen.clone();
    host.on_call("inbox", "inbox.set-allowed", move |params: String| {
        let input: Value = serde_json::from_str(&params).unwrap();
        let list: Vec<String> = input["exchanges"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect();
        sink.lock().unwrap().push(list);
        Ok("{}".to_string())
    });
    put_json(&host, SOURCES, "did:key:hSource", &json!({ "did": "did:key:hSource" }))
        .await
        .unwrap();
    let out = drive_until(&host, deadline()).await.unwrap();
    assert_eq!(out.rounds, 0);
    assert_eq!(seen.lock().unwrap().as_slice(), [vec!["did:key:hSource".to_string()]]);
}

#[tokio::test]
async fn a_feed_error_is_a_warning_and_the_queue_still_runs() {
    let settings = settings_for(&[("zAddr", "zIssuer")]);
    let host = host_with(&settings).await;
    answering(&host, "zAddr", "zIssuer", Vec::new());
    host.fail_read(AUTHORITY_STATE, "*");
    let now = clock::now_secs();
    notify_queue::ensure_queue(&host).await.unwrap();
    let row = QueueRow {
        key: "nt:stale".to_string(),
        role: NotifyRole::Wanter,
        own_intent_id: "int_missing".to_string(),
        own_record_id: "rec_1".to_string(),
        own_issuer: "did:key:zOwner".to_string(),
        match_intent_id: "int_o".to_string(),
        matched_record_id: "rec_m".to_string(),
        inbox_address: "did:key:zInbox".to_string(),
        source_exchange: "did:key:zExchange".to_string(),
        matched_envelope: None,
        retry_until_secs: now + 3_600,
        keep_until_secs: now + 3_600,
        state: QueueState::Queued,
        stopped: false,
        tries: 0,
        queued_at_secs: now,
        not_before_secs: 0,
        daily_limited_day: None,
        last_polled_secs: 0,
    };
    put_json(&host, NOTIFY_QUEUE, &row.key, &row).await.unwrap();
    let out = drive_until(&host, deadline()).await.unwrap();
    assert!(!out.warnings.is_empty(), "the feed error must be a warning");
    assert_eq!(counts::load(&host).await.unwrap().dropped_stale, 1);
    assert!(host.stored_rows(NOTIFY_QUEUE).is_empty());
}

#[tokio::test]
async fn future_and_sent_rows_do_not_reserve_feed_time() {
    let host = TestHost::default();
    let now = clock::now_secs();
    notify_queue::ensure_queue(&host).await.unwrap();
    let future = QueueRow {
        key: "nt:future".to_string(),
        role: NotifyRole::Wanter,
        own_intent_id: "int_w".to_string(),
        own_record_id: "rec_w".to_string(),
        own_issuer: "did:key:zOwner".to_string(),
        match_intent_id: "int_o".to_string(),
        matched_record_id: "rec_o".to_string(),
        inbox_address: "did:key:zInbox".to_string(),
        source_exchange: "did:key:zExchange".to_string(),
        matched_envelope: None,
        retry_until_secs: now + 3_600,
        keep_until_secs: now + 3_600,
        state: QueueState::Queued,
        stopped: false,
        tries: 0,
        queued_at_secs: now,
        not_before_secs: now + 3_600,
        daily_limited_day: None,
        last_polled_secs: 0,
    };
    put_json(&host, NOTIFY_QUEUE, &future.key, &future).await.unwrap();
    for i in 0..60u64 {
        let mut row = future.clone();
        row.key = format!("nt:sent{i}");
        row.state = QueueState::Sent;
        row.not_before_secs = 0;
        row.last_polled_secs = i;
        put_json(&host, NOTIFY_QUEUE, &row.key, &row).await.unwrap();
    }
    let mut warnings = Vec::new();
    let deadline = clock::now_ms().max(0) as u64 + 5_000;
    let effective = feed_deadline(&host, deadline, now, &mut warnings).await;
    assert_eq!(effective, deadline);
    assert!(warnings.is_empty());
    assert!(!notify_queue::has_work(&host, now).await.unwrap());
}

#[tokio::test]
async fn an_off_friend_does_not_stop_the_feed_or_a_notification_in_one_drive() {
    use crate::app::{
        friends::sends::{self as friend_store, FriendSend, SendItem, SendState, SendWhat},
        matching_jobs::tests::{offering, seed_intent, want},
    };

    let friend = "did:key:zOffFriend";
    let mut settings = settings_for(&[("zAddr", "zIssuer")]);
    settings.friends = vec![FriendRef { address: friend.to_string(), label: String::new() }];
    let host = host_with(&settings).await;
    let now = clock::now_secs();
    answering(&host, "zAddr", "zIssuer", Vec::new());
    host.on_call("inbox", "inbox.address", |_| {
        Ok(json!({ "address": "did:key:zLocalInbox" }).to_string())
    });
    let offer = offering("off-friend-offer", &["carpentry"], None);
    seed_intent(&host, &offer, "rec_off_friend_o", "did:key:zSeller", now, |_| {}).await;
    let wanted =
        want("off-friend-want", &["carpentry"], Some("did:key:zRemoteInbox"), now + 36_000);
    seed_intent(&host, &wanted, "rec_off_friend_w", "did:key:zWanter", now, |_| {}).await;
    for issuer in ["did:key:zSeller", "did:key:zWanter"] {
        let row = CacheRow {
            issuer_did: "zIssuer".to_string(),
            member_did: issuer.to_string(),
            evidence: MembershipEvidence::default(),
            authority_updated_at_secs: now,
            read_at_secs: now,
            listed_windows_synced: true,
            valid_from_secs: now.saturating_sub(10),
            valid_until_secs: now + 3_600,
            intent_suspensions: Vec::new(),
        };
        put_json(&host, STATUS_CACHE, &cache_key("zIssuer", issuer), &row).await.unwrap();
    }
    let request = notify_queue::QueueRequest {
        role: NotifyRole::Wanter,
        own_intent_id: &wanted.intent_id,
        own_record_id: "rec_off_friend_w",
        own_issuer: "did:key:zWanter",
        inbox_address: "did:key:zRemoteInbox",
        match_intent_id: &offer.intent_id,
        matched_record_id: "rec_off_friend_o",
        matched_envelope: "{\"record\":\"rec_off_friend_o\"}",
        keep_envelope: false,
        want_closes_at_secs: now + 36_000,
        source_exchange: "did:key:zExchange",
    };
    let mut tallies = counts::load(&host).await.unwrap();
    notify_queue::enqueue(&host, &request, &mut tallies, now).await.unwrap();
    counts::save(&host, &tallies).await.unwrap();
    friend_store::ensure_sends(&host).await.unwrap();
    let friend_row = FriendSend {
        friend: friend.to_string(),
        intent_id: "int_off_friend".to_string(),
        record_id: "rec_off_friend".to_string(),
        item: SendItem::Want {
            what: SendWhat::Withdrawn,
            sent_before: true,
            envelope: Some("withdrawn".to_string()),
        },
        state: SendState::Waiting,
        tries: 0,
        not_before_secs: 0,
        queued_at_secs: now,
        keep_until_secs: now + 3_600,
    };
    friend_store::store(&host, &friend_row).await.unwrap();

    let out = drive_until(&host, deadline()).await.unwrap();
    assert!(out.warnings.is_empty(), "{out:?}");
    assert!(load_state(&host, "zIssuer").await.unwrap().unwrap().last_ok_secs.is_some());
    let tracked = host.tracked_calls();
    assert!(
        tracked.iter().any(
            |call| matches!(&call.target, CallTarget::Service(s) if s == "did:key:zRemoteInbox")
        )
    );
    assert!(
        tracked.iter().any(|call| matches!(&call.target, CallTarget::Service(s) if s == friend))
    );
}

#[tokio::test]
async fn a_slow_feed_still_leaves_time_for_a_job_and_a_send() {
    use crate::app::matching_jobs::tests::{offering, put_job, seed_intent, want};

    let settings = settings_for(&[("zAddr", "zIssuer")]);
    let host = host_with(&settings).await;
    let now = clock::now_secs();
    let slow = Duration::from_millis(3_000);
    host.on_call("zAddr", "membership.changes", move |_| {
        thread::sleep(slow);
        Err(ProxyError::Internal("slow".to_string()))
    });
    host.on_call("inbox", "inbox.address", |_| {
        Ok(json!({ "address": "did:key:zLocalInbox" }).to_string())
    });
    let offer = offering("slow-offer", &["carpentry"], None);
    seed_intent(&host, &offer, "rec_o", "did:key:zSeller", now, |_| {}).await;
    let wanted = want("slow-want", &["carpentry"], Some("did:key:zRemoteInbox"), now + 36_000);
    seed_intent(&host, &wanted, "rec_w", "did:key:zWanter", now, |_| {}).await;
    put_job(&host, &offer, "rec_o", now).await;
    for issuer in ["did:key:zSeller", "did:key:zWanter"] {
        let row = CacheRow {
            issuer_did: "zIssuer".to_string(),
            member_did: issuer.to_string(),
            evidence: MembershipEvidence::default(),
            authority_updated_at_secs: now,
            read_at_secs: now,
            listed_windows_synced: true,
            valid_from_secs: now.saturating_sub(10),
            valid_until_secs: now + 3_600,
            intent_suspensions: Vec::new(),
        };
        put_json(&host, STATUS_CACHE, &cache_key("zIssuer", issuer), &row).await.unwrap();
    }
    let deadline = clock::now_ms().max(0) as u64 + 5_000;
    let out = drive_until(&host, deadline).await.unwrap();
    assert!(out.rounds >= 1, "the slow feed ran");
    assert_eq!(host.tracked_calls().len(), 1, "the queued send still ran");
    assert!(!has_work(&host, now).await.unwrap());
}

#[tokio::test]
async fn an_owed_send_goes_before_the_work_that_fills_a_drive() {
    use crate::app::{
        matching_jobs::tests::{offering, put_job, seed_intent},
        reputation_client::sends,
    };

    let settings = settings_for(&[("zAddr", "zIssuer")]);
    let host = host_with(&settings).await;
    host.on_call("zAddr", "membership.changes", |_| {
        thread::sleep(Duration::from_millis(3_000));
        Err(ProxyError::Internal("slow".to_string()))
    });
    host.on_call("inbox", "inbox.address", |_| {
        Ok(json!({ "address": "did:key:zLocalInbox" }).to_string())
    });
    let offer = offering("owed-offer", &["carpentry"], None);
    seed_intent(&host, &offer, "rec_o", "did:key:zSeller", clock::now_secs(), |_| {}).await;
    put_job(&host, &offer, "rec_o", clock::now_secs()).await;

    let home = "did:key:zHome";
    let asked = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&asked);
    host.on_call(home, "exchange.info", move |_| {
        count.fetch_add(1, Ordering::SeqCst);
        Ok(json!({ "issuer_did": "did:key:zOwner" }).to_string())
    });
    let deal = DealFixture::new(home, &[(DealRole::QuoteAuthor, CommitmentKind::Fulfilment)]);
    let envelope = deal.withdrawal(DealRole::QuoteAuthor, WithdrawalLabel::Forgiven);
    let input = SendReputationInput { envelope, home_exchange: home.to_string() };
    sends::send_reputation(&host, input).await.unwrap();
    // A drive with no time for a call owes the send.
    let mut warnings = Vec::new();
    let deadline = clock::now_ms() as u64 + 1_000;
    reputation_sends::run(&host, deadline, &mut record_calls::Calls::default(), &mut warnings)
        .await;
    assert_eq!(asked.load(Ordering::SeqCst), 0);

    // The feed leaves too little time for a call at the end of this drive.
    drive_until(&host, clock::now_ms() as u64 + 4_500).await.unwrap();

    assert_eq!(asked.load(Ordering::SeqCst), 1);
}
