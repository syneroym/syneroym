use serde_json::json;
use syneroym_app_host::types::{
    invocation::{CallerOrigin, DeliveryInfo},
    queued::{CallStatus, QueuedState, ReceiverMailbox},
};
use syneroym_roym_core::{
    clock,
    deal::LocalText,
    eep::{
        EepPayload,
        log::EepLogEvent,
        requests::{DeclineCode, EepDeclinePayload, EepDemandPayload, REDEMPTION_NOTICE_SECS},
    },
    envelope::{Request, Response},
    intent::{IntentKind, IntentStatus},
    lang::LangTag,
    record::Envelope,
    testing::TestHost,
};

use super::row_in;
use crate::app::{
    self,
    demand::tests::sign_intent,
    drive::{
        self,
        cleanup::{ANSWERED_KEEP_SECS, GcRow, MAX_CLEANED, SENT_KEEP_SECS},
    },
    eeplog, issue, records,
    store::{
        AckRow, DeclRecRow, DeclineRow, EEP_LOG, EEPS, HELD, HoldingSendRow, HoldingsReqRow,
        IssuerDemandRow, OUTBOX, OutRow, PollOutboxRow, ReqSendRow, SendState, SentRow,
        SplitReqRow, claim_key, confirmed_key, decline_key, decline_rec_key, demand_key, fork_key,
        free_key, gc_key, held_key, holding_send_key, holdings_req_key, issuer_demand_key, out_key,
        pending_decline_key, poll_outbox_key, req_key, req_send_key, sent_key, version_key,
    },
    tests::{Person, issue_input, issue_to, person, stored_ids},
};

fn send_state(key: &str, state: &str, final_read: bool) -> SendState {
    SendState {
        idempotency_key: key.to_string(),
        state: state.to_string(),
        receiver_mailbox: None,
        last_read_at_secs: 0,
        proofs: vec![],
        final_read,
        final_at_secs: None,
    }
}

fn out_row(collection: &str, key: &str, retry_until_secs: u64) -> OutRow {
    let method = if collection == HELD { "obligation.acknowledge" } else { "obligation.deliver" };
    OutRow {
        target: format!("did:key:zTarget_{key}"),
        method: method.to_string(),
        request: "{}".to_string(),
        retry_until_secs,
        deposit_first: true,
    }
}

fn seed_held_ack_pair(host: &TestHost, key: &str, sent_at: u64, final_read: bool) {
    let ack_id = format!("ack:rec_{key}");
    let ack = AckRow {
        ack_envelope: "{}".to_string(),
        send: send_state(key, if final_read { "delivered" } else { "sent" }, final_read),
    };
    host.set_storage_row(HELD, &ack_id, &ack);
    host.set_storage_row(HELD, &out_key(key), &out_row(HELD, key, sent_at + 86_400));
    host.set_storage_row(HELD, &sent_key(key), &SentRow { sent_at_secs: sent_at });
}

fn delivered_status() -> CallStatus {
    CallStatus {
        state: QueuedState::Delivered,
        receiver_mailbox: ReceiverMailbox::Mailbox("did:key:zMbox".to_string()),
        deposit_proofs: vec!["p1".to_string()],
    }
}

fn seed_issuer_poll_pair(
    host: &TestHost,
    decl_id: &str,
    key: &str,
    sent_at: u64,
    final_read: bool,
) {
    let decl = DeclineRow {
        kind: "decline".to_string(),
        envelope: "{}".to_string(),
        coded: true,
        answer_by_secs: sent_at + 3_600,
        send: send_state(key, if final_read { "delivered" } else { "sent" }, final_read),
    };
    host.set_storage_row(EEPS, decl_id, &decl);
    host.set_storage_row(EEPS, &out_key(key), &out_row(EEPS, key, sent_at + 86_400));
    host.set_storage_row(EEPS, &sent_key(key), &SentRow { sent_at_secs: sent_at });
    host.set_storage_row(
        OUTBOX,
        &poll_outbox_key(key),
        &PollOutboxRow { answer_row_id: decl_id.to_string() },
    );
}

#[tokio::test]
async fn holder_pairs_go_a_day_after_their_send_is_final() {
    let p = person();
    let host = &p.host;
    let t0 = clock::now_secs();

    seed_held_ack_pair(host, "open_k", t0, false);
    seed_held_ack_pair(host, "done_k", t0, true);
    seed_held_ack_pair(host, "fault_k", t0, true);
    host.set_storage_row(HELD, &sent_key("a_lone_k"), &SentRow { sent_at_secs: t0 });

    // Before one day, nothing goes.
    let out = drive::drive_at(host, t0 + SENT_KEEP_SECS - 1).await.unwrap();
    assert_eq!(out.cleaned, 0);

    // After one day, fault the second delete on `fault_k` (`sent:`).
    host.fail_write(HELD, sent_key("fault_k"));
    let out = drive::drive_at(host, t0 + SENT_KEEP_SECS).await.unwrap();
    assert!(!out.again);

    let ids = stored_ids(host, HELD);
    assert!(ids.contains(&out_key("open_k")));
    assert!(ids.contains(&sent_key("open_k")));
    assert!(!ids.contains(&out_key("done_k")));
    assert!(!ids.contains(&sent_key("done_k")));
    assert!(!ids.contains(&sent_key("a_lone_k")));
    // First delete (`out:fault_k`) succeeded; `sent:fault_k` remained intact for
    // the retry.
    assert!(!ids.contains(&out_key("fault_k")));
    assert!(ids.contains(&sent_key("fault_k")));

    // Second run deletes the lone `sent:fault_k`.
    let out2 = drive::drive_at(host, t0 + SENT_KEEP_SECS).await.unwrap();
    assert_eq!(out2.cleaned, 1);
    assert!(!out2.again);
    assert!(!stored_ids(host, HELD).contains(&sent_key("fault_k")));
}

#[tokio::test]
async fn issuer_pairs_go_through_gc_entries() {
    let p = person();
    let host = &p.host;
    let t0 = clock::now_secs();

    // Real path: two polls to `final_read` write `gc:` and drop `poll:`.
    seed_issuer_poll_pair(host, "decline:d1", "k1", t0, false);
    host.set_queued_status("k1", Some(delivered_status()));
    drive::drive_at(host, t0).await.unwrap();
    assert!(stored_ids(host, OUTBOX).contains(&poll_outbox_key("k1")));
    assert!(!stored_ids(host, OUTBOX).contains(&gc_key("k1")));

    drive::drive_at(host, t0).await.unwrap();
    assert!(!stored_ids(host, OUTBOX).contains(&poll_outbox_key("k1")));
    let gc: GcRow = row_in(host, OUTBOX, &gc_key("k1"));
    assert_eq!(gc, GcRow { collection: EEPS.to_string(), sent_at_secs: t0 });

    // Crash leftover (`final_read` already true), missing row, non-send row, and
    // missing `sent:`.
    seed_issuer_poll_pair(host, "decline:d2", "k2", t0, true);
    host.set_storage_row(
        OUTBOX,
        &poll_outbox_key("k_miss"),
        &PollOutboxRow { answer_row_id: "decline:nope".to_string() },
    );
    host.set_storage_row(EEPS, &sent_key("k_miss"), &SentRow { sent_at_secs: t0 });
    host.set_storage_row(EEPS, "req:r1", &json!({ "not_a_send": true }));
    host.set_storage_row(
        OUTBOX,
        &poll_outbox_key("k_nonsend"),
        &PollOutboxRow { answer_row_id: "req:r1".to_string() },
    );
    host.set_storage_row(EEPS, &sent_key("k_nonsend"), &SentRow { sent_at_secs: t0 });
    host.set_storage_row(
        OUTBOX,
        &poll_outbox_key("k_nosent"),
        &PollOutboxRow { answer_row_id: "decline:nope".to_string() },
    );

    drive::drive_at(host, t0).await.unwrap();
    let outbox_ids = stored_ids(host, OUTBOX);
    assert!(outbox_ids.contains(&gc_key("k2")));
    assert!(outbox_ids.contains(&gc_key("k_miss")));
    assert!(outbox_ids.contains(&gc_key("k_nonsend")));
    assert!(!outbox_ids.contains(&gc_key("k_nosent")));
    assert!(!outbox_ids.contains(&poll_outbox_key("k_nosent")));

    // After 1 day, fault deleting `gc:k1` to prove `out:` and `sent:` go first and
    // `gc:` last.
    host.fail_write(OUTBOX, gc_key("k1"));
    let out = drive::drive_at(host, t0 + SENT_KEEP_SECS).await.unwrap();
    assert!(!out.again);
    assert!(!stored_ids(host, EEPS).contains(&out_key("k1")));
    assert!(!stored_ids(host, EEPS).contains(&sent_key("k1")));
    assert!(stored_ids(host, OUTBOX).contains(&gc_key("k1")));

    drive::drive_at(host, t0 + SENT_KEEP_SECS).await.unwrap();
    assert!(stored_ids(host, OUTBOX).is_empty());
    assert!(!stored_ids(host, EEPS).contains(&out_key("k2")));
    assert!(!stored_ids(host, EEPS).contains(&sent_key("k2")));
}

async fn sign_demand_env(
    holder: &Person,
    issuer_did: &str,
    card: &str,
    intent_env: &str,
    answer_by: u64,
) -> String {
    let ver_env = Envelope::from_json(card).unwrap();
    let eep_record = ver_env.record_id().unwrap();
    let ver: EepPayload = serde_json::from_value(ver_env.payload).unwrap();
    let intent_parsed = Envelope::from_json(intent_env).unwrap();
    let intent_id = intent_parsed.payload["intent_id"].as_str().unwrap().to_string();
    let intent_record = intent_parsed.record_id().unwrap();
    let payload = EepDemandPayload {
        eep_id: ver.eep_id,
        version: ver.version,
        eep_record,
        issuer_did: issuer_did.to_string(),
        intent_id,
        intent_record,
        variant_id: None,
        note: None,
        reply_to: holder.address(),
        conversation_address: holder.address(),
        answer_by_secs: answer_by,
    };
    records::sign_demand(&holder.host, &payload).await.unwrap()
}

fn seed_demand(
    issuer: &Person,
    env: &str,
    card: &str,
    holder_did: &str,
    state: &str,
    answer_by: u64,
    answered: Option<(u64, Option<&str>)>,
) -> String {
    let rec_id = Envelope::from_json(env).unwrap().record_id().unwrap();
    let ver: EepPayload =
        serde_json::from_value(Envelope::from_json(card).unwrap().payload).unwrap();
    let (answered_at_secs, quote_record_id) = match answered {
        Some((at, q)) => (Some(at), q.map(str::to_string)),
        None => (None, None),
    };
    let row = IssuerDemandRow {
        kind: "demand".to_string(),
        envelope: env.to_string(),
        version_envelope: card.to_string(),
        eep_id: ver.eep_id,
        version: ver.version,
        holder_did: holder_did.to_string(),
        intent_id: "int_tea".to_string(),
        variant_id: None,
        reply_to: "did:key:zReply".to_string(),
        conversation_address: "did:key:zConv".to_string(),
        answer_by_secs: answer_by,
        reached_at_secs: answer_by - 10,
        via_mailbox: None,
        state: state.to_string(),
        answered_at_secs,
        quote_record_id,
    };
    issuer.host.set_storage_row(EEPS, &issuer_demand_key(&rec_id), &row);
    rec_id
}

fn dmd_count(host: &TestHost) -> usize {
    stored_ids(host, EEPS).into_iter().filter(|id| id.starts_with("dmd:")).count()
}

#[tokio::test]
async fn issuer_demand_rows_go_thirty_days_after_their_end() {
    let alice = person();
    let bob = person();
    let t0 = clock::now_secs();
    alice.host.set_now(t0);
    bob.host.set_now(t0);
    let card = issue_to(&alice, &bob.master_did).await.envelope;
    let offering = sign_intent(&alice, IntentKind::Offer, "tea", None, None);

    let d_q_env = sign_demand_env(&bob, &alice.master_did, &card, &offering, t0 + 100).await;
    let d_q = seed_demand(
        &alice,
        &d_q_env,
        &card,
        &bob.master_did,
        "quoted",
        t0 + 100,
        Some((t0 + 20, Some("rec_q1"))),
    );

    bob.host.set_now(t0 + 1);
    let d_d_env = sign_demand_env(&bob, &alice.master_did, &card, &offering, t0 + 100).await;
    let d_d = seed_demand(
        &alice,
        &d_d_env,
        &card,
        &bob.master_did,
        "declined",
        t0 + 100,
        Some((t0 + 30, None)),
    );
    let decl_env = records::sign_decline(
        &alice.host,
        &EepDeclinePayload {
            answers: d_d.clone(),
            eep_id: Envelope::from_json(&card).unwrap().payload["eep_id"]
                .as_str()
                .unwrap()
                .to_string(),
            version: 1,
            holder_did: bob.master_did.clone(),
            code: None,
            reason: Some(LocalText::plain(LangTag::parse_canonical("en").unwrap(), "no")),
        },
    )
    .await
    .unwrap();
    alice.host.set_storage_row(
        EEPS,
        &decline_key(&d_d),
        &DeclineRow {
            kind: "decline".to_string(),
            envelope: decl_env,
            coded: false,
            answer_by_secs: t0 + 100,
            send: send_state(&format!("{d_d}:decline"), "delivered", true),
        },
    );

    bob.host.set_now(t0 + 2);
    let d_u_env = sign_demand_env(&bob, &alice.master_did, &card, &offering, t0 + 50).await;
    let d_u = seed_demand(&alice, &d_u_env, &card, &bob.master_did, "received", t0 + 50, None);

    // Before 30 days nothing is deleted.
    assert_eq!(drive::drive_at(&alice.host, t0 + ANSWERED_KEEP_SECS).await.unwrap().cleaned, 0);

    // Failing derive keeps all three demand rows and asks for no rerun.
    let due = t0 + 100 + ANSWERED_KEEP_SECS;
    alice.host.fail_write(EEP_LOG, "*");
    let fail_out = drive::drive_at(&alice.host, due).await.unwrap();
    assert!(!fail_out.again);
    assert_eq!(dmd_count(&alice.host), 3);

    // Real run derives all four log events before deleting all three `dmd:` rows.
    let ok_out = drive::drive_at(&alice.host, due).await.unwrap();
    assert_eq!(ok_out.cleaned, 3);
    assert_eq!(dmd_count(&alice.host), 0);

    let log = eeplog::list_at(&alice.host, Default::default(), due).await.unwrap();
    let events: Vec<EepLogEvent> = log.entries.iter().map(|e| e.event).collect();
    assert!(events.contains(&EepLogEvent::DemandReceived));
    assert!(events.contains(&EepLogEvent::DemandQuoted));
    assert!(events.contains(&EepLogEvent::DemandDeclined));
    assert!(events.contains(&EepLogEvent::DemandUnanswered));
    assert!(!stored_ids(&alice.host, EEPS).contains(&issuer_demand_key(&d_q)));
    assert!(!stored_ids(&alice.host, EEPS).contains(&issuer_demand_key(&d_u)));
}

async fn invoke_demand(host: &TestHost, caller: &str, demand: &str, version: &str) -> Response {
    host.set_caller_origin(CallerOrigin::Verified(caller.to_string()));
    app::invoke(
        host,
        Request {
            method: "obligation.demand".to_string(),
            params: json!({ "demand": demand, "version": version }),
        },
    )
    .await
}

async fn setup_coded_decline(alice: &Person, bob: &Person, t0: u64) -> (String, String, String) {
    alice.use_service_id();
    bob.use_service_id();
    alice.host.set_now(t0);
    bob.host.set_now(t0);
    let mut long_life = issue_input(&bob.master_did);
    long_life.expires_in_secs = 40 * 86_400;
    let card = issue::issue(&alice.host, long_life).await.unwrap().envelope;
    let offering = sign_intent(alice, IntentKind::Offer, "tea", None, None);
    let rec_id = Envelope::from_json(&offering).unwrap().record_id().unwrap();
    let offering_copy = offering.clone();
    alice.host.on_call("catalog", "intent.get", move |_| {
        Ok(json!({
            "result": {
                "envelope": offering_copy, "record_id": rec_id, "intent_id": "int_tea",
                "kind": IntentKind::Offer, "status": IntentStatus::Active, "updated_at_secs": t0,
            }
        })
        .to_string())
    });

    let answer_by = t0 + REDEMPTION_NOTICE_SECS;
    let demand_env = sign_demand_env(bob, &alice.master_did, &card, &offering, answer_by).await;
    let d_id = Envelope::from_json(&demand_env).unwrap().record_id().unwrap();
    alice.host.set_delivery(Some(DeliveryInfo {
        mailbox: "did:key:zMbox".to_string(),
        stored_at_secs: answer_by + 1,
    }));
    let resp = invoke_demand(&alice.host, &bob.master_did, &demand_env, &card).await;
    assert!(resp.error.is_none(), "{resp:?}");
    drive::drive_at(&alice.host, t0).await.unwrap();
    (demand_env, card, d_id)
}

async fn seed_late_coded_decline(
    alice: &Person,
    card: &str,
    answer_by: u64,
) -> (String, String, u64) {
    let eep_id = Envelope::from_json(card).unwrap().payload["eep_id"].as_str().unwrap().to_string();
    let decl_env = records::sign_decline(
        &alice.host,
        &EepDeclinePayload {
            answers: "d_late".to_string(),
            eep_id,
            version: 1,
            holder_did: "did:key:zBob".to_string(),
            code: Some(DeclineCode::DemandLate),
            reason: None,
        },
    )
    .await
    .unwrap();
    let env = Envelope::from_json(&decl_env).unwrap();
    let decl_rec_id = env.record_id().unwrap();
    alice.host.set_storage_row(
        EEPS,
        &decline_key("d_late"),
        &DeclineRow {
            kind: "decline".to_string(),
            envelope: decl_env,
            coded: true,
            answer_by_secs: answer_by,
            send: send_state("d_late:decline", "delivered", true),
        },
    );
    alice.host.set_storage_row(
        EEPS,
        &decline_rec_key(&decl_rec_id),
        &DeclRecRow { demand_record_id: "d_late".to_string() },
    );
    ("d_late".to_string(), decl_rec_id, env.issued_at_secs)
}

fn seed_holdreq_and_protected_rows(alice: &Person, t0: u64) -> Vec<String> {
    alice.host.set_storage_row(
        EEPS,
        &holdings_req_key("hreq_1"),
        &HoldingsReqRow {
            kind: "holdreq".to_string(),
            request_record_id: "hreq_1".to_string(),
            holder_did: "did:key:zBob".to_string(),
            version_count: 17,
            created_at_secs: t0,
        },
    );
    let c1 = HoldingSendRow {
        request_record_id: "hreq_1".to_string(),
        chunk: 1,
        send: send_state("hreq_1:1", "delivered", true),
    };
    let c2 = HoldingSendRow {
        request_record_id: "hreq_1".to_string(),
        chunk: 2,
        send: send_state("hreq_1:2", "sent", false),
    };
    alice.host.set_storage_row(EEPS, &holding_send_key("hreq_1", 1), &c1);
    alice.host.set_storage_row(EEPS, &holding_send_key("hreq_1", 2), &c2);

    // Person's decline and permanent ledger/fence rows stay forever.
    alice.host.set_storage_row(
        EEPS,
        &decline_key("d_person"),
        &DeclineRow {
            kind: "decline".to_string(),
            envelope: "{}".to_string(),
            coded: false,
            answer_by_secs: t0,
            send: send_state("d_person:decline", "delivered", true),
        },
    );
    alice.host.set_storage_row(
        EEPS,
        &req_key("s_1"),
        &SplitReqRow {
            request_record_id: "s_1".to_string(),
            eep_id: "e1".to_string(),
            version: 1,
            parts_count: 1,
            created_at_secs: t0,
        },
    );
    alice.host.set_storage_row(
        EEPS,
        &req_send_key("s_1", 1),
        &ReqSendRow {
            request_record_id: "s_1".to_string(),
            chunk: 1,
            send: send_state("s_1:1", "delivered", true),
        },
    );
    alice.host.set_storage_row(EEPS, &claim_key("e1", 1, 1), &json!({ "keep": true }));
    alice.host.set_storage_row(EEPS, &free_key("e1", 1, 1), &json!({ "keep": true }));
    alice.host.set_storage_row(EEPS, &confirmed_key("e1", 1, 1), &json!({ "keep": true }));
    alice.host.set_storage_row(EEPS, &fork_key("e1", 1, "rec_other"), &json!({ "keep": true }));
    alice.host.set_storage_row(EEPS, &version_key("e1", 99), &json!({ "keep": true }));
    alice.host.set_storage_row(HELD, &demand_key("rec_h_dmd"), &json!({ "keep": true }));
    alice.host.set_storage_row(HELD, &held_key("e_held", 1), &json!({ "keep": true }));

    vec![
        decline_key("d_person"),
        req_key("s_1"),
        req_send_key("s_1", 1),
        claim_key("e1", 1, 1),
        free_key("e1", 1, 1),
        confirmed_key("e1", 1, 1),
        fork_key("e1", 1, "rec_other"),
        version_key("e1", 99),
    ]
}

#[tokio::test]
async fn coded_declines_go_and_records_stay() {
    let alice = person();
    let bob = person();
    let t0 = clock::now_secs();
    let (demand_env, card, d_id) = setup_coded_decline(&alice, &bob, t0).await;
    let decl_row: DeclineRow = row_in(&alice.host, EEPS, &decline_key(&d_id));
    let decl_rec_id = Envelope::from_json(&decl_row.envelope).unwrap().record_id().unwrap();
    let (late_id, late_rec_id, late_issued_at) =
        seed_late_coded_decline(&alice, &card, t0 - 500).await;
    let protected = seed_holdreq_and_protected_rows(&alice, t0);

    // At `answer_by + 30d` (before `late_issued_at + 30d`), the late coded decline
    // stays.
    drive::drive_at(&alice.host, (t0 - 500) + ANSWERED_KEEP_SECS).await.unwrap();
    assert!(stored_ids(&alice.host, EEPS).contains(&decline_key(&late_id)));
    assert!(stored_ids(&alice.host, EEPS).contains(&decline_rec_key(&late_rec_id)));
    // Open chunk keeps `holdreq:` too.
    assert!(stored_ids(&alice.host, EEPS).contains(&holdings_req_key("hreq_1")));

    // Finish chunk 2 of `holdreq_1` and pass both `max(answer_by, issued_at) +
    // 30d`.
    let mut c2: HoldingSendRow = row_in(&alice.host, EEPS, &holding_send_key("hreq_1", 2));
    c2.send.state = "delivered".to_string();
    c2.send.final_read = true;
    alice.host.set_storage_row(EEPS, &holding_send_key("hreq_1", 2), &c2);

    let after_all = (t0 + REDEMPTION_NOTICE_SECS).max(late_issued_at) + ANSWERED_KEEP_SECS;
    drive::drive_at(&alice.host, after_all).await.unwrap();
    let eeps_ids = stored_ids(&alice.host, EEPS);
    assert!(!eeps_ids.contains(&decline_key(&d_id)));
    assert!(!eeps_ids.contains(&decline_rec_key(&decl_rec_id)));
    assert!(!eeps_ids.contains(&decline_key(&late_id)));
    assert!(!eeps_ids.contains(&decline_rec_key(&late_rec_id)));
    assert!(!eeps_ids.contains(&holdings_req_key("hreq_1")));
    assert!(!eeps_ids.contains(&holding_send_key("hreq_1", 1)));
    assert!(!eeps_ids.contains(&holding_send_key("hreq_1", 2)));
    for keep in protected {
        assert!(eeps_ids.contains(&keep), "must keep {keep}");
    }
    assert!(stored_ids(&alice.host, HELD).contains(&held_key("e_held", 1)));
    assert!(stored_ids(&alice.host, HELD).contains(&demand_key("rec_h_dmd")));

    // Replaying the same demand after delete works within the daily cap.
    let resp = invoke_demand(&alice.host, &bob.master_did, &demand_env, &card).await;
    assert!(resp.error.is_none(), "{resp:?}");
    assert!(stored_ids(&alice.host, OUTBOX).contains(&pending_decline_key(&d_id)));
}

#[tokio::test]
async fn the_cleanup_stops_at_its_bound_and_a_failure_asks_for_no_rerun() {
    let alice = person();
    let holder = "did:key:zHolder";
    let t0 = clock::now_secs();
    let card = issue_to(&alice, holder).await.envelope;

    for i in 0..=MAX_CLEANED {
        let row = IssuerDemandRow {
            kind: "demand".to_string(),
            envelope: json!({
                "record_type": "eep-demand", "version": 1, "issued_at_secs": t0,
                "payload": {}, "signatures": []
            })
            .to_string(),
            version_envelope: card.clone(),
            eep_id: "eep_cap".to_string(),
            version: 1,
            holder_did: holder.to_string(),
            intent_id: "int_1".to_string(),
            variant_id: None,
            reply_to: "did:key:zReply".to_string(),
            conversation_address: "did:key:zConv".to_string(),
            answer_by_secs: t0 + 10,
            reached_at_secs: t0,
            via_mailbox: None,
            state: "received".to_string(),
            answered_at_secs: None,
            quote_record_id: None,
        };
        let dmd_id = format!("dmd_{i:03}");
        alice.host.set_storage_row(EEPS, &issuer_demand_key(&dmd_id), &row);
    }

    let due = t0 + 10 + ANSWERED_KEEP_SECS;
    // Queue one outbox send in `HELD` to prove an error during cleanup leaves
    // earlier steps intact.
    alice.host.set_storage_row(HELD, &out_key("early_k"), &out_row(HELD, "early_k", t0 + 99_999));
    alice.host.fail_write(EEP_LOG, "*");
    let err_out = drive::drive_at(&alice.host, due).await.unwrap();
    assert_eq!(err_out.sent, 1);
    assert!(!err_out.again);
    assert_eq!(err_out.cleanup_errors, 1);

    let first = drive::drive_at(&alice.host, due).await.unwrap();
    assert_eq!(first.cleaned, MAX_CLEANED as u32);
    assert!(first.again);
    assert_eq!(first.cleanup_errors, 0);
    assert_eq!(dmd_count(&alice.host), 1);

    let second = drive::drive_at(&alice.host, due).await.unwrap();
    assert_eq!(second.cleaned, 1);
    assert!(!second.again);
    assert_eq!(second.cleanup_errors, 0);
    assert_eq!(dmd_count(&alice.host), 0);

    // Fault rule 1 on an eligible held `sent:` row while rule 3 still cleans a
    // due demand row; later rules keep running and the counter reports it.
    alice.host.set_storage_row(HELD, &sent_key("r1_err"), &SentRow { sent_at_secs: t0 });
    alice.host.fail_write(HELD, sent_key("r1_err"));
    let extra_dmd = IssuerDemandRow {
        kind: "demand".to_string(),
        envelope: json!({
            "record_type": "eep-demand", "version": 1, "issued_at_secs": t0,
            "payload": {}, "signatures": []
        })
        .to_string(),
        version_envelope: card,
        eep_id: "eep_cap".to_string(),
        version: 1,
        holder_did: holder.to_string(),
        intent_id: "int_1".to_string(),
        variant_id: None,
        reply_to: "did:key:zReply".to_string(),
        conversation_address: "did:key:zConv".to_string(),
        answer_by_secs: t0 + 10,
        reached_at_secs: t0,
        via_mailbox: None,
        state: "received".to_string(),
        answered_at_secs: None,
        quote_record_id: None,
    };
    alice.host.set_storage_row(EEPS, &issuer_demand_key("dmd_after_r1_err"), &extra_dmd);
    let r1_err_out = drive::drive_at(&alice.host, due).await.unwrap();
    assert_eq!(r1_err_out.cleaned, 1);
    assert!(!r1_err_out.again);
    assert_eq!(r1_err_out.cleanup_errors, 1);
    assert_eq!(dmd_count(&alice.host), 0);
    assert!(stored_ids(&alice.host, HELD).contains(&sent_key("r1_err")));
}
