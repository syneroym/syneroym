use rusqlite::{Connection, Transaction, params};
use syneroym_async_queue::{DEFAULT_MAX_PENDING_ROWS, Queue, QueueConfig};
use syneroym_core::config::RetryPolicy;

use super::*;

fn config() -> QueueConfig {
    QueueConfig {
        retry: RetryPolicy {
            max_attempts: 3,
            initial_backoff_ms: 100,
            backoff_multiplier: 2.0,
            max_backoff_ms: 900_000,
        },
        visibility_timeout_ms: 120_000,
        dlq_max_rows: 1000,
        max_pending_rows: DEFAULT_MAX_PENDING_ROWS,
    }
}

fn queue() -> Queue {
    let queue = Queue::open_in_memory(config()).unwrap();
    ensure_schema(&queue).unwrap();
    queue
}

fn with_conn<T>(queue: &Queue, f: impl FnOnce(&Connection) -> Result<T>) -> T {
    queue.transaction(|tx, _| f(tx)).unwrap()
}

fn insert_status(conn: &Connection, key: &str, state: &str, settled_at_ms: Option<i64>) {
    conn.execute(
        "INSERT INTO queued_status
             (idempotency_key, state, deposits, updated_at_ms, settled_at_ms)
         VALUES (?1, ?2, 0, 1, ?3)",
        params![key, state, settled_at_ms],
    )
    .unwrap();
}

fn insert_proof(conn: &Connection, key: &str, deposit_id: &str, seq: i64) {
    conn.execute(
        "INSERT INTO queued_deposits (idempotency_key, deposit_id, seq, proof_json)
         VALUES (?1, ?2, ?3, ?4)",
        params![key, deposit_id, seq, format!("{{\"id\":\"{deposit_id}\"}}")],
    )
    .unwrap();
}

fn count(conn: &Connection, table: &str) -> i64 {
    conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| row.get(0)).unwrap()
}

fn fill(conn: &Connection, saved_from: i64, settled: bool) {
    for i in 0..MAX_STATUS_ROWS_PER_SERVICE {
        let settled_at = settled.then_some(saved_from + i as i64);
        insert_status(conn, &format!("k-{i}"), "delivered", settled_at);
    }
}

#[test]
fn start_makes_pending_with_no_deposits() {
    let queue = queue();
    assert!(with_conn(&queue, |conn| start(conn, "k", 1_000)));
    let status = with_conn(&queue, |conn| read(conn, "k")).unwrap();

    assert_eq!(status.state, QueuedState::Pending);
    assert_eq!(status.receiver_mailbox, ReceiverMailbox::Unknown);
    assert!(status.deposit_proofs.is_empty());
    assert_eq!(
        with_conn(&queue, |conn| {
            let deposits: i64 = conn.query_row(
                "SELECT deposits FROM queued_status WHERE idempotency_key = 'k'",
                [],
                |row| row.get(0),
            )?;
            Ok(deposits)
        }),
        0
    );
}

#[test]
fn start_on_an_ended_row_resets_it_and_keeps_its_proofs() {
    let queue = queue();
    with_conn(&queue, |conn| {
        insert_status(conn, "k", "delivered", Some(5_000));
        insert_proof(conn, "k", "dep-1", 1);
        conn.execute(
            "UPDATE queued_status SET deposits = 1, reject_code = 'x', reject_signed = 1
             WHERE idempotency_key = 'k'",
            [],
        )?;
        Ok(())
    });

    with_conn(&queue, |conn| start(conn, "k", 9_000));

    with_conn(&queue, |conn| {
        let status = read(conn, "k")?.unwrap();
        assert_eq!(status.state, QueuedState::Pending);
        assert_eq!(status.deposit_proofs.len(), 1, "the proof stays");
        let (code, signed, deposits, settled, updated) = conn.query_row(
            "SELECT reject_code, reject_signed, deposits, settled_at_ms, updated_at_ms
                 FROM queued_status WHERE idempotency_key = 'k'",
            [],
            |row| {
                Ok((
                    row.get::<_, Option<String>>(0)?,
                    row.get::<_, Option<i64>>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, Option<i64>>(3)?,
                    row.get::<_, i64>(4)?,
                ))
            },
        )?;
        assert_eq!(code, None);
        assert_eq!(signed, None);
        assert_eq!(deposits, 0);
        assert_eq!(settled, None);
        assert_eq!(updated, 9_000);
        Ok(())
    });
}

#[test]
fn start_while_a_call_is_live_does_not_touch_it() {
    let queue = queue();
    with_conn(&queue, |conn| {
        insert_status(conn, "k", "deposited", None);
        insert_proof(conn, "k", "dep-1", 1);
        conn.execute(
            "UPDATE queued_status SET deposits = 1, receiver_mailbox = 'did:key:mailbox',
                                      updated_at_ms = 111
             WHERE idempotency_key = 'k'",
            [],
        )?;
        Ok(())
    });

    with_conn(&queue, |conn| start(conn, "k", 9_000));

    with_conn(&queue, |conn| {
        let status = read(conn, "k")?.unwrap();
        assert_eq!(status.state, QueuedState::Deposited);
        assert_eq!(status.receiver_mailbox, ReceiverMailbox::Mailbox("did:key:mailbox".into()));
        assert_eq!(status.deposit_proofs.len(), 1);
        let (deposits, updated): (i64, i64) = conn.query_row(
            "SELECT deposits, updated_at_ms FROM queued_status WHERE idempotency_key = 'k'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        assert_eq!(deposits, 1);
        assert_eq!(updated, 111);
        Ok(())
    });
}

#[test]
fn record_direct_makes_delivered_with_no_mailbox() {
    let queue = queue();
    with_conn(&queue, |conn| record_direct(conn, "k", &ReceiverMailbox::Unknown, 7_000));

    with_conn(&queue, |conn| {
        let status = read(conn, "k")?.unwrap();
        assert_eq!(status.state, QueuedState::Delivered);
        assert_eq!(status.receiver_mailbox, ReceiverMailbox::Unknown);
        let settled: Option<i64> = conn.query_row(
            "SELECT settled_at_ms FROM queued_status WHERE idempotency_key = 'k'",
            [],
            |row| row.get(0),
        )?;
        assert_eq!(settled, Some(7_000));
        Ok(())
    });
}

#[test]
fn record_direct_never_changes_a_live_row_or_its_proofs() {
    let queue = queue();
    with_conn(&queue, |conn| {
        insert_status(conn, "k", "deposited", None);
        insert_proof(conn, "k", "dep-1", 1);
        conn.execute("UPDATE queued_status SET deposits = 1 WHERE idempotency_key = 'k'", [])?;
        Ok(())
    });

    with_conn(&queue, |conn| record_direct(conn, "k", &ReceiverMailbox::Unknown, 7_000));

    with_conn(&queue, |conn| {
        let status = read(conn, "k")?.unwrap();
        assert_eq!(status.state, QueuedState::Deposited);
        assert_eq!(status.deposit_proofs.len(), 1);
        let deposits: i64 = conn.query_row(
            "SELECT deposits FROM queued_status WHERE idempotency_key = 'k'",
            [],
            |row| row.get(0),
        )?;
        assert_eq!(deposits, 1);
        Ok(())
    });
}

#[test]
fn record_direct_resets_an_ended_row_and_keeps_its_proofs() {
    let queue = queue();
    with_conn(&queue, |conn| {
        insert_status(conn, "k", "given-up", Some(5_000));
        insert_proof(conn, "k", "dep-1", 1);
        conn.execute("UPDATE queued_status SET deposits = 2 WHERE idempotency_key = 'k'", [])?;
        Ok(())
    });

    with_conn(&queue, |conn| record_direct(conn, "k", &ReceiverMailbox::Unknown, 7_000));

    with_conn(&queue, |conn| {
        let status = read(conn, "k")?.unwrap();
        assert_eq!(status.state, QueuedState::Delivered);
        assert_eq!(status.deposit_proofs.len(), 1);
        let deposits: i64 = conn.query_row(
            "SELECT deposits FROM queued_status WHERE idempotency_key = 'k'",
            [],
            |row| row.get(0),
        )?;
        assert_eq!(deposits, 0);
        Ok(())
    });
}

#[test]
fn read_answers_none_for_a_key_with_no_row() {
    let queue = queue();
    assert!(with_conn(&queue, |conn| read(conn, "missing")).is_none());
}

#[test]
fn read_orders_the_proofs_by_deposit_order() {
    let queue = queue();
    with_conn(&queue, |conn| {
        insert_status(conn, "k", "deposited", None);
        insert_proof(conn, "k", "second", 2);
        insert_proof(conn, "k", "first", 1);
        Ok(())
    });

    let status = with_conn(&queue, |conn| read(conn, "k")).unwrap();
    assert_eq!(
        status.deposit_proofs,
        vec![r#"{"id":"first"}"#.to_string(), r#"{"id":"second"}"#.to_string()]
    );
}

#[test]
fn prune_removes_old_ended_rows_and_keeps_recent_and_pending_ones() {
    let queue = queue();
    let now = 100 * 24 * 60 * 60 * 1000;
    with_conn(&queue, |conn| {
        insert_status(conn, "old", "delivered", Some(now - STATUS_KEEP_MS - 1));
        insert_proof(conn, "old", "dep-1", 1);
        insert_status(conn, "recent", "delivered", Some(now - 13 * 24 * 60 * 60 * 1000));
        insert_status(conn, "waiting", "pending", None);
        Ok(())
    });

    let removed = with_conn(&queue, |conn| prune(conn, now));

    assert_eq!(removed, 1);
    with_conn(&queue, |conn| {
        assert_eq!(count(conn, "queued_status"), 2);
        assert_eq!(count(conn, "queued_deposits"), 0);
        Ok(())
    });
}

#[test]
fn prune_removes_at_most_256_rows_per_pass() {
    let queue = queue();
    let now = 100 * 24 * 60 * 60 * 1000;
    with_conn(&queue, |conn| {
        for i in 0..300 {
            insert_status(conn, &format!("k-{i}"), "delivered", Some(now - STATUS_KEEP_MS - i - 1));
        }
        Ok(())
    });

    assert_eq!(with_conn(&queue, |conn| prune(conn, now)), 256);
    assert_eq!(with_conn(&queue, |conn| prune(conn, now)), 44);
}

#[test]
fn start_at_the_cap_deletes_the_oldest_ended_row() {
    let queue = queue();
    let now = 1_000;
    with_conn(&queue, |conn| {
        fill(conn, 1, true);
        Ok(())
    });

    let started = with_conn(&queue, |conn| start(conn, "new", now));

    assert!(started);
    with_conn(&queue, |conn| {
        assert_eq!(count(conn, "queued_status"), i64::from(MAX_STATUS_ROWS_PER_SERVICE));
        let gone: i64 = conn.query_row(
            "SELECT COUNT(*) FROM queued_status WHERE idempotency_key = 'k-0'",
            [],
            |row| row.get(0),
        )?;
        assert_eq!(gone, 0, "the oldest ended row makes room");
        let kept: i64 = conn.query_row(
            "SELECT COUNT(*) FROM queued_status WHERE idempotency_key = 'new'",
            [],
            |row| row.get(0),
        )?;
        assert_eq!(kept, 1);
        Ok(())
    });
}

#[test]
fn start_at_the_cap_refuses_when_no_row_has_ended() {
    let queue = queue();
    with_conn(&queue, |conn| {
        fill(conn, 1, false);
        Ok(())
    });

    let started = with_conn(&queue, |conn| start(conn, "new", 1_000));

    assert!(!started);
    with_conn(&queue, |conn| {
        assert_eq!(count(conn, "queued_status"), i64::from(MAX_STATUS_ROWS_PER_SERVICE));
        let absent: i64 = conn.query_row(
            "SELECT COUNT(*) FROM queued_status WHERE idempotency_key = 'new'",
            [],
            |row| row.get(0),
        )?;
        assert_eq!(absent, 0);
        Ok(())
    });
}

#[test]
fn record_direct_at_the_cap_deletes_the_oldest_ended_row() {
    let queue = queue();
    with_conn(&queue, |conn| {
        fill(conn, 1, true);
        Ok(())
    });

    assert!(with_conn(&queue, |conn| record_direct(conn, "new", &ReceiverMailbox::Unknown, 1_000)));
    with_conn(&queue, |conn| {
        assert_eq!(count(conn, "queued_status"), i64::from(MAX_STATUS_ROWS_PER_SERVICE));
        let state: String = conn.query_row(
            "SELECT state FROM queued_status WHERE idempotency_key = 'new'",
            [],
            |row| row.get(0),
        )?;
        assert_eq!(state, "delivered");
        Ok(())
    });
}

#[test]
fn record_direct_at_the_cap_with_no_ended_row_writes_no_row() {
    let queue = queue();
    with_conn(&queue, |conn| {
        fill(conn, 1, false);
        Ok(())
    });

    // The store reports that it wrote nothing; the call's own answer stays
    // delivered, and the host layer keeps it.
    assert!(!with_conn(&queue, |conn| record_direct(
        conn,
        "new",
        &ReceiverMailbox::Unknown,
        1_000
    )));
    with_conn(&queue, |conn| {
        assert_eq!(count(conn, "queued_status"), i64::from(MAX_STATUS_ROWS_PER_SERVICE));
        Ok(())
    });
}

#[test]
fn a_failing_transaction_rolls_back_the_status_write() {
    let queue = queue();
    let result: Result<()> = queue.transaction(|tx: &Transaction<'_>, _| {
        start(tx, "k", 1_000)?;
        Err(anyhow::anyhow!("owner write failed"))
    });

    assert!(result.is_err());
    assert!(with_conn(&queue, |conn| read(conn, "k")).is_none());
}

fn proof_text() -> String {
    // A minimal `DepositProof`: the store only carries its text until a final
    // receipt is added, so the seal and plaintext need only parse.
    r#"{
        "proof_version": 1,
        "receiver_record": "{}",
        "destination": "did:key:zReceiver",
        "sender": "did:key:zSender",
        "deposit_id": "00000000000000000000000000000000",
        "ttl_secs": 60,
        "seal_seed": "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
        "plaintext": "e30",
        "stored_receipt": { "state": "stored", "at_secs": 1000 }
    }"#
    .to_string()
}

fn rejection_text() -> String {
    r#"{"state":"rejected","at_secs":2000,"code":"call_failed"}"#.to_string()
}

#[test]
fn apply_writes_every_settle_state() {
    let queue = queue();
    with_conn(&queue, |conn| {
        start(conn, "k", 1_000)?;
        Ok(())
    });
    let cases = [
        (StatusChange::Pending, "pending"),
        (StatusChange::Deposited, "deposited"),
        (StatusChange::Delivered, "delivered"),
        (StatusChange::Rejected { code: "call_failed".to_string(), signed: false }, "rejected"),
        (StatusChange::GivenUp, "given-up"),
    ];
    for (change, expected) in &cases {
        with_conn(&queue, |conn| apply(conn, "k", change, None, false, 2_000));
        with_conn(&queue, |conn| {
            let (state, code, signed): (String, Option<String>, Option<i64>) = conn.query_row(
                "SELECT state, reject_code, reject_signed FROM queued_status
                 WHERE idempotency_key = 'k'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )?;
            assert_eq!(&state, expected);
            if *expected == "rejected" {
                assert_eq!(code.as_deref(), Some("call_failed"));
                assert_eq!(signed, Some(0));
            } else {
                assert_eq!(code, None);
                assert_eq!(signed, None);
            }
            Ok(())
        });
    }
}

#[test]
fn apply_raises_deposits_and_settles_only_a_final_state() {
    let queue = queue();
    with_conn(&queue, |conn| {
        start(conn, "k", 1_000)?;
        apply(conn, "k", &StatusChange::Deposited, None, true, 2_000)?;
        Ok(())
    });
    with_conn(&queue, |conn| {
        let (deposits, settled): (i64, Option<i64>) = conn.query_row(
            "SELECT deposits, settled_at_ms FROM queued_status WHERE idempotency_key = 'k'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        assert_eq!(deposits, 1);
        assert_eq!(settled, None);
        Ok(())
    });

    with_conn(&queue, |conn| {
        apply(conn, "k", &StatusChange::Delivered, None, false, 3_000)?;
        Ok(())
    });
    with_conn(&queue, |conn| {
        let settled: Option<i64> = conn.query_row(
            "SELECT settled_at_ms FROM queued_status WHERE idempotency_key = 'k'",
            [],
            |row| row.get(0),
        )?;
        assert_eq!(settled, Some(3_000));
        Ok(())
    });
}

#[test]
fn a_mailbox_value_replaces_an_earlier_one_but_unknown_does_not() {
    let queue = queue();
    with_conn(&queue, |conn| {
        start(conn, "k", 1_000)?;
        apply(conn, "k", &StatusChange::Pending, Some(&ReceiverMailbox::NoMailbox), false, 2_000)?;
        apply(conn, "k", &StatusChange::Pending, Some(&ReceiverMailbox::Unknown), false, 3_000)?;
        Ok(())
    });
    let status = with_conn(&queue, |conn| read(conn, "k")).unwrap();
    assert_eq!(status.receiver_mailbox, ReceiverMailbox::NoMailbox);

    with_conn(&queue, |conn| {
        apply(
            conn,
            "k",
            &StatusChange::Pending,
            Some(&ReceiverMailbox::Mailbox("did:key:m".to_string())),
            false,
            4_000,
        )?;
        Ok(())
    });
    let status = with_conn(&queue, |conn| read(conn, "k")).unwrap();
    assert_eq!(status.receiver_mailbox, ReceiverMailbox::Mailbox("did:key:m".to_string()));
}

#[test]
fn add_proof_stops_at_the_per_call_cap() {
    let queue = queue();
    with_conn(&queue, |conn| {
        start(conn, "k", 1_000)?;
        for i in 0..MAX_KEPT_PROOFS_PER_CALL {
            assert!(add_proof(conn, "k", &format!("dep-{i}"), &proof_text())?);
        }
        assert!(!add_proof(conn, "k", "dep-over", &proof_text())?);
        Ok(())
    });
    let status = with_conn(&queue, |conn| read(conn, "k")).unwrap();
    assert_eq!(status.deposit_proofs.len(), MAX_KEPT_PROOFS_PER_CALL);
}

#[test]
fn a_final_receipt_goes_to_the_named_deposit_only() {
    let queue = queue();
    with_conn(&queue, |conn| {
        start(conn, "k", 1_000)?;
        add_proof(conn, "k", "dep-1", &proof_text())?;
        let receipt: Receipt = serde_json::from_str(&rejection_text())?;
        assert!(add_final_receipt(conn, "k", "dep-1", &receipt)?);
        assert!(!add_final_receipt(conn, "k", "dep-2", &receipt)?);
        Ok(())
    });
    with_conn(&queue, |conn| {
        let text: String = conn.query_row(
            "SELECT proof_json FROM queued_deposits WHERE idempotency_key = 'k'",
            [],
            |row| row.get(0),
        )?;
        let proof: DepositProof = serde_json::from_str(&text)?;
        assert!(proof.final_receipt.is_some());
        Ok(())
    });
}
