//! `obligation.drive`: the outbox, the status reads and the cleanup.

mod cleanup;

use syneroym_app_host::types::queued::{CallStatus, QueuedState, ReceiverMailbox, Rejection};
use syneroym_roym_core::{
    clock,
    eep::CLAIM_HOLD_AFTER_QUOTE_EXPIRY_SECS,
    method::NoParams,
    record::{Envelope, RecordDraft},
    testing::TestHost,
};

use crate::app::{
    drive,
    store::{
        AckRow, COUNTERS, ClaimRow, ConfirmedRow, CounterRow, EEPS, FreeRow, FreeWhy, HELD,
        HeldRow, HolderDemandRow, MailboxOfRow, OPEN_CLAIMS, OUTBOX, OpenClaimRow, OutRow,
        PendingOutboxRow, SendState, SentRow, claim_key, confirmed_key, demand_key, free_key,
        out_key, pending_outbox_key, poll_outbox_key, sent_key,
    },
    tests::stored_rows_of,
};

fn now() -> u64 {
    clock::now_secs()
}

fn out_row(target: &str, key: &str) -> (String, OutRow) {
    (
        format!("out:{key}"),
        OutRow {
            target: target.to_string(),
            method: "obligation.acknowledge".to_string(),
            request: "{}".to_string(),
            retry_until_secs: now() + 86_400,
            deposit_first: true,
        },
    )
}

fn ack_row(key: &str) -> (String, AckRow) {
    (
        format!("ack:rec_{key}"),
        AckRow {
            ack_envelope: ack_envelope(key),
            send: SendState {
                idempotency_key: key.to_string(),
                state: "pending".to_string(),
                receiver_mailbox: None,
                last_read_at_secs: 0,
                proofs: vec![],
                final_read: false,
            },
        },
    )
}

/// A signed-looking acknowledgement envelope naming `key`'s version. The
/// drive only reads its facts, so an unsigned record with the right shape
/// is enough here.
fn ack_envelope(key: &str) -> String {
    let draft = RecordDraft {
        version: 1,
        record_type: "eep-acknowledgement".to_string(),
        subject: "rec_x".to_string(),
        payload: serde_json::json!({
            "acknowledges": "rec_x",
            "record_type": "eep",
            "eep_id": "eep_x",
            "version": 1,
            "issuer_did": "did:key:zIssuer",
            "holder_did": "did:key:zHolder",
        }),
        expires_at_secs: None,
        supersedes: None,
    };
    Envelope::unsigned(draft, "did:key:zHolder".to_string(), None, now())
        .unwrap()
        .0
        .to_json()
        .unwrap()
        .replace("rec_x", key)
}

fn held_row() -> HeldRow {
    HeldRow {
        envelope: "{}".to_string(),
        eep_id: "eep_x".to_string(),
        version: 1,
        issuer_did: "did:key:zIssuer".to_string(),
        issuer_address: "did:key:zIssuerObligation".to_string(),
        status: "live".to_string(),
        expires_at_secs: now() + 1_000,
        revocation: "unknown".to_string(),
    }
}

fn put<T: serde::Serialize>(host: &TestHost, collection: &str, id: &str, row: &T) -> String {
    host.set_storage_row(collection, id, row);
    id.to_string()
}

#[tokio::test]
async fn each_out_row_is_enqueued_once_with_deposit_first_and_retry_until() {
    let host = TestHost::default();
    host.set_now(now());
    let (id, row) = out_row("did:key:zIssuer", "k1");
    put(&host, HELD, &id, &row);

    let first = drive::drive(&host, NoParams {}).await.unwrap();
    assert_eq!(first.sent, 1);
    let calls = host.tracked_calls();
    assert_eq!(calls.len(), 1);
    assert!(calls[0].queue.deposit_first);
    assert!(calls[0].queue.retry_until_secs.is_some_and(|t| t > now()));
    assert_eq!(calls[0].options.as_ref().unwrap().idempotency_key.as_deref(), Some("k1"));

    let second = drive::drive(&host, NoParams {}).await.unwrap();
    assert_eq!(second.sent, 0);
    assert_eq!(host.tracked_calls().len(), 1, "the sent marker stops a second send");
}

#[tokio::test]
async fn a_queue_error_leaves_the_row_for_the_next_run() {
    let host = TestHost::default();
    host.set_now(now());
    let (id, row) = out_row("did:key:zIssuer", "k1");
    put(&host, HELD, &id, &row);
    host.fail_enqueue("k1");

    let first = drive::drive(&host, NoParams {}).await.unwrap();
    assert_eq!(first.sent, 0);
    let rows = stored_rows_of(&host, HELD);
    assert!(!rows.iter().any(|id| id == &sent_key("k1")));

    let second = drive::drive(&host, NoParams {}).await.unwrap();
    assert_eq!(second.sent, 1);
}

#[tokio::test]
async fn sends_to_one_target_are_paced_below_the_receivers_slot_limit() {
    let host = TestHost::default();
    host.set_now(now());
    for n in 0..31 {
        let (id, row) = out_row("did:key:zIssuer", &format!("k{n}"));
        put(&host, HELD, &id, &row);
    }
    let first = drive::drive(&host, NoParams {}).await.unwrap();
    assert_eq!(first.sent, 30);

    let second = drive::drive(&host, NoParams {}).await.unwrap();
    assert_eq!(second.sent, 0, "the hourly pace is full");
    assert_eq!(host.tracked_calls().len(), 30);
}

#[tokio::test]
async fn a_delivered_status_copies_its_proofs_and_the_no_mailbox_fact() {
    let host = TestHost::default();
    host.set_now(now());
    let (ack_id, ack) = ack_row("k1");
    put(&host, HELD, &ack_id, &ack);
    put(&host, HELD, "held:eep_x:1", &held_row());
    put(&host, HELD, &sent_key("k1"), &crate::app::store::SentRow { sent_at_secs: now() });
    host.set_queued_status(
        "k1",
        Some(CallStatus {
            state: QueuedState::Delivered,
            receiver_mailbox: ReceiverMailbox::NoMailbox,
            deposit_proofs: vec!["proof-1".to_string(), "proof-2".to_string()],
        }),
    );

    let out = drive::drive(&host, NoParams {}).await.unwrap();
    assert_eq!(out.polled, 1);

    let stored: AckRow = row(&host, &ack_id);
    assert_eq!(stored.send.state, "delivered");
    assert_eq!(stored.send.proofs, ["proof-1", "proof-2"]);
    assert!(stored.send.last_read_at_secs >= now());

    let mailbox: MailboxOfRow = row(&host, &crate::app::store::mailbox_of_key("did:key:zIssuer"));
    assert_eq!(mailbox.value, "none");

    // A later read copies nothing twice. The read that already saw the
    // final state is the one extra read; after it the row is not polled.
    let again = drive::drive(&host, NoParams {}).await.unwrap();
    assert_eq!(again.polled, 1, "a delivered call still gets one more read");
    let stored: AckRow = row(&host, &ack_id);
    assert_eq!(stored.send.proofs.len(), 2);

    let third = drive::drive(&host, NoParams {}).await.unwrap();
    assert_eq!(third.polled, 0, "a finished call is not polled again");
    let stored: AckRow = row(&host, &ack_id);
    assert_eq!(stored.send.state, "delivered", "the final state is never overwritten");
    assert!(stored.send.final_read);
}

#[tokio::test]
async fn an_unknown_mailbox_writes_nothing_and_keeps_the_older_fact() {
    let host = TestHost::default();
    host.set_now(now());
    let (ack_id, ack) = ack_row("k1");
    put(&host, HELD, &ack_id, &ack);
    put(&host, HELD, "held:eep_x:1", &held_row());
    put(&host, HELD, &sent_key("k1"), &crate::app::store::SentRow { sent_at_secs: now() });
    put(
        &host,
        HELD,
        &crate::app::store::mailbox_of_key("did:key:zIssuer"),
        &MailboxOfRow { value: "none".to_string(), read_at_secs: now() - 10 },
    );
    host.set_queued_status(
        "k1",
        Some(CallStatus {
            state: QueuedState::Pending,
            receiver_mailbox: ReceiverMailbox::Unknown,
            deposit_proofs: vec![],
        }),
    );

    drive::drive(&host, NoParams {}).await.unwrap();
    let mailbox: MailboxOfRow = row(&host, &crate::app::store::mailbox_of_key("did:key:zIssuer"));
    assert_eq!(mailbox.value, "none");
    assert_eq!(mailbox.read_at_secs, now() - 10);
}

#[tokio::test]
async fn a_mailbox_status_writes_the_issuers_mailbox_did() {
    let host = TestHost::default();
    host.set_now(now());
    let (ack_id, ack) = ack_row("k1");
    put(&host, HELD, &ack_id, &ack);
    put(&host, HELD, "held:eep_x:1", &held_row());
    put(&host, HELD, &sent_key("k1"), &crate::app::store::SentRow { sent_at_secs: now() });
    host.set_queued_status(
        "k1",
        Some(CallStatus {
            state: QueuedState::Pending,
            receiver_mailbox: ReceiverMailbox::Mailbox("did:key:zMailbox".to_string()),
            deposit_proofs: vec![],
        }),
    );

    drive::drive(&host, NoParams {}).await.unwrap();
    let mailbox: MailboxOfRow = row(&host, &crate::app::store::mailbox_of_key("did:key:zIssuer"));
    assert_eq!(mailbox.value, "did:key:zMailbox");
}

#[tokio::test]
async fn the_drive_polls_the_oldest_read_first() {
    let host = TestHost::default();
    let at = now();
    host.set_now(at);
    for n in 0..51u64 {
        let (id, mut ack) = ack_row(&format!("k{n}"));
        ack.send.last_read_at_secs = n;
        put(&host, HELD, &id, &ack);
        put(
            &host,
            HELD,
            &sent_key(&format!("k{n}")),
            &crate::app::store::SentRow { sent_at_secs: at },
        );
        host.set_queued_status(
            format!("k{n}"),
            Some(CallStatus {
                state: QueuedState::Pending,
                receiver_mailbox: ReceiverMailbox::Unknown,
                deposit_proofs: vec![],
            }),
        );
    }

    let out = drive::drive(&host, NoParams {}).await.unwrap();
    assert_eq!(out.polled, 50);
    assert!(out.again, "the run bound stopped it");
    for n in 0..50u64 {
        let (id, _) = ack_row(&format!("k{n}"));
        let row: AckRow = row(&host, &id);
        assert_eq!(row.send.last_read_at_secs, at, "the oldest rows are polled first");
    }
    let (newest, _) = ack_row("k50");
    let row: AckRow = row(&host, &newest);
    assert_eq!(row.send.last_read_at_secs, 50, "the newest row waits for the next run");
}

#[tokio::test]
async fn a_missing_status_after_a_non_final_state_re_enqueues_the_same_call() {
    let host = TestHost::default();
    host.set_now(now());
    let (ack_id, ack) = ack_row("k1");
    put(&host, HELD, &ack_id, &ack);
    put(&host, HELD, &sent_key("k1"), &crate::app::store::SentRow { sent_at_secs: now() });
    let (out_id, out) = out_row("did:key:zIssuer", "k1");
    put(&host, HELD, &out_id, &out);
    host.set_queued_status("k1", None);

    drive::drive(&host, NoParams {}).await.unwrap();
    let rows = stored_rows_of(&host, HELD);
    assert!(!rows.iter().any(|id| id == &sent_key("k1")), "the sent marker is dropped");
    assert!(rows.iter().any(|id| id == &ack_id), "the ack row is kept");
    let row: AckRow = row(&host, &ack_id);
    assert_eq!(row.send.state, "pending");

    // The next run sends the same call again under the same key, once.
    host.set_queued_status(
        "k1",
        Some(CallStatus {
            state: QueuedState::Pending,
            receiver_mailbox: ReceiverMailbox::Unknown,
            deposit_proofs: vec![],
        }),
    );
    let second = drive::drive(&host, NoParams {}).await.unwrap();
    assert_eq!(second.sent, 1);
    assert!(stored_rows_of(&host, HELD).iter().any(|id| id == &sent_key("k1")));
    let third = drive::drive(&host, NoParams {}).await.unwrap();
    assert_eq!(third.sent, 0, "the same call is not sent twice");
    assert_eq!(host.tracked_calls().len(), 1);
    assert_eq!(
        host.tracked_calls()[0].options.as_ref().unwrap().idempotency_key.as_deref(),
        Some("k1")
    );
}

#[tokio::test]
async fn a_missing_status_after_a_final_state_is_status_lost_and_keeps_its_proofs() {
    let host = TestHost::default();
    host.set_now(now());
    let (ack_id, mut ack) = ack_row("k1");
    ack.send.state = "delivered".to_string();
    ack.send.proofs = vec!["proof-1".to_string()];
    put(&host, HELD, &ack_id, &ack);
    put(&host, HELD, &sent_key("k1"), &crate::app::store::SentRow { sent_at_secs: now() });
    let mailbox_id = crate::app::store::mailbox_of_key("did:key:zIssuer");
    put(
        &host,
        HELD,
        &mailbox_id,
        &MailboxOfRow { value: "none".to_string(), read_at_secs: now() - 10 },
    );
    host.set_queued_status("k1", None);

    drive::drive(&host, NoParams {}).await.unwrap();
    let ack: AckRow = row(&host, &ack_id);
    assert_eq!(ack.send.state, "status-lost");
    assert_eq!(ack.send.proofs, ["proof-1"]);
    let mailbox: MailboxOfRow = row(&host, &mailbox_id);
    assert_eq!(mailbox.value, "none", "the mailbox fact outlives the status row");
}

#[tokio::test]
async fn the_drive_deletes_old_counter_rows_and_stops_at_five_hundred() {
    let host = TestHost::default();
    host.set_now(now());
    let old_bucket = now() / 3_600 - 1;
    for n in 0..520 {
        put(&host, COUNTERS, &format!("count:slot:{n}:{old_bucket}"), &CounterRow { n: 1 });
    }
    let current =
        put(&host, COUNTERS, &format!("count:slot:1:{}", now() / 3_600), &CounterRow { n: 2 });

    // The current-bucket row is examined and uses one of the 500 slots.
    let first = drive::drive(&host, NoParams {}).await.unwrap();
    assert_eq!(first.deleted, 499);
    let left = stored_rows_of(&host, COUNTERS);
    assert_eq!(left.len(), 22);
    assert!(left.contains(&current));

    let second = drive::drive(&host, NoParams {}).await.unwrap();
    assert_eq!(second.deleted, 21);
    assert_eq!(stored_rows_of(&host, COUNTERS), vec![current]);
}

#[tokio::test]
async fn drive_frees_unconfirmed_claims_after_quote_expiry_plus_thirty_days() {
    let host = TestHost::default();
    let base = now();
    let not_yet_due = base - CLAIM_HOLD_AFTER_QUOTE_EXPIRY_SECS + 60;
    let due = base - CLAIM_HOLD_AFTER_QUOTE_EXPIRY_SECS;

    // Claim 1: unconfirmed, not yet past 30 days.
    put(
        &host,
        EEPS,
        &claim_key("eep_1", 1, 1),
        &ClaimRow {
            agreement: "rec_1".to_string(),
            commitment_id: "c1".to_string(),
            quote_expires_at_secs: not_yet_due,
            created_at_secs: not_yet_due - 1_000,
        },
    );
    put(
        &host,
        OPEN_CLAIMS,
        &claim_key("eep_1", 1, 1),
        &OpenClaimRow { quote_expires_at_secs: not_yet_due },
    );
    // Claim 2: unconfirmed and past 30 days.
    put(
        &host,
        EEPS,
        &claim_key("eep_2", 1, 1),
        &ClaimRow {
            agreement: "rec_2".to_string(),
            commitment_id: "c1".to_string(),
            quote_expires_at_secs: due,
            created_at_secs: due - 1_000,
        },
    );
    put(
        &host,
        OPEN_CLAIMS,
        &claim_key("eep_2", 1, 1),
        &OpenClaimRow { quote_expires_at_secs: due },
    );
    // Claim 3: confirmed and past 30 days (must never be freed by drive, and
    // its stale index entry is cleaned up).
    put(
        &host,
        EEPS,
        &claim_key("eep_3", 1, 1),
        &ClaimRow {
            agreement: "rec_3".to_string(),
            commitment_id: "c1".to_string(),
            quote_expires_at_secs: due,
            created_at_secs: due - 1_000,
        },
    );
    put(
        &host,
        OPEN_CLAIMS,
        &claim_key("eep_3", 1, 1),
        &OpenClaimRow { quote_expires_at_secs: due },
    );
    put(&host, EEPS, &confirmed_key("eep_3", 1, 1), &ConfirmedRow { at_secs: due });
    // Claim 4: orphaned index entry with no `claim:` row in `eeps`, overdue.
    put(
        &host,
        OPEN_CLAIMS,
        &claim_key("eep_4", 1, 1),
        &OpenClaimRow { quote_expires_at_secs: due },
    );

    drive::drive(&host, NoParams {}).await.unwrap();
    assert!(!stored_rows_of(&host, EEPS).contains(&free_key("eep_1", 1, 1)));
    let free2: FreeRow = row_in(&host, EEPS, &free_key("eep_2", 1, 1));
    assert_eq!(free2.why, FreeWhy::Lapsed);
    assert!(!stored_rows_of(&host, EEPS).contains(&free_key("eep_3", 1, 1)));
    assert_eq!(stored_rows_of(&host, OPEN_CLAIMS), vec![claim_key("eep_1", 1, 1)]);
    assert!(
        !host.queries().iter().any(|(col, opts)| col == EEPS && opts.filter.is_none()),
        "lapse_claims and cleanup never scan all of eeps"
    );
}

#[tokio::test]
async fn drive_uses_claim_row_expiry_and_keeps_fresh_orphan_pointers() {
    let host = TestHost::default();
    let base = now();
    let not_yet_due = base - CLAIM_HOLD_AFTER_QUOTE_EXPIRY_SECS + 60;
    let due = base - CLAIM_HOLD_AFTER_QUOTE_EXPIRY_SECS;

    // Live claim not yet due whose index pointer holds a racing loser's
    // earlier expiry (must follow ClaimRow, not OpenClaimRow).
    put(
        &host,
        EEPS,
        &claim_key("eep_5", 1, 1),
        &ClaimRow {
            agreement: "rec_5".to_string(),
            commitment_id: "c1".to_string(),
            quote_expires_at_secs: not_yet_due,
            created_at_secs: not_yet_due - 1_000,
        },
    );
    put(
        &host,
        OPEN_CLAIMS,
        &claim_key("eep_5", 1, 1),
        &OpenClaimRow { quote_expires_at_secs: due },
    );
    // Live claim already due whose index pointer holds a later expiry
    // (must follow ClaimRow and lapse).
    put(
        &host,
        EEPS,
        &claim_key("eep_6", 1, 1),
        &ClaimRow {
            agreement: "rec_6".to_string(),
            commitment_id: "c1".to_string(),
            quote_expires_at_secs: due,
            created_at_secs: due - 1_000,
        },
    );
    put(
        &host,
        OPEN_CLAIMS,
        &claim_key("eep_6", 1, 1),
        &OpenClaimRow { quote_expires_at_secs: not_yet_due },
    );
    // Orphaned index entry not yet overdue (kept in case `claim_at`
    // is still between the index write and creating the `claim:` row).
    put(
        &host,
        OPEN_CLAIMS,
        &claim_key("eep_7", 1, 1),
        &OpenClaimRow { quote_expires_at_secs: not_yet_due },
    );

    drive::drive(&host, NoParams {}).await.unwrap();
    assert!(!stored_rows_of(&host, EEPS).contains(&free_key("eep_5", 1, 1)));
    let free6: FreeRow = row_in(&host, EEPS, &free_key("eep_6", 1, 1));
    assert_eq!(free6.why, FreeWhy::Lapsed);
    assert_eq!(
        stored_rows_of(&host, OPEN_CLAIMS),
        vec![claim_key("eep_5", 1, 1), claim_key("eep_7", 1, 1)]
    );
}

#[tokio::test]
async fn outbox_index_tracks_issuer_sends_and_keeps_fresh_orphans() {
    let host = TestHost::default();
    let base = now();
    host.set_now(base);

    // 1. Fresh orphan `pending:` stays before 1 day, and an expired orphan
    // (`created_at_secs` 1 day old) leaves on the first drive.
    put(
        &host,
        OUTBOX,
        &pending_outbox_key("orphan_fresh"),
        &PendingOutboxRow {
            collection: EEPS.to_string(),
            answer_row_id: "decline:rec_orphan_1".to_string(),
            created_at_secs: base,
        },
    );
    put(
        &host,
        OUTBOX,
        &pending_outbox_key("orphan_old"),
        &PendingOutboxRow {
            collection: EEPS.to_string(),
            answer_row_id: "decline:rec_orphan_2".to_string(),
            created_at_secs: base - drive::OUTBOX_ORPHAN_TTL_SECS,
        },
    );

    // 2. Real pending row writes `poll:` and `sent:`, and deletes `pending:`.
    let key = "rec_d1:decline";
    let answer_id = "decline:rec_d1".to_string();
    put(
        &host,
        EEPS,
        &answer_id,
        &serde_json::json!({
            "envelope": "{}",
            "coded": false,
            "answer_by_secs": base + 3_600,
            "idempotency_key": key,
            "state": "sent",
            "last_read_at_secs": 0,
            "proofs": [],
            "final_read": false,
        }),
    );
    put(
        &host,
        EEPS,
        &out_key(key),
        &OutRow {
            target: "did:key:zHolder".to_string(),
            method: "obligation.deliver".to_string(),
            request: "{}".to_string(),
            retry_until_secs: base + 86_400,
            deposit_first: true,
        },
    );
    put(
        &host,
        OUTBOX,
        &pending_outbox_key(key),
        &PendingOutboxRow {
            collection: EEPS.to_string(),
            answer_row_id: answer_id.clone(),
            created_at_secs: base,
        },
    );

    drive::drive(&host, NoParams {}).await.unwrap();
    assert_eq!(host.tracked_calls().len(), 1);
    assert!(stored_rows_of(&host, OUTBOX).contains(&pending_outbox_key("orphan_fresh")));
    assert!(!stored_rows_of(&host, OUTBOX).contains(&pending_outbox_key("orphan_old")));
    assert!(!stored_rows_of(&host, OUTBOX).contains(&pending_outbox_key(key)));
    assert!(stored_rows_of(&host, OUTBOX).contains(&poll_outbox_key(key)));
    assert!(stored_rows_of(&host, EEPS).contains(&sent_key(key)));

    // 3. Poll copies proofs without writing `mailbox_of:` in `held`, then
    // deletes `poll:` after the extra read once final.
    host.set_queued_status(
        key,
        Some(CallStatus {
            state: QueuedState::Delivered,
            receiver_mailbox: ReceiverMailbox::NoMailbox,
            deposit_proofs: vec!["proof-issuer".to_string()],
        }),
    );
    drive::drive(&host, NoParams {}).await.unwrap();
    let updated: SendState = row_in(&host, EEPS, &answer_id);
    assert_eq!(updated.state, "delivered");
    assert_eq!(updated.proofs, vec!["proof-issuer"]);
    assert!(!updated.final_read);
    assert!(stored_rows_of(&host, HELD).is_empty());

    drive::drive(&host, NoParams {}).await.unwrap();
    let finalized: SendState = row_in(&host, EEPS, &answer_id);
    assert!(finalized.final_read);
    assert!(!stored_rows_of(&host, OUTBOX).contains(&poll_outbox_key(key)));
    assert!(stored_rows_of(&host, OUTBOX).contains(&pending_outbox_key("orphan_fresh")));
}

#[tokio::test]
async fn outbox_writes_poll_before_sent_and_recovers_after_crash_post_sent() {
    let host = TestHost::default();
    let base = now();
    host.set_now(base);
    let key = "rec_d_crash:decline";
    let answer_id = "decline:rec_d_crash".to_string();
    put(
        &host,
        EEPS,
        &answer_id,
        &serde_json::json!({
            "envelope": "{}",
            "coded": true,
            "answer_by_secs": base + 3_600,
            "idempotency_key": key,
            "state": "sent",
            "last_read_at_secs": 0,
            "proofs": [],
            "final_read": false,
        }),
    );
    put(
        &host,
        EEPS,
        &out_key(key),
        &OutRow {
            target: "did:key:zHolder".to_string(),
            method: "obligation.deliver".to_string(),
            request: "{}".to_string(),
            retry_until_secs: base + 86_400,
            deposit_first: true,
        },
    );
    put(
        &host,
        OUTBOX,
        &pending_outbox_key(key),
        &PendingOutboxRow {
            collection: EEPS.to_string(),
            answer_row_id: answer_id,
            created_at_secs: base,
        },
    );

    // Fault right on `sent:` after `poll:` was already written.
    host.fail_write(EEPS, "sent:");
    assert!(drive::drive(&host, NoParams {}).await.is_err());
    assert!(stored_rows_of(&host, OUTBOX).contains(&poll_outbox_key(key)));
    assert!(stored_rows_of(&host, OUTBOX).contains(&pending_outbox_key(key)));
    assert!(!stored_rows_of(&host, EEPS).contains(&sent_key(key)));

    // Simulate the case where `sent:` succeeded before a crash that left
    // `pending:` in place: next drive cleans `pending:` without re-enqueuing,
    // and keeps polling the router status.
    let sent_calls_before = host.tracked_calls().len();
    host.restart();
    put(&host, EEPS, &sent_key(key), &SentRow { sent_at_secs: base });
    host.set_queued_status(
        key,
        Some(CallStatus {
            state: QueuedState::Pending,
            receiver_mailbox: ReceiverMailbox::Unknown,
            deposit_proofs: vec![],
        }),
    );
    drive::drive(&host, NoParams {}).await.unwrap();
    assert_eq!(host.tracked_calls().len(), sent_calls_before);
    assert!(stored_rows_of(&host, OUTBOX).contains(&poll_outbox_key(key)));
    assert!(!stored_rows_of(&host, OUTBOX).contains(&pending_outbox_key(key)));
}

#[tokio::test]
async fn polling_a_demand_maps_call_failed_and_undeliverable_and_copies_mailbox() {
    let host = TestHost::default();
    let base = now();
    host.set_now(base);
    let make_demand = |id: &str| {
        put(
            &host,
            HELD,
            &demand_key(id),
            &HolderDemandRow {
                kind: "demand".to_string(),
                envelope: "{}".to_string(),
                eep_id: "eep_x".to_string(),
                version: 1,
                issuer_did: "did:key:zIssuer".to_string(),
                intent_envelope: "{}".to_string(),
                variant_id: None,
                answer_by_secs: base + 3_600,
                send: SendState {
                    idempotency_key: id.to_string(),
                    state: "sent".to_string(),
                    receiver_mailbox: None,
                    last_read_at_secs: 0,
                    proofs: vec![],
                    final_read: false,
                },
                answer: None,
                price_check: None,
            },
        );
        put(&host, HELD, &sent_key(id), &SentRow { sent_at_secs: base });
    };

    make_demand("rec_cf");
    make_demand("rec_signed_rej");
    host.set_queued_status(
        "rec_cf",
        Some(CallStatus {
            state: QueuedState::Rejected(Rejection {
                code: "call_failed".to_string(),
                signed: false,
            }),
            receiver_mailbox: ReceiverMailbox::Mailbox("did:key:zMbox".to_string()),
            deposit_proofs: vec!["proof-cf".to_string()],
        }),
    );
    host.set_queued_status(
        "rec_signed_rej",
        Some(CallStatus {
            state: QueuedState::Rejected(Rejection {
                code: "not_eligible".to_string(),
                signed: true,
            }),
            receiver_mailbox: ReceiverMailbox::Unknown,
            deposit_proofs: vec!["proof-rej".to_string()],
        }),
    );

    let out = drive::drive(&host, NoParams {}).await.unwrap();
    assert_eq!(out.polled, 2);

    let cf: HolderDemandRow = row(&host, &demand_key("rec_cf"));
    assert_eq!(cf.send.state, "call-failed");
    assert_eq!(cf.send.proofs, vec!["proof-cf"]);
    let rej: HolderDemandRow = row(&host, &demand_key("rec_signed_rej"));
    assert_eq!(rej.send.state, "undeliverable");
    assert_eq!(rej.send.proofs, vec!["proof-rej"]);

    let mailbox: MailboxOfRow = row(&host, &crate::app::store::mailbox_of_key("did:key:zIssuer"));
    assert_eq!(mailbox.value, "did:key:zMbox");
}

fn row_in<T: serde::de::DeserializeOwned>(host: &TestHost, collection: &str, id: &str) -> T {
    host.stored_rows(collection)
        .into_iter()
        .find(|(row_id, _)| row_id == id)
        .map(|(_, payload)| serde_json::from_slice(&payload).unwrap())
        .expect("row exists")
}

fn row<T: serde::de::DeserializeOwned>(host: &TestHost, id: &str) -> T {
    host.stored_rows(HELD)
        .into_iter()
        .find(|(row_id, _)| row_id == id)
        .map(|(_, payload)| serde_json::from_slice(&payload).unwrap())
        .expect("row exists")
}
