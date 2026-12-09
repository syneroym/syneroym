use super::*;

fn via_tx<T>(
    queue: &Queue,
    f: impl FnOnce(&rusqlite::Transaction<'_>, &TxQueue<'_>) -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    queue.transaction(f)
}

/// `TxQueue::enqueue` writes the same row as `Queue::enqueue`.
#[test]
fn tx_enqueue_writes_the_same_row_as_queue_enqueue() {
    let plain = Queue::open_in_memory(config()).unwrap();
    let scoped = Queue::open_in_memory(config()).unwrap();

    plain.enqueue("g", "k", b"payload", 1_000).unwrap();
    via_tx(&scoped, |tx, q| q.enqueue(tx, "g", "k", b"payload", 1_000)).unwrap();

    assert_eq!(plain.all().unwrap(), scoped.all().unwrap());
}

/// `TxQueue::complete` deletes the item, as `Queue::complete` does.
#[test]
fn tx_complete_matches_queue_complete() {
    let plain = Queue::open_in_memory(config()).unwrap();
    let scoped = Queue::open_in_memory(config()).unwrap();

    let plain_id = plain.enqueue("g", "k", b"payload", 1_000).unwrap();
    let scoped_id = via_tx(&scoped, |tx, q| q.enqueue(tx, "g", "k", b"payload", 1_000)).unwrap();

    plain.complete(plain_id).unwrap();
    via_tx(&scoped, |tx, q| q.complete(tx, scoped_id)).unwrap();

    assert_eq!(plain.all().unwrap(), scoped.all().unwrap());
}

/// `TxQueue::defer` pushes the item back and un-counts the claim, as
/// `Queue::defer` does.
#[test]
fn tx_defer_matches_queue_defer() {
    let plain = Queue::open_in_memory(config()).unwrap();
    let scoped = Queue::open_in_memory(config()).unwrap();

    let plain_id = plain.enqueue("g", "k", b"payload", 1_000).unwrap();
    let scoped_id = via_tx(&scoped, |tx, q| q.enqueue(tx, "g", "k", b"payload", 1_000)).unwrap();
    plain.claim_due(1_000, 1).unwrap();
    scoped.claim_due(1_000, 1).unwrap();

    plain.defer(plain_id, 50_000).unwrap();
    via_tx(&scoped, |tx, q| q.defer(tx, scoped_id, 50_000)).unwrap();

    assert_eq!(plain.all().unwrap(), scoped.all().unwrap());
}

/// `TxQueue::enqueue_if_absent` obeys the same dedup rule as
/// `Queue::enqueue_if_absent`.
#[test]
fn tx_enqueue_if_absent_matches_queue_enqueue_if_absent() {
    let plain = Queue::open_in_memory(config()).unwrap();
    let scoped = Queue::open_in_memory(config()).unwrap();

    assert!(plain.enqueue_if_absent("g", "k", b"one", 1_000).unwrap());
    let first = via_tx(&scoped, |tx, q| q.enqueue_if_absent(tx, "g", "k", b"one", 1_000)).unwrap();
    assert!(first);

    assert!(!plain.enqueue_if_absent("g", "k", b"two", 2_000).unwrap());
    let second = via_tx(&scoped, |tx, q| q.enqueue_if_absent(tx, "g", "k", b"two", 2_000)).unwrap();
    assert!(!second);

    assert_eq!(plain.all().unwrap(), scoped.all().unwrap());
}

/// `TxQueue::fail` retries under the budget and dead-letters at it, as
/// `Queue::fail` does.
#[test]
fn tx_fail_matches_queue_fail() {
    let mut cfg = config();
    cfg.retry.max_attempts = 2;
    let plain = Queue::open_in_memory(cfg.clone()).unwrap();
    let scoped = Queue::open_in_memory(cfg).unwrap();

    let plain_id = plain.enqueue("g", "k", b"payload", 1_000).unwrap();
    let scoped_id = via_tx(&scoped, |tx, q| q.enqueue(tx, "g", "k", b"payload", 1_000)).unwrap();

    let plain_first = plain.fail(plain_id, 1_000, "down", false).unwrap();
    let scoped_first =
        via_tx(&scoped, |tx, q| q.fail(tx, scoped_id, 1_000, "down", false)).unwrap();
    assert!(matches!(plain_first, FailOutcome::Retrying { .. }));
    assert!(matches!(scoped_first, FailOutcome::Retrying { .. }));

    let plain_second = plain.fail(plain_id, 2_000_000, "down", false).unwrap();
    let scoped_second =
        via_tx(&scoped, |tx, q| q.fail(tx, scoped_id, 2_000_000, "down", false)).unwrap();
    assert!(matches!(plain_second, FailOutcome::DeadLettered { .. }));
    assert!(matches!(scoped_second, FailOutcome::DeadLettered { .. }));

    assert_eq!(plain.all().unwrap(), scoped.all().unwrap());
    assert_eq!(plain.dead_letters().unwrap(), scoped.dead_letters().unwrap());
}

/// A closure that fails rolls back the queue write it made with it.
#[test]
fn a_failing_transaction_rolls_back_the_queue_write() {
    let queue = Queue::open_in_memory(config()).unwrap();

    let result: anyhow::Result<()> = queue.transaction(|tx, q| {
        q.enqueue(tx, "g", "k", b"payload", 1_000)?;
        Err(anyhow::anyhow!("owner write failed"))
    });

    assert!(result.is_err());
    assert!(queue.all().unwrap().is_empty());
}

/// The exposed backoff ceiling is the configured one.
#[test]
fn max_backoff_ms_is_the_configured_ceiling() {
    let queue = Queue::open_in_memory(config()).unwrap();
    assert_eq!(queue.max_backoff_ms(), 900_000);
}
