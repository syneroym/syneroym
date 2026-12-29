//! `exchange.drive`: the exchange's periodic work.

use serde::{Deserialize, Serialize};
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    clock,
    envelope::Response,
    method::{NoParams, Reply},
    wire_slot,
};

use super::{
    WIRE_SLOT_STORE,
    evidence::{receipts, retention},
    forward_search,
    friends::wants,
    status_cache::DRIVE_WORK_MS,
    synorg,
};

pub(in crate::app) mod allow_list;
mod feed;
pub(in crate::app) mod friend_sends;
pub(in crate::app) mod notify_queue;
pub(in crate::app) mod queued;
mod record_calls;
mod reputation_sends;
mod rounds;
#[cfg(test)]
mod tests;
mod watches;
pub(in crate::app) mod withdrawals;
pub(in crate::app) mod work_queues;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct DriveOutput {
    pub rounds: u32,
    pub again: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

pub(crate) async fn drive<H: AppHost>(host: &H, _input: NoParams) -> Reply<DriveOutput> {
    drive_until(host, clock::now_ms() as u64 + DRIVE_WORK_MS).await
}

async fn prune_wire_slot_counters<H: AppHost>(
    host: &H,
    deadline_ms: u64,
    warnings: &mut Vec<String>,
) {
    let now_ms = clock::now_ms().max(0) as u64;
    if deadline_ms.saturating_sub(now_ms) < 1_000 {
        return;
    }
    if let Err(resp) =
        wire_slot::delete_old_counters(host, WIRE_SLOT_STORE, clock::now_secs(), 200).await
    {
        warnings.push(format!(
            "wire_slots: {}",
            resp.error.map(|error| error.message).unwrap_or_default()
        ));
    }
    if let Err(e) = notify_queue::prune_old(host, clock::now_secs()).await {
        warnings.push(format!("notify_queue_prune: {e}"));
    }
    if let Err(e) = forward_search::delete_old_permits(host, clock::now_secs()).await {
        warnings.push(format!("forward_permits_prune: {e}"));
    }
    if let Err(e) = wants::prune_closed(host, clock::now_secs()).await {
        warnings.push(format!("forwarded_wants_prune: {e}"));
    }
}

pub(in crate::app) async fn drive_until<H: AppHost>(
    host: &H,
    deadline_ms: u64,
) -> Reply<DriveOutput> {
    let mut warnings = Vec::new();
    prune_wire_slot_counters(host, deadline_ms, &mut warnings).await;
    let early = record_calls::early(host, deadline_ms, &mut warnings).await;
    let mut again = match withdrawals::run(host, deadline_ms).await {
        Ok(more) => more,
        Err(e) => {
            warnings.push(format!("withdrawals: {e}"));
            false
        }
    };
    let settings = match synorg::load_settings(host).await {
        Ok(Some(s)) => s,
        Ok(None) => {
            let (more, mut queue_warnings) = work_queues::run(host, deadline_ms, None).await;
            again |= more;
            warnings.append(&mut queue_warnings);
            // Most people who send records run no exchange of their own.
            again |= record_calls::end(host, deadline_ms, early, &mut warnings).await;
            return Ok(DriveOutput { rounds: 0, again, warnings });
        }
        Err(e) => return Err(Response::internal_error(e)),
    };
    again |= receipts::sign_pending(host, deadline_ms, &mut warnings).await;
    again |= retention::run(host, &settings, deadline_ms, &mut warnings).await;
    let feed_deadline =
        work_queues::feed_deadline(host, deadline_ms, clock::now_secs(), &mut warnings).await;
    let feed_out = feed::run(host, &settings, feed_deadline).await;
    again |= feed_out.again;
    warnings.extend(feed_out.warnings);
    let (more, mut queue_warnings) = work_queues::run(host, deadline_ms, Some(&settings)).await;
    again |= more;
    warnings.append(&mut queue_warnings);
    // The sends are last, so that a node that is off cannot take time from the
    // rest.
    match friend_sends::run(host, &settings, deadline_ms, &mut warnings).await {
        Ok(more) => again |= more,
        Err(e) => warnings.push(format!("friend-sends: {e}")),
    }
    again |= record_calls::end(host, deadline_ms, early, &mut warnings).await;
    Ok(DriveOutput { rounds: feed_out.rounds, again, warnings })
}
