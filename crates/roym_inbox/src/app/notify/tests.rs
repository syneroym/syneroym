use serde_json::json;
use syneroym_app_host::types::invocation::CallerOrigin;
use syneroym_roym_core::{
    dual_build::handle_wire_invoke,
    envelope::Response,
    intent::IntentKind,
    method::inbox::{
        MAX_NOTIFY_FRAME_BYTES, MuteInput, Notification, NotifyInput, NotifyKey, NotifyRole,
        SetAllowedInput,
    },
    wire_slot,
};

use super::{notify, prune_notifications};
use crate::{
    api::WIRE_REACHABLE,
    app::{
        INBOX_STORE, NOTIFICATIONS, WIRE_SLOTS, allowed, invoke, mutes,
        tests::{actor, current_time, offering_input, owner_host, sign_intent},
    },
};

fn verified(host: &syneroym_roym_core::testing::TestHost, did: &str) {
    host.set_caller_origin(CallerOrigin::Verified(did.to_string()));
}

fn error_message(res: Response) -> String {
    res.error.map(|e| e.message).unwrap_or_default()
}

fn assert_refused<T: std::fmt::Debug>(res: Result<T, Response>, code: &str) {
    let err = res.expect_err(code);
    assert_eq!(error_message(err), code);
}

async fn allow(host: &syneroym_roym_core::testing::TestHost, exchanges: Vec<String>) {
    allowed::set_allowed(host, SetAllowedInput { exchanges }).await.unwrap();
}

#[tokio::test]
async fn an_allowed_caller_is_stored_and_an_unlisted_caller_is_refused() {
    let wanter = actor(1);
    let exchange = actor(10);
    let seller = actor(3);
    let host = owner_host(&wanter);
    allow(&host, vec![exchange.did.clone()]).await;
    let now = current_time();
    let (input, _) = offering_input(now, &wanter, &seller, "int_w1", "kurta-1");
    verified(&host, &exchange.did);
    notify(&host, input).await.unwrap();
    assert_eq!(host.stored_rows(NOTIFICATIONS).len(), 1);

    let (refused_input, _) = offering_input(now, &wanter, &seller, "int_w2", "kurta-2");
    host.set_caller_origin(CallerOrigin::Anonymous);
    assert_refused(notify(&host, refused_input).await, "not-my-exchange");
    assert_eq!(host.stored_rows(NOTIFICATIONS).len(), 1);

    host.set_caller_origin(CallerOrigin::Internal);
    let (internal_input, _) = offering_input(now, &wanter, &seller, "int_w3", "kurta-3");
    notify(&host, internal_input).await.unwrap();
    assert_eq!(host.stored_rows(NOTIFICATIONS).len(), 2);
}

#[tokio::test]
async fn a_wrong_owner_issuer_is_refused_before_any_slot_or_write() {
    let wanter = actor(1);
    let exchange = actor(10);
    let stranger = actor(4);
    let seller = actor(3);
    let host = owner_host(&wanter);
    allow(&host, vec![exchange.did.clone()]).await;
    let now = current_time();
    let (mut input, _) = offering_input(now, &wanter, &seller, "int_w1", "kurta-1");
    input.own_issuer = stranger.did.clone();
    verified(&host, &exchange.did);
    assert_refused(notify(&host, input).await, "not-yours");
    assert!(host.stored_rows(NOTIFICATIONS).is_empty());
    assert!(host.stored_rows(WIRE_SLOTS).is_empty());
}

#[tokio::test]
async fn a_repeat_answers_ok_and_stores_nothing_new() {
    let wanter = actor(1);
    let exchange = actor(10);
    let seller = actor(3);
    let host = owner_host(&wanter);
    allow(&host, vec![exchange.did.clone()]).await;
    let now = current_time();
    let (input, _) = offering_input(now, &wanter, &seller, "int_w1", "kurta-1");
    verified(&host, &exchange.did);
    notify(&host, input.clone()).await.unwrap();
    notify(&host, input).await.unwrap();
    assert_eq!(host.stored_rows(NOTIFICATIONS).len(), 1);
    assert_eq!(host.events().len(), 1);
}

#[tokio::test]
async fn bad_inputs_get_their_order_refusals() {
    let wanter = actor(1);
    let exchange = actor(10);
    let seller = actor(3);
    let host = owner_host(&wanter);
    allow(&host, vec![exchange.did.clone()]).await;
    let now = current_time();
    verified(&host, &exchange.did);

    let (mut not_verified, _) = offering_input(now, &wanter, &seller, "int_a", "kurta-a");
    not_verified.matched = "{}".to_string();
    assert_refused(notify(&host, not_verified).await, "not-verified");

    let (mut bad_key, _) = offering_input(now, &wanter, &seller, "int_b", "kurta-b");
    bad_key.role = NotifyRole::Offerer;
    assert_refused(notify(&host, bad_key).await, "bad-key");

    let (mut too_large, _) = offering_input(now, &wanter, &seller, "int_c", "kurta-c");
    too_large.matched = "x".repeat(MAX_NOTIFY_FRAME_BYTES + 1);
    assert_refused(notify(&host, too_large).await, "too-large");

    let (mut expired, _) = offering_input(now, &wanter, &seller, "int_d", "kurta-d");
    expired.valid_until_secs = now.saturating_sub(1);
    assert_refused(notify(&host, expired).await, "expired");

    let offer = sign_intent(&seller, IntentKind::Offer, "kurta-e", now);
    let mut wrong_key = NotifyKey {
        want_id: "int_e".to_string(),
        offering_id: offer.intent_id.clone(),
        offering_record_id: offer.record_id.clone(),
    };
    wrong_key.offering_record_id = "rec_wrong".to_string();
    let bad = NotifyInput {
        key: wrong_key,
        role: NotifyRole::Wanter,
        own_intent_id: "int_e".to_string(),
        own_issuer: wanter.did.clone(),
        matched: offer.envelope,
        source_exchange: exchange.did.clone(),
        valid_until_secs: now + 86_400,
    };
    assert_refused(notify(&host, bad).await, "bad-key");
}

#[tokio::test]
async fn a_muted_intent_is_refused_until_unmuted() {
    let wanter = actor(1);
    let exchange = actor(10);
    let seller = actor(3);
    let host = owner_host(&wanter);
    allow(&host, vec![exchange.did.clone()]).await;
    let now = current_time();
    verified(&host, &exchange.did);
    mutes::mute(&host, MuteInput { intent_id: "int_w1".to_string() }).await.unwrap();
    let (input, _) = offering_input(now, &wanter, &seller, "int_w1", "kurta-1");
    assert_refused(notify(&host, input.clone()).await, "muted");
    mutes::unmute(&host, MuteInput { intent_id: "int_w1".to_string() }).await.unwrap();
    notify(&host, input).await.unwrap();
    assert_eq!(host.stored_rows(NOTIFICATIONS).len(), 1);
}

#[tokio::test]
async fn the_day_limit_holds_across_a_counter_prune_and_per_caller() {
    let wanter = actor(1);
    let exchange = actor(10);
    let exchange2 = actor(11);
    let seller = actor(3);
    let host = owner_host(&wanter);
    allow(&host, vec![exchange.did.clone(), exchange2.did.clone()]).await;
    let now = current_time();
    verified(&host, &exchange.did);
    for i in 0..20 {
        let (input, _) = offering_input(now, &wanter, &seller, &format!("int_{i}"), "kurta");
        notify(&host, input).await.unwrap();
    }
    let (repeat, _) = offering_input(now, &wanter, &seller, "int_0", "kurta");
    notify(&host, repeat).await.unwrap();
    wire_slot::delete_old_counters(&host, INBOX_STORE, now, 100).await.unwrap();
    let (twenty_first, _) = offering_input(now, &wanter, &seller, "int_21", "kurta");
    assert_refused(notify(&host, twenty_first).await, "rate-limited");

    verified(&host, &exchange2.did);
    let (other_exchange, _) = offering_input(now, &wanter, &seller, "int_other", "kurta");
    notify(&host, other_exchange).await.unwrap();

    let w2 = actor(5);
    let host2 = owner_host(&w2);
    host2.set_caller_origin(CallerOrigin::Internal);
    for i in 0..20 {
        let (input, _) = offering_input(now, &w2, &seller, &format!("int_i{i}"), "kurta");
        notify(&host2, input).await.unwrap();
    }
    let (internal_21, _) = offering_input(now, &w2, &seller, "int_i21", "kurta");
    assert_refused(notify(&host2, internal_21).await, "rate-limited");
}

#[tokio::test]
async fn the_retry_later_code_comes_through_handle_wire_invoke() {
    let wanter = actor(1);
    let exchange = actor(10);
    let seller = actor(3);
    let host = owner_host(&wanter);
    allow(&host, vec![exchange.did.clone()]).await;
    let now = current_time();
    verified(&host, &exchange.did);
    for i in 0..20 {
        let (input, _) = offering_input(now, &wanter, &seller, &format!("int_r{i}"), "kurta");
        notify(&host, input).await.unwrap();
    }
    let (input, _) = offering_input(now, &wanter, &seller, "int_r21", "kurta");
    let request = json!({ "method": "inbox.notify", "params": input }).to_string();
    let err = handle_wire_invoke(&host, &request, WIRE_REACHABLE, crate::app::invoke)
        .await
        .expect_err("rate-limited is a wire refusal");
    let parsed: Response = serde_json::from_str(&err).unwrap();
    let error = parsed.error.unwrap();
    assert_eq!(error.code, i64::from(syneroym_roym_core::dual_build::CALL_RETRY_LATER_RPC_CODE));
    assert_eq!(error.message, "rate-limited");
}

#[tokio::test]
async fn an_inbox_match_event_is_recorded_per_stored_row() {
    let wanter = actor(1);
    let exchange = actor(10);
    let seller = actor(3);
    let host = owner_host(&wanter);
    allow(&host, vec![exchange.did.clone()]).await;
    let now = current_time();
    let (input, _) = offering_input(now, &wanter, &seller, "int_w1", "kurta-1");
    verified(&host, &exchange.did);
    let response = invoke(
        &host,
        syneroym_roym_core::envelope::Request {
            method: "inbox.notify".to_string(),
            params: json!(input),
        },
    )
    .await;
    assert!(response.result.is_some(), "{response:?}");
    let events = host.events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, "inbox.match");
    assert_eq!(events[0].subject, "int_w1");
}

fn stored_notification(id: &str, received_at_secs: u64, valid_until_secs: u64) -> Notification {
    Notification {
        id: id.to_string(),
        key: NotifyKey {
            want_id: "int_w".to_string(),
            offering_id: "int_o".to_string(),
            offering_record_id: "rec_o".to_string(),
        },
        role: NotifyRole::Wanter,
        own_intent_id: "int_w".to_string(),
        own_issuer: "did:key:zOwner".to_string(),
        matched: "{}".to_string(),
        source_exchange: "did:key:zEx".to_string(),
        caller: "internal".to_string(),
        received_at_secs,
        valid_until_secs,
        seen: false,
    }
}

#[tokio::test]
async fn pruning_drops_old_expired_and_excess_rows_oldest_first() {
    let host = owner_host(&actor(1));
    crate::app::ensure_notifications(&host).await.unwrap();
    let now = current_time();
    for i in 0..510u64 {
        let id = format!("id_{i:04}");
        let row = stored_notification(&id, now.saturating_sub(510 - i), now + 86_400);
        syneroym_roym_core::store::put_json(&host, NOTIFICATIONS, &id, &row).await.unwrap();
    }
    prune_notifications(&host, now).await.unwrap();
    let rows = host.stored_rows(NOTIFICATIONS);
    assert_eq!(rows.len(), 500);
    assert!(!rows.iter().any(|(id, _)| id == "id_0000"), "the oldest row was evicted");

    let host2 = owner_host(&actor(1));
    crate::app::ensure_notifications(&host2).await.unwrap();
    let old_id = "old_1";
    syneroym_roym_core::store::put_json(
        &host2,
        NOTIFICATIONS,
        old_id,
        &stored_notification(old_id, now - 31 * 86_400, now + 86_400),
    )
    .await
    .unwrap();
    let expired_id = "exp_1";
    syneroym_roym_core::store::put_json(
        &host2,
        NOTIFICATIONS,
        expired_id,
        &stored_notification(expired_id, now, now - 1),
    )
    .await
    .unwrap();
    prune_notifications(&host2, now).await.unwrap();
    assert!(host2.stored_rows(NOTIFICATIONS).is_empty());
}
