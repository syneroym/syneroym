//! Want bid limits, bid list caps, states, and closing.

use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use serde_json::{Value, json};
use syneroym_identity::{Identity, substrate};
use syneroym_roym_core::{
    deal::DealTerms,
    intent::IntentStatus,
    paging,
    progress::AgreementState,
    record::{Envelope, RECORD_QUOTE},
    transaction::{self, EVENT_WANT_CLOSED, ReceiptHalf},
};

use super::{
    as_listed_fixture::{sign_offering, want_offering},
    fixture,
    want_fixture::{
        BidSpec, card_row, emit_catalog_get_stub, seed_bid_pointer, sign_bid, sign_bid_in_category,
        signed_want, terms_input,
    },
};
use crate::app::{
    AGREEMENTS, AgreementRow, LEDGER, QUOTES, RecordPointerRow, disclosures, get_row, put_bytes,
    put_row,
    quote_ops::checks::CategoryDiffers,
    sync::cards::want::{WantQuoteCard, file_want_quote},
    want_bids::{
        DAY_SECS, MAX_BID_ROWS, MAX_WANT_DECLINE_TRIES, WANT_DECLINE_COUNT_KIND,
        bids::{BidsInput, bids_at},
        close::{CloseWantInput, close_want_at},
        waiting::{
            WantDeclineCountRow, decline_waiting, pending_declines_for, queue_want_decline,
            want_decline_count_id, want_decline_id,
        },
    },
};

fn quote_id(conversation: &str, bidder: &Identity, sequence: u32) -> String {
    let issuer = substrate::derive_did_key(&bidder.public_key());
    transaction::derive_quote_id(conversation, &issuer, sequence).expect("quote id")
}

#[expect(clippy::too_many_arguments, reason = "test builder mirrors BidSpec fields")]
fn spec<'a>(
    bidder: &'a Identity,
    owner_did: &'a str,
    conversation: &'a str,
    quote_id: &'a str,
    sequence: u32,
    want_id: &'a str,
    want_record_id: &'a str,
    home: Option<&'a str>,
    now: u64,
) -> BidSpec<'a> {
    BidSpec {
        bidder,
        owner_did,
        conversation,
        quote_id,
        sequence,
        want_intent_id: want_id,
        want_record_id,
        home_exchange: home,
        expires: now + 3_600,
        now,
    }
}

fn half(record_id: &str, issuer: &str, now: u64) -> ReceiptHalf {
    ReceiptHalf {
        envelope: "{}".to_string(),
        record_id: record_id.to_string(),
        issuer: issuer.to_string(),
        issued_at_secs: now,
    }
}

struct AgreementSpec<'a> {
    state: Option<AgreementState>,
    state_reason: Option<&'a str>,
    counterparty: Option<ReceiptHalf>,
    quote_author: Option<ReceiptHalf>,
}

fn agreement(
    bid: &super::want_fixture::SignedBid,
    owner: &str,
    bidder: &str,
    spec: AgreementSpec<'_>,
    terms: DealTerms,
    now: u64,
) -> AgreementRow {
    AgreementRow {
        quote_record_id: bid.record_id.clone(),
        quote_id: bid.payload.quote_id.clone(),
        conversation: "conv_seed".to_string(),
        counterparty_did: owner.to_string(),
        quote_author_did: bidder.to_string(),
        terms,
        state: spec.state,
        state_reason: spec.state_reason.map(str::to_string),
        cancel_reason: None,
        seq: Some(1),
        commitments: Vec::new(),
        agreed_at_secs: None,
        counterparty: spec.counterparty,
        quote_author: spec.quote_author,
        formed_as: None,
        updated_at_secs: now,
    }
}

#[tokio::test]
async fn a_101st_open_bid_on_one_want_is_refused_with_no_quote() {
    let f = fixture();
    let now = f.host.now();
    let want = signed_want(f.master.as_ref(), now + 3_600, IntentStatus::Active, now);
    emit_catalog_get_stub(
        &f.host,
        want.0.clone(),
        want.2.clone(),
        want.1.clone(),
        "active".to_string(),
        now,
    );
    let seed_bidder = Identity::generate().unwrap();
    let base_qid = quote_id("conv_seed", &seed_bidder, 1);
    let base = sign_bid(&spec(
        &seed_bidder,
        &f.master_did,
        "conv_seed",
        &base_qid,
        1,
        &want.1,
        &want.2,
        None,
        now,
    ));
    for i in 0..100usize {
        let pointer = RecordPointerRow {
            envelope: base.envelope.clone(),
            record_id: format!("rec_seed_{i}"),
            id: format!("quo_seed_{i}"),
            conversation: "conv_seed".to_string(),
            sequence: 1,
            issuer: format!("did:key:zBidder{i}"),
            mine: false,
            updated_at_secs: now,
            version_count: 1,
            issued_at_secs: now,
            request_record_id: None,
            want_intent_id: Some(want.1.clone()),
            counterparty_did: Some(f.master_did.clone()),
            declined_at_secs: None,
            decline_note: None,
            formed_as: None,
            price_check: None,
            checks: None,
        };
        put_row(&f.host, QUOTES, &pointer.id, &pointer).await.unwrap();
    }
    let new_bidder = Identity::generate().unwrap();
    let qid = quote_id("conv_101", &new_bidder, 1);
    let new_spec =
        spec(&new_bidder, &f.master_did, "conv_101", &qid, 1, &want.1, &want.2, None, now);
    let new_bid = sign_bid(&new_spec);
    let card = card_row("msg_101", "conv_101", now);
    let outcome = file_want_quote(
        &f.host,
        WantQuoteCard {
            row: card,
            envelope: &new_bid.envelope,
            v: &new_bid.verdict,
            payload: &new_bid.payload,
            effective_disclosures: &new_bid.disclosures,
            already_held: false,
            now,
            owner: &f.master_did,
        },
    )
    .await
    .unwrap();
    assert!(outcome.refused, "{outcome:?}");
    let refused: crate::app::CardRow =
        get_row(&f.host, crate::app::CARDS, "msg_101").await.unwrap().unwrap();
    assert_eq!(refused.reason.as_deref(), Some("want-bid-limit"));
    assert!(get_row::<RecordPointerRow, _>(&f.host, QUOTES, &qid).await.unwrap().is_none());
    assert_eq!(paging::count(&f.host, QUOTES, None).await.unwrap(), 100);
}

#[tokio::test]
async fn decline_waiting_prunes_counter_rows_older_than_two_days() {
    let f = fixture();
    let now = f.host.now();
    let today = now / DAY_SECS * DAY_SECS;
    let old_day = today - 3 * DAY_SECS;
    let recent_day = today - DAY_SECS;
    for (sender, day) in [("did:key:zOld", old_day), ("did:key:zRecent", recent_day)] {
        let row = WantDeclineCountRow {
            kind: WANT_DECLINE_COUNT_KIND.to_string(),
            sender_did: sender.to_string(),
            day_start_secs: day,
            count: 1,
            created_at_secs: day,
        };
        let id = want_decline_count_id(sender, day);
        put_row(&f.host, LEDGER, &id, &row).await.unwrap();
    }
    decline_waiting(&f.host, now).await;
    assert!(
        get_row::<Value, _>(&f.host, LEDGER, &want_decline_count_id("did:key:zOld", old_day),)
            .await
            .unwrap()
            .is_none()
    );
    assert!(get_row::<Value, _>(
        &f.host,
        LEDGER,
        &want_decline_count_id("did:key:zRecent", recent_day),
    )
    .await
    .unwrap()
    .is_some());
}

#[tokio::test]
async fn bids_sorts_open_rows_before_the_cap_and_sets_truncated() {
    let f = fixture();
    let now = f.host.now();
    let want = signed_want(f.master.as_ref(), now + 3_600, IntentStatus::Active, now);
    emit_catalog_get_stub(
        &f.host,
        want.0.clone(),
        want.2.clone(),
        want.1.clone(),
        "active".to_string(),
        now,
    );
    let bidder = Identity::generate().unwrap();
    let qid = quote_id("conv_seed", &bidder, 1);
    let base =
        sign_bid(&spec(&bidder, &f.master_did, "conv_seed", &qid, 1, &want.1, &want.2, None, now));
    let bidder_did = substrate::derive_did_key(&bidder.public_key());
    put_bytes(&f.host, crate::app::QUOTE_HISTORY, &base.record_id, base.envelope.as_bytes())
        .await
        .unwrap();
    let total = MAX_BID_ROWS + 1;
    for i in 0..total {
        let rid = format!("rec_cap_{i}");
        put_bytes(&f.host, crate::app::QUOTE_HISTORY, &rid, base.envelope.as_bytes())
            .await
            .unwrap();
        disclosures::store(&f.host, &rid, RECORD_QUOTE, &base.disclosures, now).await.unwrap();
        let pointer = RecordPointerRow {
            envelope: base.envelope.clone(),
            record_id: rid,
            id: format!("quo_cap_{i}"),
            conversation: "conv_seed".to_string(),
            sequence: 1,
            issuer: bidder_did.clone(),
            mine: false,
            updated_at_secs: if i == 0 { now - 1_000 } else { now + i as u64 },
            version_count: 1,
            issued_at_secs: now,
            request_record_id: None,
            want_intent_id: Some(want.1.clone()),
            counterparty_did: Some(f.master_did.clone()),
            declined_at_secs: if i == 0 { None } else { Some(now) },
            decline_note: None,
            formed_as: None,
            price_check: None,
            checks: None,
        };
        put_row(&f.host, QUOTES, &pointer.id, &pointer).await.unwrap();
    }
    let out = bids_at(&f.host, BidsInput { intent_id: want.1.clone() }, now).await.unwrap();
    assert!(out.truncated);
    assert_eq!(out.bids.len(), MAX_BID_ROWS);
    assert_eq!(out.bids[0].quote_id, "quo_cap_0");
    assert_eq!(out.bids[0].state, "open");
    assert!(out.bids[1..].iter().all(|bid| bid.state == "declined"));
}

#[tokio::test]
async fn close_want_declines_ten_inline_and_leaves_the_rest_pending() {
    let f = fixture();
    let now = f.host.now();
    let want = signed_want(f.master.as_ref(), now + 3_600, IntentStatus::Active, now);
    let withdrawn = signed_want(f.master.as_ref(), now + 3_600, IntentStatus::Withdrawn, now + 1);
    emit_catalog_get_stub(
        &f.host,
        want.0.clone(),
        want.2.clone(),
        want.1.clone(),
        "active".to_string(),
        now,
    );
    let withdraw_calls = Arc::new(AtomicUsize::new(0));
    let calls = Arc::clone(&withdraw_calls);
    let withdrawn_record = withdrawn.2.clone();
    let withdraw_intent = want.1.clone();
    f.host.on_call("catalog", "intent.withdraw", move |_| {
        calls.fetch_add(1, Ordering::SeqCst);
        Ok(json!({
            "result": {
                "intent_id": withdraw_intent.clone(),
                "record_id": withdrawn_record,
                "version_count": 2
            }
        })
        .to_string())
    });
    let bidder = Identity::generate().unwrap();
    for i in 1..=50u32 {
        let qid = quote_id("conv_close", &bidder, i);
        let s = spec(&bidder, &f.master_did, "conv_close", &qid, i, &want.1, &want.2, None, now);
        let bid = sign_bid(&s);
        seed_bid_pointer(&f.host, &bid, &s, now, None).await;
    }
    let out =
        close_want_at(&f.host, CloseWantInput { intent_id: want.1.clone() }, now).await.unwrap();
    assert!(!out.already_closed);
    assert_eq!(out.withdrawn_record_id, withdrawn.2);
    assert_eq!(out.declined.len(), 10);
    assert_eq!(out.pending_declines, 40);
    assert_eq!(f.host.sent_cards().len(), 10);
    assert!(f.host.events().iter().any(|e| e.kind == EVENT_WANT_CLOSED && e.subject == want.1));
    assert_eq!(withdraw_calls.load(Ordering::SeqCst), 1);

    emit_catalog_get_stub(
        &f.host,
        withdrawn.0.clone(),
        withdrawn.2.clone(),
        withdrawn.1.clone(),
        "withdrawn".to_string(),
        now + 1,
    );
    let again = close_want_at(&f.host, CloseWantInput { intent_id: want.1.clone() }, now + 1)
        .await
        .unwrap();
    assert!(again.already_closed);
    assert!(again.declined.is_empty());
    assert_eq!(again.pending_declines, 40);
    assert_eq!(f.host.sent_cards().len(), 10);
    assert_eq!(withdraw_calls.load(Ordering::SeqCst), 1);

    let more = decline_waiting(&f.host, now + 1).await;
    assert!(more, "rows remain after one bounded run");
    assert_eq!(f.host.sent_cards().len(), 20, "one run sends at most 10");
    assert_eq!(pending_declines_for(&f.host, &want.1).await.unwrap(), 30);
}

#[tokio::test]
async fn decline_waiting_drops_a_refused_quote_and_stops_retrying_a_transport_error() {
    let f = fixture();
    let now = f.host.now();
    assert!(
        queue_want_decline(&f.host, "int_w", "rec_missing", "did:key:zSender", "want-closed", now)
            .await
            .unwrap()
    );
    assert!(!decline_waiting(&f.host, now).await);
    assert!(
        get_row::<Value, _>(&f.host, LEDGER, &want_decline_id("rec_missing"))
            .await
            .unwrap()
            .is_none(),
        "a refusal that cannot change deletes its row on the first run"
    );
    assert!(f.host.sent_cards().is_empty());

    let want = signed_want(f.master.as_ref(), now + 3_600, IntentStatus::Active, now);
    let bidder = Identity::generate().unwrap();
    let qid = quote_id("conv_retry", &bidder, 1);
    let s = spec(&bidder, &f.master_did, "conv_retry", &qid, 1, &want.1, &want.2, None, now);
    let bid = sign_bid(&s);
    seed_bid_pointer(&f.host, &bid, &s, now, None).await;
    queue_want_decline(&f.host, &want.1, &bid.record_id, "did:key:zSender", "want-closed", now)
        .await
        .unwrap();
    f.host.on_call("conversation", "conversation.send", |_| {
        Ok(json!({"error": {"code": -32000, "message": "offline"}}).to_string())
    });
    for attempt in 1..=MAX_WANT_DECLINE_TRIES {
        let more = decline_waiting(&f.host, now + attempt as u64).await;
        let row =
            get_row::<Value, _>(&f.host, LEDGER, &want_decline_id(&bid.record_id)).await.unwrap();
        if attempt < MAX_WANT_DECLINE_TRIES {
            assert!(row.is_some(), "row kept after attempt {attempt}");
            assert!(more);
        } else {
            assert!(row.is_none(), "row deleted after {MAX_WANT_DECLINE_TRIES} attempts");
            assert!(!more);
        }
    }
}

#[tokio::test]
async fn bid_states_accepting_and_not_formed_and_close_leaves_them_alone() {
    let f = fixture();
    let now = f.host.now();
    let want = signed_want(f.master.as_ref(), now + 3_600, IntentStatus::Active, now);
    emit_catalog_get_stub(
        &f.host,
        want.0.clone(),
        want.2.clone(),
        want.1.clone(),
        "active".to_string(),
        now,
    );
    f.host.on_call("catalog", "intent.withdraw", |_| {
        Ok(json!({
            "result": {
                "intent_id": "x",
                "record_id": "rec_withdrawn",
                "version_count": 2
            }
        })
        .to_string())
    });
    let bidder = Identity::generate().unwrap();
    let bidder_did = substrate::derive_did_key(&bidder.public_key());
    let terms = terms_input(None).into_deal_terms(now + 3_600);

    let open_qid = quote_id("conv_state", &bidder, 1);
    let open_spec =
        spec(&bidder, &f.master_did, "conv_state", &open_qid, 1, &want.1, &want.2, None, now);
    let open = sign_bid(&open_spec);
    seed_bid_pointer(&f.host, &open, &open_spec, now, None).await;

    let accepting_qid = quote_id("conv_state", &bidder, 2);
    let accepting_spec =
        spec(&bidder, &f.master_did, "conv_state", &accepting_qid, 2, &want.1, &want.2, None, now);
    let accepting = sign_bid(&accepting_spec);
    seed_bid_pointer(&f.host, &accepting, &accepting_spec, now, None).await;
    let mut accepting_row = agreement(
        &accepting,
        &f.master_did,
        &bidder_did,
        AgreementSpec {
            state: None,
            state_reason: None,
            counterparty: Some(half("rec_cp_accepting", &f.master_did, now)),
            quote_author: None,
        },
        terms.clone(),
        now,
    );
    accepting_row.quote_id = accepting_qid.clone();
    put_row(&f.host, AGREEMENTS, &accepting.record_id, &accepting_row).await.unwrap();

    let nf_qid = quote_id("conv_state", &bidder, 3);
    let nf_spec =
        spec(&bidder, &f.master_did, "conv_state", &nf_qid, 3, &want.1, &want.2, None, now);
    let nf = sign_bid(&nf_spec);
    seed_bid_pointer(&f.host, &nf, &nf_spec, now, None).await;
    let mut nf_row = agreement(
        &nf,
        &f.master_did,
        &bidder_did,
        AgreementSpec {
            state: Some(AgreementState::NotFormed),
            state_reason: Some("quote-superseded"),
            counterparty: Some(half("rec_cp_nf", &f.master_did, now)),
            quote_author: None,
        },
        terms,
        now,
    );
    nf_row.quote_id = nf_qid.clone();
    put_row(&f.host, AGREEMENTS, &nf.record_id, &nf_row).await.unwrap();

    let listed = bids_at(&f.host, BidsInput { intent_id: want.1.clone() }, now).await.unwrap();
    let state = |qid: &str| {
        listed
            .bids
            .iter()
            .find(|bid| bid.quote_id == qid)
            .map(|bid| bid.state.clone())
            .expect("bid listed")
    };
    assert_eq!(state(&open_qid), "open");
    assert_eq!(state(&accepting_qid), "accepting");
    assert_eq!(state(&nf_qid), "not-formed");

    let closed =
        close_want_at(&f.host, CloseWantInput { intent_id: want.1.clone() }, now).await.unwrap();
    assert_eq!(closed.declined, vec![open_qid.clone()]);
    assert_eq!(closed.pending_declines, 0);
    assert!(
        get_row::<Value, _>(&f.host, LEDGER, &want_decline_id(&accepting.record_id),)
            .await
            .unwrap()
            .is_none()
    );
    let accepting_ptr: RecordPointerRow =
        get_row(&f.host, QUOTES, &accepting_qid).await.unwrap().unwrap();
    assert!(accepting_ptr.declined_at_secs.is_none());
}

#[tokio::test]
async fn decline_waiting_drops_a_row_whose_quote_was_already_accepted() {
    let f = fixture();
    let now = f.host.now();
    let want = signed_want(f.master.as_ref(), now + 3_600, IntentStatus::Active, now);
    let bidder = Identity::generate().unwrap();
    let bidder_did = substrate::derive_did_key(&bidder.public_key());
    let qid = quote_id("conv_acc", &bidder, 1);
    let s = spec(&bidder, &f.master_did, "conv_acc", &qid, 1, &want.1, &want.2, None, now);
    let bid = sign_bid(&s);
    seed_bid_pointer(&f.host, &bid, &s, now, None).await;
    let terms = terms_input(None).into_deal_terms(now + 3_600);
    let row = agreement(
        &bid,
        &f.master_did,
        &bidder_did,
        AgreementSpec {
            state: Some(AgreementState::Agreed),
            state_reason: None,
            counterparty: Some(half("rec_cp_acc", &f.master_did, now)),
            quote_author: Some(half("rec_author_acc", &bidder_did, now)),
        },
        terms,
        now,
    );
    put_row(&f.host, AGREEMENTS, &bid.record_id, &row).await.unwrap();
    assert!(
        queue_want_decline(&f.host, &want.1, &bid.record_id, &bidder_did, "want-closed", now,)
            .await
            .unwrap()
    );
    decline_waiting(&f.host, now).await;
    assert!(
        get_row::<Value, _>(&f.host, LEDGER, &want_decline_id(&bid.record_id))
            .await
            .unwrap()
            .is_none()
    );
    assert!(f.host.sent_cards().is_empty());
    let pointer: RecordPointerRow = get_row(&f.host, QUOTES, &qid).await.unwrap().unwrap();
    assert!(pointer.declined_at_secs.is_none());
}

#[tokio::test]
async fn a_bid_in_another_category_than_the_want_it_answers_gets_a_notice() {
    let f = fixture();
    let now = f.host.now();
    let mut payload = want_offering(now);
    payload.categories = vec!["gardening".to_string()];
    let (envelope, payload) = sign_offering(f.master.as_ref(), payload, now);
    let want_id = payload.intent_id;
    let record_id = Envelope::from_json(&envelope).unwrap().record_id().unwrap();
    emit_catalog_get_stub(
        &f.host,
        envelope,
        record_id.clone(),
        want_id.clone(),
        "active".to_string(),
        now,
    );
    let bids = [
        ("conv_same", record_id.as_str(), "agriculture"),
        ("conv_other", record_id.as_str(), "home-repair"),
        ("conv_earlier", "rec_earlier_version", "home-repair"),
    ];
    for (conversation, answers, category) in bids {
        let bidder = Identity::generate().unwrap();
        let qid = quote_id(conversation, &bidder, 1);
        let spec =
            spec(&bidder, &f.master_did, conversation, &qid, 1, &want_id, answers, None, now);
        let bid = sign_bid_in_category(&spec, Some(category));
        seed_bid_pointer(&f.host, &bid, &spec, now, None).await;
    }

    let listed = bids_at(&f.host, BidsInput { intent_id: want_id }, now).await.unwrap();

    let differs = |conversation: &str| {
        let bid = listed.bids.iter().find(|bid| bid.conversation == conversation).expect("bid");
        bid.notices.iter().any(|notice| notice == "category-differs")
    };
    assert!(!differs("conv_same"));
    assert!(differs("conv_other"));
    assert!(!differs("conv_earlier"));
}

#[tokio::test]
async fn the_card_of_a_bid_in_another_category_carries_the_warning() {
    let f = fixture();
    let now = f.host.now();
    let mut payload = want_offering(now);
    payload.categories = vec!["gardening".to_string()];
    let (envelope, payload) = sign_offering(f.master.as_ref(), payload, now);
    let want_id = payload.intent_id;
    let record_id = Envelope::from_json(&envelope).unwrap().record_id().unwrap();
    emit_catalog_get_stub(
        &f.host,
        envelope,
        record_id.clone(),
        want_id.clone(),
        "active".to_string(),
        now,
    );
    let bids = [
        ("conv_same", record_id.as_str(), "agriculture"),
        ("conv_other", record_id.as_str(), "home-repair"),
        ("conv_earlier", "rec_earlier_version", "home-repair"),
    ];
    let mut shown = Vec::new();
    for (conversation, answers, category) in bids {
        let bidder = Identity::generate().unwrap();
        let qid = quote_id(conversation, &bidder, 1);
        let spec =
            spec(&bidder, &f.master_did, conversation, &qid, 1, &want_id, answers, None, now);
        let bid = sign_bid_in_category(&spec, Some(category));
        let card = WantQuoteCard {
            row: card_row(conversation, conversation, now),
            envelope: &bid.envelope,
            v: &bid.verdict,
            payload: &bid.payload,
            effective_disclosures: &bid.disclosures,
            already_held: false,
            now,
            owner: &f.master_did,
        };
        file_want_quote(&f.host, card).await.unwrap();
        let pointer: RecordPointerRow = get_row(&f.host, QUOTES, &qid).await.unwrap().unwrap();
        shown.push(pointer.checks.and_then(|checks| checks.category));
    }

    let warning = CategoryDiffers { expected: Some("agriculture".to_string()) };
    assert_eq!(shown, vec![None, Some(warning), None]);
}
