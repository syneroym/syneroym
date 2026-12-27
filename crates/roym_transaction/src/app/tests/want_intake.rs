//! Bid card checks: intake, deferral, limits and automatic decline codes.

use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use serde_json::{Value, json};
use syneroym_identity::{Identity, substrate};
use syneroym_roym_core::{
    card, intent::IntentStatus, paging, progress::MAX_DEFER_SECS, testing::TestHost, transaction,
};

use super::{
    fixture,
    want_fixture::{
        BidSpec, card_row, emit_catalog_get_stub, sign_bid, signed_want, stub_catalog_missing,
        stub_catalog_transport_error,
    },
};
use crate::app::{
    CARDS, CardRow, LEDGER, QUOTES, RecordPointerRow, get_row,
    sync::cards::want::{BidCheck, WantQuoteCard, check_bid, file_want_quote},
    want_bids::{
        bids::{BidsInput, bids_at},
        waiting::{decline_waiting, want_decline_id},
    },
};

fn quote_id(conversation: &str, bidder: &Identity, sequence: u32) -> String {
    let issuer = substrate::derive_did_key(&bidder.public_key());
    transaction::derive_quote_id(conversation, &issuer, sequence).expect("quote id")
}

fn bid_spec<'a>(
    bidder: &'a Identity,
    owner_did: &'a str,
    conversation: &'a str,
    quote_id: &'a str,
    want_id: &'a str,
    want_record_id: &'a str,
    now: u64,
) -> BidSpec<'a> {
    BidSpec {
        bidder,
        owner_did,
        conversation,
        quote_id,
        sequence: 1,
        want_intent_id: want_id,
        want_record_id,
        home_exchange: Some("did:key:zExchangeFound"),
        expires: now + 3_600,
        now,
    }
}

struct ActiveWant {
    envelope: String,
    intent_id: String,
    record_id: String,
}

fn active_want(peer: &Identity, now: u64) -> ActiveWant {
    let (envelope, intent_id, record_id) =
        signed_want(peer, now + 3_600, IntentStatus::Active, now);
    ActiveWant { envelope, intent_id, record_id }
}

fn emit_want(host: &TestHost, want: &ActiveWant, status: &str, now: u64) {
    emit_catalog_get_stub(
        host,
        want.envelope.clone(),
        want.record_id.clone(),
        want.intent_id.clone(),
        status.to_string(),
        now,
    );
}

async fn file_bid(
    host: &TestHost,
    owner: &str,
    bid: &super::want_fixture::SignedBid,
    msg: &str,
    conversation: &str,
    now: u64,
) -> crate::app::sync::FileCardResult {
    let row = card_row(msg, conversation, now);
    let card = WantQuoteCard {
        row,
        envelope: &bid.envelope,
        v: &bid.verdict,
        payload: &bid.payload,
        effective_disclosures: &bid.disclosures,
        already_held: false,
        now,
        owner,
    };
    file_want_quote(host, card).await.expect("file want quote")
}

#[tokio::test]
async fn an_active_want_takes_a_bid_and_an_older_version_takes_it_with_a_notice() {
    let f = fixture();
    let now = f.host.now();
    let bidder = Identity::generate().unwrap();
    let want = active_want(f.master.as_ref(), now);
    emit_want(&f.host, &want, "active", now);
    let qid = quote_id("conv_want", &bidder, 1);
    let spec =
        bid_spec(&bidder, &f.master_did, "conv_want", &qid, &want.intent_id, &want.record_id, now);
    let bid = sign_bid(&spec);
    let result = check_bid(
        &f.host,
        &bid.payload,
        &f.master_did,
        &substrate::derive_did_key(&bidder.public_key()),
        now,
    )
    .await
    .unwrap();
    assert_eq!(result, BidCheck::Take(None));

    let filed = file_bid(&f.host, &f.master_did, &bid, "msg_1", "conv_want", now).await;
    assert!(filed.filed && !filed.refused, "{filed:?}");
    assert!(get_row::<RecordPointerRow, _>(&f.host, QUOTES, &qid).await.unwrap().is_some());

    // A newer want record is accepted with the notice, and the bid list
    // reports the same notice.
    let newer = "rec_newer_want".to_string();
    f.host.on_call("catalog", "intent.get", {
        let envelope = want.envelope.clone();
        let intent_id = want.intent_id.clone();
        let newer = newer.clone();
        move |_| {
            Ok(super::want_fixture::intent_get_result(
                &envelope, &newer, &intent_id, "want", "active", now,
            ))
        }
    });
    let old_qid = quote_id("conv_old", &bidder, 1);
    let mut spec2 = bid_spec(
        &bidder,
        &f.master_did,
        "conv_old",
        &old_qid,
        &want.intent_id,
        &want.record_id,
        now,
    );
    spec2.home_exchange = None;
    let old_bid = sign_bid(&spec2);
    let check = check_bid(
        &f.host,
        &old_bid.payload,
        &f.master_did,
        &substrate::derive_did_key(&bidder.public_key()),
        now,
    )
    .await
    .unwrap();
    assert_eq!(check, BidCheck::Take(None));

    f.host.on_call("exchange", "exchange.published-to", |_| {
        Ok(json!({"result": {"rows": []}}).to_string())
    });
    let output =
        bids_at(&f.host, BidsInput { intent_id: want.intent_id.clone() }, now).await.unwrap();
    assert_eq!(output.latest_record_id, newer);
    assert!(output.bids[0].notices.contains(&"answers-earlier-version".to_string()));
    assert!(output.bids[0].notices.contains(&"home-exchange-not-published".to_string()));
}

#[tokio::test]
async fn a_closed_want_does_not_flag_its_bids_with_stale_notices() {
    let f = fixture();
    let now = f.host.now();
    let bidder = Identity::generate().unwrap();
    let active = active_want(f.master.as_ref(), now);
    emit_want(&f.host, &active, "active", now);
    let qid = quote_id("conv_closed", &bidder, 1);
    let spec = bid_spec(
        &bidder,
        &f.master_did,
        "conv_closed",
        &qid,
        &active.intent_id,
        &active.record_id,
        now,
    );
    let bid = sign_bid(&spec);
    let filed = file_bid(&f.host, &f.master_did, &bid, "msg_closed", "conv_closed", now).await;
    assert!(filed.filed && !filed.refused, "{filed:?}");

    let (withdrawn_env, _, withdrawn_record) =
        signed_want(f.master.as_ref(), now + 3_600, IntentStatus::Withdrawn, now + 1);
    emit_catalog_get_stub(
        &f.host,
        withdrawn_env,
        withdrawn_record.clone(),
        active.intent_id.clone(),
        "withdrawn".to_string(),
        now + 1,
    );
    f.host.on_call("exchange", "exchange.published-to", |_| {
        Ok(json!({
            "result": { "rows": [{ "address": "did:key:zExchangeFound", "withdrawn": true }] }
        })
        .to_string())
    });
    let output =
        bids_at(&f.host, BidsInput { intent_id: active.intent_id.clone() }, now + 1).await.unwrap();
    assert_eq!(output.latest_record_id, withdrawn_record);
    let notices = &output.bids[0].notices;
    assert!(!notices.contains(&"home-exchange-not-published".to_string()), "{notices:?}");
    assert!(!notices.contains(&"answers-earlier-version".to_string()), "{notices:?}");
}

#[tokio::test]
async fn unknown_withdrawn_and_past_close_wants_are_declined_with_their_codes() {
    let f = fixture();
    let now = f.host.now();
    let peer = Identity::generate().unwrap();
    let bidder = Identity::generate().unwrap();
    let bidder_did = substrate::derive_did_key(&bidder.public_key());
    let want = active_want(&peer, now);
    let qid = quote_id("conv_want", &bidder, 1);
    let spec =
        bid_spec(&bidder, &f.master_did, "conv_want", &qid, &want.intent_id, &want.record_id, now);
    let bid = sign_bid(&spec);

    stub_catalog_missing(&f.host);
    let check = check_bid(&f.host, &bid.payload, &f.master_did, &bidder_did, now).await.unwrap();
    assert_eq!(check, BidCheck::Decline("want-unknown"));

    emit_want(&f.host, &want, "withdrawn", now);
    let check = check_bid(&f.host, &bid.payload, &f.master_did, &bidder_did, now).await.unwrap();
    assert_eq!(check, BidCheck::Decline("want-closed"));

    emit_want(&f.host, &want, "active", now + 3_601);
    let check =
        check_bid(&f.host, &bid.payload, &f.master_did, &bidder_did, now + 3_601).await.unwrap();
    assert_eq!(check, BidCheck::Decline("want-closed"));

    // A card for another person is refused.
    let wrong_spec = BidSpec { owner_did: "did:key:zOtherPerson", ..spec };
    let wrong = sign_bid(&wrong_spec);
    let check = check_bid(&f.host, &wrong.payload, &f.master_did, &bidder_did, now).await.unwrap();
    assert_eq!(check, BidCheck::Refuse("bid for another person".to_string()));
}

#[tokio::test]
async fn catalog_errors_defer_or_refuse_and_a_deferred_card_expires() {
    let f = fixture();
    let now = f.host.now();
    let peer = Identity::generate().unwrap();
    let bidder = Identity::generate().unwrap();
    let want = active_want(&peer, now);
    let qid = quote_id("conv_want", &bidder, 1);
    let spec =
        bid_spec(&bidder, &f.master_did, "conv_want", &qid, &want.intent_id, &want.record_id, now);
    let bid = sign_bid(&spec);

    stub_catalog_transport_error(&f.host);
    let check = check_bid(
        &f.host,
        &bid.payload,
        &f.master_did,
        &substrate::derive_did_key(&bidder.public_key()),
        now,
    )
    .await
    .unwrap();
    assert_eq!(check, BidCheck::Defer("catalog unavailable"));

    let deferred = file_bid(&f.host, &f.master_did, &bid, "msg_defer", "conv_want", now).await;
    assert!(deferred.deferred && !deferred.filed, "{deferred:?}");
    assert!(get_row::<CardRow, _>(&f.host, CARDS, "msg_defer").await.unwrap().is_none());
    assert!(get_row::<RecordPointerRow, _>(&f.host, QUOTES, &qid).await.unwrap().is_none());

    let late = now + MAX_DEFER_SECS;
    let refused = file_bid(&f.host, &f.master_did, &bid, "msg_late", "conv_want", late).await;
    assert!(refused.refused && refused.filed, "{refused:?}");
    let card_row: CardRow = get_row(&f.host, CARDS, "msg_late").await.unwrap().unwrap();
    assert_eq!(card_row.reason.as_deref(), Some("catalog unavailable"));

    f.host.on_call("catalog", "intent.get", |_| {
        Ok(json!({"error": {"code": -32602, "message": "catalog said no"}}).to_string())
    });
    let check = check_bid(
        &f.host,
        &bid.payload,
        &f.master_did,
        &substrate::derive_did_key(&bidder.public_key()),
        now,
    )
    .await
    .unwrap();
    assert_eq!(check, BidCheck::Refuse("catalog said no".to_string()));
}

#[tokio::test]
async fn a_declined_bid_is_held_and_its_decline_card_carries_the_code() {
    let f = fixture();
    let now = f.host.now();
    let peer = Identity::generate().unwrap();
    let bidder = Identity::generate().unwrap();
    let want = active_want(&peer, now);
    let qid = quote_id("conv_declined", &bidder, 1);
    let spec = bid_spec(
        &bidder,
        &f.master_did,
        "conv_declined",
        &qid,
        &want.intent_id,
        &want.record_id,
        now,
    );
    let bid = sign_bid(&spec);
    stub_catalog_missing(&f.host);
    let filed = file_bid(&f.host, &f.master_did, &bid, "msg_unknown", "conv_declined", now).await;
    assert!(filed.filed && !filed.refused, "{filed:?}");
    let bid_record_id = bid.record_id.clone();
    assert!(get_row::<RecordPointerRow, _>(&f.host, QUOTES, &qid).await.unwrap().is_some());
    assert!(
        get_row::<Value, _>(&f.host, LEDGER, &want_decline_id(&bid_record_id),)
            .await
            .unwrap()
            .is_some()
    );

    decline_waiting(&f.host, now).await;
    assert!(
        get_row::<Value, _>(&f.host, LEDGER, &want_decline_id(&bid_record_id))
            .await
            .unwrap()
            .is_none()
    );
    let sent = f.host.sent_cards();
    assert_eq!(sent.len(), 1);
    let card = card::parse_card(&sent[0]).expect("decline card");
    let verdict = transaction::verify_deal_decline(&card.envelope, now);
    assert!(verdict.verified, "{:?}", verdict.reason);
    assert_eq!(verdict.payload.unwrap().code.as_deref(), Some("want-unknown"));
}

#[tokio::test]
async fn a_failed_decline_send_keeps_its_row_and_the_next_run_sends_it_once() {
    let f = fixture();
    let now = f.host.now();
    let peer = Identity::generate().unwrap();
    let bidder = Identity::generate().unwrap();
    let want = active_want(&peer, now);
    let qid = quote_id("conv_failed", &bidder, 1);
    let spec = bid_spec(
        &bidder,
        &f.master_did,
        "conv_failed",
        &qid,
        &want.intent_id,
        &want.record_id,
        now,
    );
    let bid = sign_bid(&spec);
    stub_catalog_missing(&f.host);
    file_bid(&f.host, &f.master_did, &bid, "msg_failed", "conv_failed", now).await;
    let bid_record_id = bid.record_id.clone();

    let calls = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&calls);
    f.host.on_call("conversation", "conversation.send", move |_| {
        let n = counter.fetch_add(1, Ordering::SeqCst);
        if n == 0 {
            Ok(json!({"error": {"code": -32000, "message": "offline"}}).to_string())
        } else {
            Ok(json!({
                "result": {
                    "message_id": format!("msg_{n}"),
                    "state": "delivered",
                    "sender_timestamp_ms": 0
                }
            })
            .to_string())
        }
    });
    decline_waiting(&f.host, now).await;
    assert!(
        get_row::<Value, _>(&f.host, LEDGER, &want_decline_id(&bid_record_id))
            .await
            .unwrap()
            .is_some()
    );
    decline_waiting(&f.host, now).await;
    assert!(
        get_row::<Value, _>(&f.host, LEDGER, &want_decline_id(&bid_record_id))
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    let pointer: RecordPointerRow = get_row(&f.host, QUOTES, &qid).await.unwrap().unwrap();
    assert_eq!(pointer.declined_at_secs, Some(now));
}

#[tokio::test]
async fn ten_bids_from_one_bidder_leave_three_open_rows() {
    let f = fixture();
    let now = f.host.now();
    let bidder = Identity::generate().unwrap();
    let want = active_want(f.master.as_ref(), now);
    emit_want(&f.host, &want, "active", now);
    let mut stored = 0;
    for seq in 1..=10u32 {
        let qid = quote_id("conv_bidder", &bidder, seq);
        let spec = BidSpec {
            bidder: &bidder,
            owner_did: &f.master_did,
            conversation: "conv_bidder",
            quote_id: &qid,
            sequence: seq,
            want_intent_id: &want.intent_id,
            want_record_id: &want.record_id,
            home_exchange: None,
            expires: now + 3_600,
            now,
        };
        let bid = sign_bid(&spec);
        let msg = format!("msg_bid_{seq}");
        let filed = file_bid(&f.host, &f.master_did, &bid, &msg, "conv_bidder", now).await;
        if !filed.refused {
            stored += 1;
        }
    }
    assert_eq!(stored, 3);
    let rows = paging::count(&f.host, QUOTES, None).await.expect("count quotes");
    assert_eq!(rows, 3);
}

#[tokio::test]
async fn a_withdrawn_want_accepts_at_most_five_auto_declines_per_sender_a_day() {
    let f = fixture();
    let now = f.host.now();
    let bidder = Identity::generate().unwrap();
    let want = active_want(f.master.as_ref(), now);
    emit_want(&f.host, &want, "withdrawn", now);
    let mut stored = 0;
    let mut ids = Vec::new();
    for seq in 1..=50u32 {
        let qid = quote_id("conv_cap", &bidder, seq);
        let spec = BidSpec {
            bidder: &bidder,
            owner_did: &f.master_did,
            conversation: "conv_cap",
            quote_id: &qid,
            sequence: seq,
            want_intent_id: &want.intent_id,
            want_record_id: &want.record_id,
            home_exchange: None,
            expires: now + 3_600,
            now,
        };
        let bid = sign_bid(&spec);
        let msg = format!("msg_cap_{seq}");
        let filed = file_bid(&f.host, &f.master_did, &bid, &msg, "conv_cap", now).await;
        if !filed.refused {
            stored += 1;
            ids.push(bid.record_id.clone());
        }
    }
    assert_eq!(stored, 5);
    decline_waiting(&f.host, now).await;
    let sent = f.host.sent_cards();
    assert_eq!(sent.len(), 5);
    for body in sent {
        let card = card::parse_card(&body).expect("decline card");
        let verdict = transaction::verify_deal_decline(&card.envelope, now);
        assert_eq!(verdict.payload.unwrap().code.as_deref(), Some("want-closed"));
    }
    for id in ids {
        assert!(
            get_row::<Value, _>(&f.host, LEDGER, &want_decline_id(&id)).await.unwrap().is_none()
        );
    }
}

#[tokio::test]
async fn close_want_refuses_an_offering_or_unknown_intent() {
    let f = fixture();
    let now = f.host.now();
    let want = active_want(f.master.as_ref(), now);
    crate::app::tests::want_fixture::stub_catalog_missing(&f.host);
    let err = crate::app::want_bids::close::close_want_at(
        &f.host,
        crate::app::want_bids::close::CloseWantInput { intent_id: want.intent_id.clone() },
        now,
    )
    .await
    .unwrap_err();
    assert_eq!(err.error.unwrap().data.unwrap()["code"], "want-unknown");
}
