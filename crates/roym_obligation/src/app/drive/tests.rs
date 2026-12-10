//! `obligation.drive`: the outbox, the status reads and the cleanup.

use syneroym_app_host::types::queued::{CallStatus, QueuedState, ReceiverMailbox};
use syneroym_roym_core::{
    clock,
    method::NoParams,
    record::{Envelope, RecordDraft},
    testing::TestHost,
};

use crate::app::{
    drive,
    store::{AckRow, COUNTERS, CounterRow, HELD, HeldRow, MailboxOfRow, OutRow, sent_key},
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
            idempotency_key: key.to_string(),
            state: "pending".to_string(),
            receiver_mailbox: None,
            last_read_at_secs: 0,
            proofs: vec![],
            final_read: false,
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
    assert_eq!(stored.state, "delivered");
    assert_eq!(stored.proofs, ["proof-1", "proof-2"]);
    assert!(stored.last_read_at_secs >= now());

    let mailbox: MailboxOfRow = row(&host, &crate::app::store::mailbox_of_key("did:key:zIssuer"));
    assert_eq!(mailbox.value, "none");

    // A later read copies nothing twice.
    let again = drive::drive(&host, NoParams {}).await.unwrap();
    assert_eq!(again.polled, 1, "a delivered call still gets one more read");
    let stored: AckRow = row(&host, &ack_id);
    assert_eq!(stored.proofs.len(), 2);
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
    assert_eq!(row.state, "pending");
}

#[tokio::test]
async fn a_missing_status_after_a_final_state_is_status_lost_and_keeps_its_proofs() {
    let host = TestHost::default();
    host.set_now(now());
    let (ack_id, mut ack) = ack_row("k1");
    ack.state = "delivered".to_string();
    ack.proofs = vec!["proof-1".to_string()];
    put(&host, HELD, &ack_id, &ack);
    put(&host, HELD, &sent_key("k1"), &crate::app::store::SentRow { sent_at_secs: now() });
    host.set_queued_status("k1", None);

    drive::drive(&host, NoParams {}).await.unwrap();
    let row: AckRow = row(&host, &ack_id);
    assert_eq!(row.state, "status-lost");
    assert_eq!(row.proofs, ["proof-1"]);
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

    let first = drive::drive(&host, NoParams {}).await.unwrap();
    assert_eq!(first.deleted, 500);
    let left = stored_rows_of(&host, COUNTERS);
    assert_eq!(left.len(), 21);
    assert!(left.contains(&current));

    let second = drive::drive(&host, NoParams {}).await.unwrap();
    assert_eq!(second.deleted, 20);
    assert_eq!(stored_rows_of(&host, COUNTERS), vec![current]);
}

fn row<T: serde::de::DeserializeOwned>(host: &TestHost, id: &str) -> T {
    host.stored_rows(HELD)
        .into_iter()
        .find(|(row_id, _)| row_id == id)
        .map(|(_, payload)| serde_json::from_slice(&payload).unwrap())
        .expect("row exists")
}
