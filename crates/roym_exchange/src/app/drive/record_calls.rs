//! The calls that a drive makes about the records of deals: this node's sends,
//! and its questions about ended deals.
//!
//! A call waits longer than what a busy drive has left at its end. So one call
//! can be made at the start of a run, for a send that got none or for a
//! question that is more than a day late.

use syneroym_app_host::AppHost;
use syneroym_roym_core::clock;

use super::{super::NODE_STATE, reputation_sends, watches};
use crate::app::{get_json, put_json};

pub(super) const CALLS_PER_DRIVE: u32 = 2;
/// A call starts only with this much of the drive's time left: the longest
/// wait for a reply, and a little more.
const CALL_FLOOR_MS: u64 = 2_100;
/// Which of the two had the early call when both waited for it.
const TURN_KEY: &str = "reputation-early-turn";
const SEND: &str = "send";
const QUESTION: &str = "question";

/// The calls made so far in one run.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Calls {
    pub total: u32,
    /// How many of them were sends.
    pub sends: u32,
}

pub(super) fn has_time(deadline_ms: u64) -> bool {
    deadline_ms.saturating_sub(clock::now_ms().max(0) as u64) >= CALL_FLOOR_MS
}

/// At most one call, before the other work of the run.
pub(super) async fn early<H: AppHost>(
    host: &H,
    deadline_ms: u64,
    warnings: &mut Vec<String>,
) -> Calls {
    match early_step(host, deadline_ms, warnings).await {
        Ok(calls) => calls,
        Err(e) => {
            warnings.push(format!("record-calls: {e}"));
            Calls::default()
        }
    }
}

async fn early_step<H: AppHost>(
    host: &H,
    deadline_ms: u64,
    warnings: &mut Vec<String>,
) -> Result<Calls, String> {
    if !has_time(deadline_ms) {
        return Ok(Calls::default());
    }
    let owed = reputation_sends::is_owed(host).await?;
    if let Some(agreement) = watches::late(host, clock::now_secs()).await? {
        let last: Option<String> = get_json(host, NODE_STATE, TURN_KEY).await?;
        if !owed || last.as_deref() != Some(QUESTION) {
            put_json(host, NODE_STATE, TURN_KEY, &QUESTION).await?;
            let asked = watches::ask(host, &agreement).await?;
            return Ok(Calls { total: u32::from(asked), sends: 0 });
        }
        put_json(host, NODE_STATE, TURN_KEY, &SEND).await?;
    }
    let made = reputation_sends::run_owed(host, deadline_ms, warnings).await;
    Ok(Calls { total: made, sends: made })
}

/// The calls at the end of a run: the due sends, and then the due questions
/// with what is left. Answers whether a due send still waits.
pub(super) async fn end<H: AppHost>(
    host: &H,
    deadline_ms: u64,
    mut calls: Calls,
    warnings: &mut Vec<String>,
) -> bool {
    let again = reputation_sends::run(host, deadline_ms, &mut calls, warnings).await;
    let left = CALLS_PER_DRIVE.saturating_sub(calls.total);
    watches::run(host, deadline_ms, left, warnings).await;
    again
}
