use syneroym_app_host::types::{
    invocation::CallerOrigin, proxy::CallTarget, signing::SigningIdentity,
};
use syneroym_identity::{Identity, substrate};
use syneroym_roym_core::{
    clock,
    intent::{self, IntentKind, IntentPayload, IntentStatus},
    membership::{ModerationAction, ModerationDecisionPayload, ModerationScope},
    method::{
        catalog::IntentKeyInput,
        exchange::{
            AuthorityRef, PolicyMode, PublishInput, PublishingPolicy,
            friends::{ForwardWantInput, ForwardedMatchInput},
        },
    },
    paging, store,
    testing::{TestHost, register_inbox_address},
};

use super::{
    FRIEND_B, FRIEND_C, INBOX, host_with_friends, owner, signed_envelope, want, work_jobs,
};
use crate::app::{
    DECISIONS, FRIEND_SENDS, NOTIFY_QUEUE, SETTINGS, SETTINGS_KEY, STATUS_CACHE,
    drive::{
        friend_sends,
        notify_queue::{self, QueueRow},
    },
    friends::{
        matches::{self, MAX_MATCHES_PER_WANT},
        sends::{self, FriendSend, SendItem, want_row_id},
        wants::forward_want,
    },
    hide_ops::{HideDecisionRow, rewrite_intent},
    matching_jobs::tests::offering,
    publication_ops,
    status_cache::{CacheRow, cache_key, tests::signed_decision},
    synorg,
};

fn offer(slug: &str, change: impl Fn(&mut IntentPayload)) -> (String, String) {
    offer_by(Identity::from_bytes(&[8; 32]), slug, change)
}

fn offer_by(key: Identity, slug: &str, change: impl Fn(&mut IntentPayload)) -> (String, String) {
    let issuer = substrate::derive_did_key(&key.public_key());
    let mut payload = offering(slug, &["carpentry"], Some(INBOX));
    payload.intent_id = intent::derive_intent_id(&issuer, IntentKind::Offer, slug).unwrap();
    change(&mut payload);
    let id = payload.intent_id.clone();
    (signed_envelope(&payload, &key, clock::now_secs()), id)
}

/// A want published here and sent to friend B.
async fn host_that_sent_a_want() -> (TestHost, String) {
    let host = host_with_friends().await;
    register_inbox_address(&host, "did:key:zNodeInbox");
    let (envelope, want_id) = want("doors", 3, |_| {});
    put_out(&host, envelope).await;
    let settings = synorg::load_settings(&host).await.unwrap().unwrap();
    let deadline = clock::now_ms() as u64 + 3_000;
    friend_sends::run(&host, &settings, deadline, &mut Vec::new()).await.unwrap();
    host.set_caller_origin(CallerOrigin::Verified(FRIEND_B.to_string()));
    (host, want_id)
}

async fn put_out(host: &TestHost, envelope: String) {
    host.set_caller_origin(CallerOrigin::Internal);
    publication_ops::publish(host, PublishInput { envelope, storefront: None, thumbnail: None })
        .await
        .unwrap();
    work_jobs(host).await;
    host.set_caller_origin(CallerOrigin::Verified(FRIEND_B.to_string()));
}

async fn told(host: &TestHost, want_id: &str, matched: &str) -> Result<(), String> {
    let input = ForwardedMatchInput {
        want_id: want_id.to_string(),
        matched: matched.to_string(),
        source_exchange: FRIEND_B.to_string(),
    };
    matches::forwarded_match(host, input)
        .await
        .map(|_| ())
        .map_err(|response| response.error.unwrap().message)
}

async fn queued(host: &TestHost) -> Vec<QueueRow> {
    paging::query_all(host, NOTIFY_QUEUE, None).await.unwrap_or_default()
}

/// Sends the queued notifications and returns what went to the inbox.
async fn send_queued(host: &TestHost) -> Vec<String> {
    let settings = synorg::load_settings(host).await.unwrap().unwrap();
    let now = clock::now_secs();
    let deadline = clock::now_ms() as u64 + 3_000;
    let mut warnings = Vec::new();
    notify_queue::run(host, &settings, &[], now, deadline, &mut warnings).await.unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    host.tracked_calls()
        .into_iter()
        .filter(|call| matches!(&call.target, CallTarget::Service(s) if s == INBOX))
        .map(|call| call.params)
        .collect()
}

#[tokio::test]
async fn a_friends_match_is_queued_once_and_sent_with_its_own_envelope() {
    let (host, want_id) = host_that_sent_a_want().await;
    let (envelope, offering_id) = offer("chair", |_| {});
    told(&host, &want_id, &envelope).await.unwrap();
    told(&host, &want_id, &envelope).await.unwrap();

    let rows = queued(&host).await;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].match_intent_id, offering_id);
    assert_eq!(rows[0].source_exchange, FRIEND_B);
    assert_eq!(rows[0].own_issuer, owner().1);
    assert_eq!(rows[0].inbox_address, INBOX);
    assert_eq!(rows[0].matched_envelope.as_deref(), Some(envelope.as_str()));

    let sent = send_queued(&host).await;
    assert_eq!(sent.len(), 1);
    assert!(sent[0].contains(&offering_id) && sent[0].contains(FRIEND_B), "{}", sent[0]);
    let finished = queued(&host).await;
    assert_eq!(finished.len(), 1);
    assert!(finished[0].matched_envelope.is_none(), "the envelope leaves queued rows");
}

#[tokio::test]
async fn a_match_found_here_and_by_a_friend_is_one_notification() {
    let (host, want_id) = host_that_sent_a_want().await;
    let (envelope, _) = offer("chair", |_| {});
    put_out(&host, envelope.clone()).await;
    assert_eq!(queued(&host).await.len(), 1);
    told(&host, &want_id, &envelope).await.unwrap();
    assert_eq!(queued(&host).await.len(), 1);
}

#[tokio::test]
async fn only_a_friend_naming_itself_is_heard() {
    let (host, want_id) = host_that_sent_a_want().await;
    let (envelope, _) = offer("chair", |_| {});
    let mut input = ForwardedMatchInput {
        want_id: want_id.clone(),
        matched: envelope.clone(),
        source_exchange: FRIEND_C.to_string(),
    };
    let refused = matches::forwarded_match(&host, input.clone()).await.unwrap_err().error.unwrap();
    assert_eq!(refused.message, "source-mismatch");

    input.source_exchange = "did:key:zStranger".to_string();
    host.set_caller_origin(CallerOrigin::Verified("did:key:zStranger".to_string()));
    let refused = matches::forwarded_match(&host, input).await.unwrap_err().error.unwrap();
    assert_eq!(refused.message, "not-a-friend");

    host.set_caller_origin(CallerOrigin::Internal);
    assert_eq!(told(&host, &want_id, &envelope).await.unwrap_err(), "not-a-friend");
    assert!(queued(&host).await.is_empty());
}

#[tokio::test]
async fn a_want_the_friend_was_not_sent_is_unknown() {
    let (host, want_id) = host_that_sent_a_want().await;
    let (envelope, _) = offer("chair", |_| {});
    assert_eq!(told(&host, "int_none", &envelope).await.unwrap_err(), "want-unknown");

    let mut row = sends::load(&host, &want_row_id(FRIEND_B, &want_id)).await.unwrap().unwrap();
    if let SendItem::Want { sent_before, .. } = &mut row.item {
        *sent_before = false;
    }
    sends::store(&host, &row).await.unwrap();
    assert_eq!(told(&host, &want_id, &envelope).await.unwrap_err(), "want-unknown");
}

#[tokio::test]
async fn a_want_that_is_gone_or_no_longer_asks_is_unknown() {
    let (envelope, _) = offer("chair", |_| {});
    let (host, want_id) = host_that_sent_a_want().await;
    host.set_caller_origin(CallerOrigin::Internal);
    publication_ops::unpublish(&host, IntentKeyInput { intent_id: want_id.clone() }).await.unwrap();
    host.set_caller_origin(CallerOrigin::Verified(FRIEND_B.to_string()));
    assert_eq!(told(&host, &want_id, &envelope).await.unwrap_err(), "want-unknown");

    let (host, want_id) = host_that_sent_a_want().await;
    let (quiet, _) = want("doors", 2, |p| p.inbox_address = None);
    put_out(&host, quiet).await;
    assert_eq!(told(&host, &want_id, &envelope).await.unwrap_err(), "want-unknown");
}

#[tokio::test]
async fn an_edited_want_takes_no_match_for_the_old_one() {
    let (host, want_id) = host_that_sent_a_want().await;
    let (envelope, _) = offer("chair", |_| {});
    let (edited, _) = want("doors", 2, |p| p.categories = vec!["plumbing".to_string()]);
    put_out(&host, edited).await;
    assert_eq!(told(&host, &want_id, &envelope).await.unwrap_err(), "not-a-match");
}

#[tokio::test]
async fn an_offering_that_does_not_fit_is_refused() {
    let (host, want_id) = host_that_sent_a_want().await;
    let (other_trade, _) = offer("pipes", |p| p.categories = vec!["plumbing".to_string()]);
    let (stopped, _) = offer("chair", |p| p.status = IntentStatus::Draft);
    let (of_the_wanter, _) = offer_by(Identity::from_bytes(&[5; 32]), "mine", |_| {});
    for envelope in [other_trade, stopped, of_the_wanter, want("other", 1, |_| {}).0] {
        assert_eq!(told(&host, &want_id, &envelope).await.unwrap_err(), "not-a-match");
    }
    assert!(told(&host, &want_id, "not an envelope").await.is_err());
    assert!(queued(&host).await.is_empty());
}

#[tokio::test]
async fn an_offering_hidden_here_is_refused_and_dropped_while_it_waits() {
    for members in [false, true] {
        let (host, want_id) = host_that_sent_a_want().await;
        let (envelope, offering_id) = offer("chair", |_| {});
        told(&host, &want_id, &envelope).await.unwrap();
        if members {
            as_members(&host, &[&owner().1, &offer_issuer()]).await;
        }
        hide_here(&host, &offering_id).await;
        assert!(send_queued(&host).await.is_empty(), "members={members}");
        assert!(queued(&host).await.is_empty(), "members={members}");
        assert_eq!(
            told(&host, &want_id, &envelope).await.unwrap_err(),
            "not-a-match",
            "members={members}"
        );
    }
}

#[tokio::test]
async fn a_hidden_want_drops_the_waiting_match() {
    for members in [false, true] {
        let (host, want_id) = host_that_sent_a_want().await;
        let (envelope, _) = offer("chair", |_| {});
        told(&host, &want_id, &envelope).await.unwrap();
        if members {
            as_members(&host, &[&owner().1, &offer_issuer()]).await;
        }
        hide_here(&host, &want_id).await;
        assert!(send_queued(&host).await.is_empty(), "members={members}");
        assert!(queued(&host).await.is_empty(), "members={members}");
    }
}

#[tokio::test]
async fn a_hidden_want_is_not_sent_to_any_friend() {
    for members in [false, true] {
        let host = host_with_friends().await;
        register_inbox_address(&host, "did:key:zNodeInbox");
        let (envelope, want_id) = want("doors", 3, |_| {});
        host.set_caller_origin(CallerOrigin::Internal);
        publication_ops::publish(
            &host,
            PublishInput { envelope, storefront: None, thumbnail: None },
        )
        .await
        .unwrap();
        work_jobs(&host).await;
        if members {
            as_members(&host, &[&owner().1]).await;
        }
        hide_here(&host, &want_id).await;
        let settings = synorg::load_settings(&host).await.unwrap().unwrap();
        let deadline = clock::now_ms() as u64 + 3_000;
        let mut warnings = Vec::new();
        friend_sends::run(&host, &settings, deadline, &mut warnings).await.unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        assert!(host.tracked_calls().is_empty(), "members={members}");
    }
}

#[tokio::test]
async fn a_hidden_offering_is_not_sent_as_a_friends_match() {
    for members in [false, true] {
        let host = host_with_friends().await;
        register_inbox_address(&host, "did:key:zNodeInbox");
        let (offering_envelope, offering_id) = offer("chair", |_| {});
        host.set_caller_origin(CallerOrigin::Internal);
        publication_ops::publish(
            &host,
            PublishInput { envelope: offering_envelope, storefront: None, thumbnail: None },
        )
        .await
        .unwrap();
        work_jobs(&host).await;
        host.set_caller_origin(CallerOrigin::Verified(FRIEND_B.to_string()));
        let (want_envelope, _) = want("doors", 2, |_| {});
        forward_want(&host, ForwardWantInput { envelope: want_envelope }).await.unwrap();
        work_jobs(&host).await;
        let rows: Vec<FriendSend> = paging::query_all(&host, FRIEND_SENDS, None).await.unwrap();
        assert!(rows.iter().any(|row| matches!(row.item, SendItem::Match { .. })));
        if members {
            as_members(&host, &[&owner().1, &offer_issuer()]).await;
        }
        hide_here(&host, &offering_id).await;
        let settings = synorg::load_settings(&host).await.unwrap().unwrap();
        let deadline = clock::now_ms() as u64 + 3_000;
        let mut warnings = Vec::new();
        friend_sends::run(&host, &settings, deadline, &mut warnings).await.unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        assert!(host.tracked_calls().is_empty(), "members={members}");
        let rows: Vec<FriendSend> = paging::query_all(&host, FRIEND_SENDS, None).await.unwrap();
        assert!(rows.iter().all(|row| !matches!(row.item, SendItem::Match { .. })), "{rows:?}");
    }
}

#[tokio::test]
async fn an_unreadable_hide_answers_an_error_for_a_friends_match() {
    let (host, want_id) = host_that_sent_a_want().await;
    let (envelope, offering_id) = offer("chair", |_| {});
    let hide = HideDecisionRow {
        record_id: "rec_hide".to_string(),
        member_did: "did:key:zMember".to_string(),
        intent_id: offering_id,
        about: String::new(),
        rule: "conduct".to_string(),
        reason: "test".to_string(),
        until_secs: None,
        issued_at_secs: clock::now_secs(),
        envelope: "{}".to_string(),
    };
    store::ensure_coll(&host, DECISIONS, &[]).await.unwrap();
    store::put_json(&host, DECISIONS, &hide.record_id, &hide).await.unwrap();
    let err = told(&host, &want_id, &envelope).await.unwrap_err();
    assert!(err.contains("owner"), "{err}");
    assert!(queued(&host).await.is_empty());
}

#[tokio::test]
async fn a_friend_has_a_limit_of_matches_for_one_want() {
    let (host, want_id) = host_that_sent_a_want().await;
    let (first, _) = offer("chair-0", |_| {});
    told(&host, &want_id, &first).await.unwrap();
    for i in 1..MAX_MATCHES_PER_WANT {
        told(&host, &want_id, &offer(&format!("chair-{i}"), |_| {}).0).await.unwrap();
    }
    let (one_more, _) = offer("chair-last", |_| {});
    assert_eq!(told(&host, &want_id, &one_more).await.unwrap_err(), "too-many-matches");
    told(&host, &want_id, &first).await.unwrap();
    assert_eq!(queued(&host).await.len(), MAX_MATCHES_PER_WANT);
}

fn offer_issuer() -> String {
    substrate::derive_did_key(&Identity::from_bytes(&[8; 32]).public_key())
}

async fn as_members(host: &TestHost, issuers: &[&str]) {
    let mut settings = synorg::load_settings(host).await.unwrap().unwrap();
    let authority = "did:key:zAuthority";
    settings.policy = PublishingPolicy {
        mode: PolicyMode::Members,
        authorities: vec![AuthorityRef {
            address: authority.to_string(),
            issuer_did: authority.to_string(),
            label: String::new(),
        }],
    };
    store::put_json(host, SETTINGS, SETTINGS_KEY, &settings).await.unwrap();
    let now = clock::now_secs();
    store::ensure_coll(host, STATUS_CACHE, &[]).await.unwrap();
    for issuer in issuers {
        let row = CacheRow {
            issuer_did: authority.to_string(),
            member_did: (*issuer).to_string(),
            evidence: Default::default(),
            authority_updated_at_secs: now,
            read_at_secs: now,
            listed_windows_synced: true,
            valid_from_secs: 0,
            valid_until_secs: now + 3_600,
            intent_suspensions: Vec::new(),
        };
        store::put_json(host, STATUS_CACHE, &cache_key(authority, issuer), &row).await.unwrap();
    }
}

async fn hide_here(host: &TestHost, intent_id: &str) {
    let key = Identity::from_bytes(&[9; 32]);
    let owner = substrate::derive_did_key(&key.public_key());
    host.set_signing_id(SigningIdentity {
        signing_did: "did:key:zSigning".to_string(),
        pubkey_hex: "00".to_string(),
        owner_did: Some(owner.clone()),
    });
    let now = clock::now_secs();
    let payload = ModerationDecisionPayload {
        action: ModerationAction::Suspend,
        member_did: "did:key:zMember".to_string(),
        scope: ModerationScope::Intent { intent_id: intent_id.to_string() },
        rule: "conduct".to_string(),
        reason: "test".to_string(),
        until_secs: None,
    };
    let row = HideDecisionRow {
        record_id: "rec_hide".to_string(),
        member_did: "did:key:zMember".to_string(),
        intent_id: intent_id.to_string(),
        about: String::new(),
        rule: "conduct".to_string(),
        reason: "test".to_string(),
        until_secs: None,
        issued_at_secs: now,
        envelope: signed_decision(&key, &owner, &payload, now),
    };
    store::ensure_coll(host, DECISIONS, &[]).await.unwrap();
    store::put_json(host, DECISIONS, &row.record_id, &row).await.unwrap();
    rewrite_intent(host, intent_id, now).await.unwrap();
}
