//! The status of a tracked queued call: its state, what the last attempt
//! learned about the receiver's mailbox, and one deposit proof per kept
//! deposit.
//!
//! The two tables live in the same encrypted `async.db` as the outbox, so a
//! status change and the queue change it describes commit together through
//! [`syneroym_async_queue::Queue::transaction`]. A caller only reads them
//! through the host function that backs `queued-status`.

use anyhow::{Result, anyhow};
use rusqlite::{Connection, OptionalExtension, params};
use syneroym_async_queue::Queue;
use syneroym_mailbox_format::{DepositProof, Receipt};
use syneroym_rpc::{QueuedState, QueuedStatus, ReceiverMailbox};

/// How many status rows one service may keep. Twice the pending-row bound,
/// so a service with a full outbox still has room for the calls that have
/// ended.
pub(crate) const MAX_STATUS_ROWS_PER_SERVICE: u32 = 20_000;

/// How many deposit proofs one call keeps. The earliest proofs carry the
/// strongest stored time; a later one adds nothing a reader needs.
pub(crate) const MAX_KEPT_PROOFS_PER_CALL: usize = 16;

/// How long a status row of an ended call is kept, in milliseconds. The
/// mailbox keeps a receipt for 14 days, so the proof would prove nothing
/// after that.
pub(crate) const STATUS_KEEP_MS: i64 = 14 * 24 * 60 * 60 * 1000;

/// How many ended rows one prune pass removes per service. A tick has a
/// small budget, and the cap bounds how many can pile up.
const PRUNE_LIMIT_PER_TICK: i64 = 256;

const SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS queued_status (
        idempotency_key  TEXT PRIMARY KEY,
        state            TEXT NOT NULL,
        reject_code      TEXT,
        reject_signed    INTEGER,
        receiver_mailbox TEXT,
        deposits         INTEGER NOT NULL DEFAULT 0,
        updated_at_ms    INTEGER NOT NULL,
        settled_at_ms    INTEGER
    );
    CREATE INDEX IF NOT EXISTS queued_status_settled ON queued_status(settled_at_ms);
    CREATE TABLE IF NOT EXISTS queued_deposits (
        idempotency_key  TEXT NOT NULL,
        deposit_id       TEXT NOT NULL,
        seq              INTEGER NOT NULL,
        proof_json       TEXT NOT NULL,
        PRIMARY KEY (idempotency_key, deposit_id)
    );
";

/// Creates the two tables on `queue`'s own file. Safe to run on every open.
pub(super) fn ensure_schema(queue: &Queue) -> Result<()> {
    queue.transaction(|tx, _| {
        tx.execute_batch(SCHEMA)?;
        Ok(())
    })
}

/// Starts the status row of a tracked call, over an existing row only when
/// that row has ended. A live row is left exactly as it is, so a second
/// enqueue with a key whose call still waits cannot reset it.
///
/// Returns `false` when the service is at its row cap and no ended row can
/// make room; the caller refuses the call rather than hide it.
pub(super) fn start(conn: &Connection, key: &str, now: i64) -> Result<bool> {
    let existing: Option<Option<i64>> = conn
        .query_row(
            "SELECT settled_at_ms FROM queued_status WHERE idempotency_key = ?1",
            params![key],
            |row| row.get(0),
        )
        .optional()?;
    match existing {
        // A live call: a second enqueue with the same key must not reset it.
        Some(None) => Ok(true),
        // The call ended: start it again, keeping the proofs already kept.
        Some(Some(_)) => {
            conn.execute(
                "UPDATE queued_status SET
                     state = 'pending', reject_code = NULL, reject_signed = NULL,
                     deposits = 0, updated_at_ms = ?2, settled_at_ms = NULL
                 WHERE idempotency_key = ?1",
                params![key, now],
            )?;
            Ok(true)
        }
        None => {
            if !make_room(conn)? {
                return Ok(false);
            }
            conn.execute(
                "INSERT INTO queued_status
                     (idempotency_key, state, deposits, updated_at_ms, settled_at_ms)
                 VALUES (?1, 'pending', 0, ?2, NULL)",
                params![key, now],
            )?;
            Ok(true)
        }
    }
}

/// Records a call the probe delivered directly. Keeps whatever mailbox fact
/// the probe resolved (`unknown` when no record was read, as for a local
/// receiver). A live row is never changed, and a row that already ended is
/// reset. Proofs are kept either way.
///
/// Returns `false` when the service is at its row cap and writing a new row
/// would need an ended one that does not exist. The call was still
/// delivered; the caller keeps that answer.
pub(super) fn record_direct(
    conn: &Connection,
    key: &str,
    receiver_mailbox: &ReceiverMailbox,
    now: i64,
) -> Result<bool> {
    let existing: Option<Option<i64>> = conn
        .query_row(
            "SELECT settled_at_ms FROM queued_status WHERE idempotency_key = ?1",
            params![key],
            |row| row.get(0),
        )
        .optional()?;
    let mailbox = encode_mailbox(Some(receiver_mailbox));
    match existing {
        // A live row: the probe ran a second copy of a call whose queue row
        // still waits. Its own receipt settles it.
        Some(None) => Ok(true),
        Some(Some(_)) => {
            conn.execute(
                "UPDATE queued_status SET
                     state = 'delivered', reject_code = NULL, reject_signed = NULL,
                     receiver_mailbox = COALESCE(?2, receiver_mailbox),
                     deposits = 0, updated_at_ms = ?3, settled_at_ms = ?3
                 WHERE idempotency_key = ?1",
                params![key, mailbox, now],
            )?;
            Ok(true)
        }
        None => {
            if !make_room(conn)? {
                return Ok(false);
            }
            conn.execute(
                "INSERT INTO queued_status
                     (idempotency_key, state, receiver_mailbox, deposits, updated_at_ms, \
                 settled_at_ms)
                 VALUES (?1, 'delivered', ?2, 0, ?3, ?3)",
                params![key, mailbox, now],
            )?;
            Ok(true)
        }
    }
}

fn encode_mailbox(receiver_mailbox: Option<&ReceiverMailbox>) -> Option<&str> {
    match receiver_mailbox {
        Some(ReceiverMailbox::Mailbox(did)) => Some(did.as_str()),
        Some(ReceiverMailbox::NoMailbox) => Some("no-mailbox"),
        Some(ReceiverMailbox::Unknown) | None => None,
    }
}

/// One status change a settle writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum StatusChange {
    /// The call is still being tried.
    Pending,
    /// A deposit waits at the receiver's mailbox.
    Deposited,
    /// The receiver ran the call.
    Delivered,
    /// The receiver answered an error.
    Rejected { code: String, signed: bool },
    /// The call ended without an answer.
    GivenUp,
}

impl StatusChange {
    fn fields(&self) -> (&'static str, Option<&str>, Option<i64>) {
        match self {
            Self::Pending => ("pending", None, None),
            Self::Deposited => ("deposited", None, None),
            Self::Delivered => ("delivered", None, None),
            Self::Rejected { code, signed } => {
                ("rejected", Some(code.as_str()), Some(i64::from(*signed)))
            }
            Self::GivenUp => ("given-up", None, None),
        }
    }

    fn ends_the_call(&self) -> bool {
        matches!(self, Self::Delivered | Self::Rejected { .. } | Self::GivenUp)
    }
}

/// Writes one settle's status change. A key with no status row (an untracked
/// call) matches nothing and costs one cheap statement.
pub(crate) fn apply(
    conn: &Connection,
    key: &str,
    change: &StatusChange,
    receiver_mailbox: Option<&ReceiverMailbox>,
    raise_deposits: bool,
    now: i64,
) -> Result<()> {
    let (state, reject_code, reject_signed) = change.fields();
    let mailbox = encode_mailbox(receiver_mailbox);
    let deposits = i64::from(raise_deposits);
    conn.execute(
        "UPDATE queued_status SET
             state = ?1, reject_code = ?2, reject_signed = ?3,
             receiver_mailbox = COALESCE(?4, receiver_mailbox),
             deposits = deposits + ?5,
             updated_at_ms = ?6,
             settled_at_ms = CASE WHEN ?7 THEN ?6 ELSE NULL END
         WHERE idempotency_key = ?8",
        params![
            state,
            reject_code,
            reject_signed,
            mailbox,
            deposits,
            now,
            change.ends_the_call(),
            key
        ],
    )?;
    Ok(())
}

/// How many deposits this call has made.
pub(crate) fn deposits(conn: &Connection, key: &str) -> Result<u32> {
    let count: Option<i64> = conn
        .query_row(
            "SELECT deposits FROM queued_status WHERE idempotency_key = ?1",
            params![key],
            |row| row.get(0),
        )
        .optional()?;
    Ok(count.unwrap_or(0).try_into().unwrap_or(0))
}

/// `deposits` for one queue, for the worker before it makes an attempt.
pub(crate) fn deposits_for(queue: &Queue, key: &str) -> Result<u32> {
    queue.transaction(|tx, _| deposits(tx, key))
}

/// Keeps one deposit proof, oldest first, up to the per-call cap. Returns
/// whether a row was written.
pub(crate) fn add_proof(
    conn: &Connection,
    key: &str,
    deposit_id: &str,
    proof_json: &str,
) -> Result<bool> {
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM queued_deposits WHERE idempotency_key = ?1",
        params![key],
        |row| row.get(0),
    )?;
    if count >= MAX_KEPT_PROOFS_PER_CALL as i64 {
        return Ok(false);
    }
    let seq: i64 = conn.query_row(
        "SELECT COALESCE(MAX(seq), 0) + 1 FROM queued_deposits WHERE idempotency_key = ?1",
        params![key],
        |row| row.get(0),
    )?;
    conn.execute(
        "INSERT OR IGNORE INTO queued_deposits
             (idempotency_key, deposit_id, seq, proof_json)
         VALUES (?1, ?2, ?3, ?4)",
        params![key, deposit_id, seq, proof_json],
    )?;
    Ok(true)
}

/// Adds a final receipt to the proof of the same deposit. A deposit that has
/// no kept proof changes nothing.
pub(crate) fn add_final_receipt(
    conn: &Connection,
    key: &str,
    deposit_id: &str,
    receipt: &Receipt,
) -> Result<bool> {
    let proof_json: Option<String> = conn
        .query_row(
            "SELECT proof_json FROM queued_deposits
             WHERE idempotency_key = ?1 AND deposit_id = ?2",
            params![key, deposit_id],
            |row| row.get(0),
        )
        .optional()?;
    let Some(text) = proof_json else {
        return Ok(false);
    };
    let mut proof: DepositProof = serde_json::from_str(&text)
        .map_err(|e| anyhow!("a kept deposit proof does not parse: {e}"))?;
    proof.final_receipt = Some(receipt.clone());
    let updated = serde_json::to_string(&proof)
        .map_err(|e| anyhow!("a deposit proof does not serialize: {e}"))?;
    conn.execute(
        "UPDATE queued_deposits SET proof_json = ?3
         WHERE idempotency_key = ?1 AND deposit_id = ?2",
        params![key, deposit_id, updated],
    )?;
    Ok(true)
}

/// One status row, as the read selects it.
struct StoredStatus {
    state: String,
    reject_code: Option<String>,
    reject_signed: Option<i64>,
    mailbox: Option<String>,
}

/// Reads one tracked call's status, or `None` when it has no row.
pub(super) fn read(conn: &Connection, key: &str) -> Result<Option<QueuedStatus>> {
    let row: Option<StoredStatus> = conn
        .query_row(
            "SELECT state, reject_code, reject_signed, receiver_mailbox
             FROM queued_status WHERE idempotency_key = ?1",
            params![key],
            |row| {
                Ok(StoredStatus {
                    state: row.get(0)?,
                    reject_code: row.get(1)?,
                    reject_signed: row.get(2)?,
                    mailbox: row.get(3)?,
                })
            },
        )
        .optional()?;
    let Some(row) = row else {
        return Ok(None);
    };
    let state = match row.state.as_str() {
        "pending" => QueuedState::Pending,
        "deposited" => QueuedState::Deposited,
        "delivered" => QueuedState::Delivered,
        "given-up" => QueuedState::GivenUp,
        "rejected" => QueuedState::Rejected {
            code: row.reject_code.unwrap_or_default(),
            signed: row.reject_signed.unwrap_or(0) != 0,
        },
        other => return Err(anyhow!("a status row has an unknown state '{other}'")),
    };
    let receiver_mailbox = match row.mailbox.as_deref() {
        Some("no-mailbox") => ReceiverMailbox::NoMailbox,
        Some(did) => ReceiverMailbox::Mailbox(did.to_string()),
        None => ReceiverMailbox::Unknown,
    };
    let mut stmt = conn.prepare(
        "SELECT proof_json FROM queued_deposits
         WHERE idempotency_key = ?1 ORDER BY seq ASC",
    )?;
    let deposit_proofs = stmt
        .query_map(params![key], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Some(QueuedStatus { state, receiver_mailbox, deposit_proofs }))
}

/// Deletes the status rows and proofs of calls that ended more than 14 days
/// before `now`, at most [`PRUNE_LIMIT_PER_TICK`] per service. Returns how
/// many it removed.
pub(super) fn prune(conn: &Connection, now: i64) -> Result<usize> {
    let cutoff = now.saturating_sub(STATUS_KEEP_MS);
    let keys: Vec<String> = {
        let mut stmt = conn.prepare(
            "SELECT idempotency_key FROM queued_status
             WHERE settled_at_ms IS NOT NULL AND settled_at_ms < ?1
             ORDER BY settled_at_ms ASC, idempotency_key ASC LIMIT ?2",
        )?;
        stmt.query_map(params![cutoff, PRUNE_LIMIT_PER_TICK], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?
    };
    for key in &keys {
        delete_call(conn, key)?;
    }
    Ok(keys.len())
}

/// Prunes one queue's ended rows, for the worker tick.
pub(super) fn prune_queue(queue: &Queue, now: i64) -> Result<usize> {
    queue.transaction(|tx, _| prune(tx, now))
}

/// Deletes the oldest ended rows until one more row fits, and reports
/// whether it made room. Shared by both row-creating paths.
fn make_room(conn: &Connection) -> Result<bool> {
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM queued_status", [], |row| row.get(0))?;
    let cap = i64::from(MAX_STATUS_ROWS_PER_SERVICE);
    if count < cap {
        return Ok(true);
    }
    let needed = count - cap + 1;
    let keys: Vec<String> = {
        let mut stmt = conn.prepare(
            "SELECT idempotency_key FROM queued_status
             WHERE settled_at_ms IS NOT NULL
             ORDER BY settled_at_ms ASC, idempotency_key ASC LIMIT ?1",
        )?;
        stmt.query_map(params![needed], |row| row.get(0))?.collect::<rusqlite::Result<_>>()?
    };
    for key in &keys {
        delete_call(conn, key)?;
    }
    Ok(keys.len() as i64 >= needed)
}

fn delete_call(conn: &Connection, key: &str) -> Result<()> {
    conn.execute("DELETE FROM queued_deposits WHERE idempotency_key = ?1", params![key])?;
    conn.execute("DELETE FROM queued_status WHERE idempotency_key = ?1", params![key])?;
    Ok(())
}
#[cfg(test)]
mod tests;
