//! The transaction-scoped half of [`Queue`], for use inside
//! [`Queue::transaction`]. Same SQL as the [`Queue`] methods, but written
//! through the caller's own `Transaction` instead of taking `Queue`'s own
//! connection lock, so it composes with the caller's own writes into one
//! atomic commit.

use anyhow::{Result, anyhow};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use syneroym_core::retry::calculate_jittered_backoff;

use super::{CLEAR_PARK, FailOutcome, Queue, QueueConfig, TxQueue, backoff_before_wait};

impl TxQueue<'_> {
    /// Same effect as [`Queue::enqueue`], through `tx` instead of a fresh
    /// lock.
    pub fn enqueue(
        &self,
        tx: &Transaction<'_>,
        group_key: &str,
        queue_key: &str,
        payload: &[u8],
        now: i64,
    ) -> Result<i64> {
        enqueue_on(tx, group_key, queue_key, payload, now)
    }

    /// Same effect as [`Queue::complete`], through `tx`.
    pub fn complete(&self, tx: &Transaction<'_>, id: i64) -> Result<()> {
        complete_on(tx, id)
    }

    /// Same effect as [`Queue::fail`], through `tx`.
    pub fn fail(
        &self,
        tx: &Transaction<'_>,
        id: i64,
        now: i64,
        error: &str,
        terminal: bool,
    ) -> Result<FailOutcome> {
        fail_on(tx, id, now, error, terminal, self.config)
    }

    /// Same effect as [`Queue::defer`], through `tx`.
    pub fn defer(&self, tx: &Transaction<'_>, id: i64, visible_at: i64) -> Result<()> {
        defer_on(tx, id, visible_at)
    }

    /// Same effect as [`Queue::enqueue_if_absent`], through `tx`.
    pub fn enqueue_if_absent(
        &self,
        tx: &Transaction<'_>,
        group_key: &str,
        queue_key: &str,
        payload: &[u8],
        now: i64,
    ) -> Result<bool> {
        enqueue_if_absent_on(tx, group_key, queue_key, payload, now)
    }
}

/// [`Queue::enqueue`] without the connection lock.
pub(super) fn enqueue_on(
    conn: &Connection,
    group_key: &str,
    queue_key: &str,
    payload: &[u8],
    now: i64,
) -> Result<i64> {
    conn.execute(
        "INSERT INTO outbox (group_key, queue_key, payload, attempts, claim_count, visible_at, \
         created_at)
         VALUES (?1, ?2, ?3, 0, 0, ?4, ?4)",
        params![group_key, queue_key, payload, now],
    )?;
    Ok(conn.last_insert_rowid())
}

/// [`Queue::complete`] without the connection lock.
pub(super) fn complete_on(conn: &Connection, id: i64) -> Result<()> {
    conn.execute("DELETE FROM outbox WHERE id = ?1", params![id])?;
    Ok(())
}

/// [`Queue::defer`] without the connection lock.
pub(super) fn defer_on(conn: &Connection, id: i64, visible_at: i64) -> Result<()> {
    conn.execute(
        "UPDATE outbox SET visible_at = ?1, claim_count = MAX(claim_count - 1, 0) WHERE id = ?2 \
         AND park_deadline IS NULL",
        params![visible_at, id],
    )?;
    Ok(())
}

/// [`Queue::enqueue_if_absent`] without the connection lock.
pub(super) fn enqueue_if_absent_on(
    conn: &Connection,
    group_key: &str,
    queue_key: &str,
    payload: &[u8],
    now: i64,
) -> Result<bool> {
    let already: bool = conn
        .query_row("SELECT 1 FROM outbox WHERE queue_key = ?1 LIMIT 1", params![queue_key], |_| {
            Ok(())
        })
        .optional()?
        .is_some();
    if already {
        return Ok(false);
    }
    enqueue_on(conn, group_key, queue_key, payload, now)?;
    Ok(true)
}

/// [`Queue::fail`] without the connection lock.
pub(super) fn fail_on(
    conn: &Connection,
    id: i64,
    now: i64,
    error: &str,
    terminal: bool,
    config: &QueueConfig,
) -> Result<FailOutcome> {
    let (group_key, queue_key, payload, prior_attempts): (String, String, Vec<u8>, i64) = conn
        .query_row(
            "SELECT group_key, queue_key, payload, attempts FROM outbox WHERE id = ?1",
            params![id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .optional()?
        .ok_or_else(|| anyhow!("no outbox item with id {id}"))?;
    let attempts = prior_attempts as u32 + 1;
    if terminal || attempts >= u32::from(config.retry.max_attempts) {
        let pruned_keys = Queue::dead_letter(
            conn,
            id,
            &group_key,
            &queue_key,
            &payload,
            attempts,
            error,
            now,
            config.dlq_max_rows,
        )?;
        return Ok(FailOutcome::DeadLettered { pruned_keys });
    }
    let base = backoff_before_wait(&config.retry, attempts);
    let jittered = calculate_jittered_backoff(base);
    let next_attempt_at = now + jittered as i64;
    conn.execute(
        &format!("UPDATE outbox SET attempts = ?1, visible_at = ?2, {CLEAR_PARK} WHERE id = ?3"),
        params![attempts, next_attempt_at, id],
    )?;
    Ok(FailOutcome::Retrying { next_attempt_at })
}
